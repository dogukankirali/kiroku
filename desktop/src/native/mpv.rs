//! libmpv bağlayıcısı (Salon oynatıcısı). Kütüphane çalışma anında yüklenir (`libloading`):
//! Windows'ta exe'nin yanındaki `libmpv-2.dll`, Linux'ta sistemdeki `libmpv.so.2`. Bulunamazsa
//! Salon bunu açıkça söyler; uygulamanın geri kalanı etkilenmez.
//!
//! Görüntü mpv'nin yazılım çizicisiyle (`MPV_RENDER_API_TYPE_SW`) bizim bellek tamponumuza
//! çizilir ve Blitz'te özel bir bileşen olarak gösterilir (bkz. `components/video.rs`). WebView,
//! ayrı pencere ya da tarayıcı yok. Ses, kod çözme ve altyazı (libass) mpv'nin kendisindedir.
//!
//! mpv LGPL-2.1+ (libmpv derlemesine göre GPL de olabilir); dinamik bağlandığı için kullanıcı
//! DLL'i değiştirebilir. Ayrıntı: docs/desktop/RENDERER_EVALUATION.md §5.

use std::ffi::{CStr, CString, c_char, c_int, c_void};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};

type Handle = *mut c_void;
type RenderCtx = *mut c_void;

#[repr(C)]
struct RenderParam {
    kind: c_int,
    data: *mut c_void,
}

const PARAM_INVALID: c_int = 0;
const PARAM_API_TYPE: c_int = 1;
const PARAM_SW_SIZE: c_int = 17;
const PARAM_SW_FORMAT: c_int = 18;
const PARAM_SW_STRIDE: c_int = 19;
const PARAM_SW_POINTER: c_int = 20;
const UPDATE_FRAME: u64 = 1;

const EVENT_NONE: c_int = 0;
const EVENT_LOG_MESSAGE: c_int = 2;
const EVENT_END_FILE: c_int = 7;
const EVENT_FILE_LOADED: c_int = 8;
const END_FILE_EOF: c_int = 0;
const END_FILE_ERROR: c_int = 4;

#[repr(C)]
struct RawEvent {
    event_id: c_int,
    _error: c_int,
    _reply_userdata: u64,
    data: *mut c_void,
}

#[repr(C)]
struct RawEndFile {
    reason: c_int,
    error: c_int,
}

#[repr(C)]
struct RawLogMessage {
    prefix: *const c_char,
    level: *const c_char,
    text: *const c_char,
    _log_level: c_int,
}

/// Oynatıcıdan gelen, Salon'un ilgilendiği olaylar
#[derive(Debug, Clone, PartialEq)]
pub enum MpvEvent {
    /// Dosya açıldı (süre ve izler artık okunabilir)
    FileLoaded,
    /// Dosya sonuna gelindi
    Eof,
    /// Dosya açılamadı ya da oynatma hata ile bitti
    Failed(String),
    /// mpv'nin uyarı/hata günlüğü (önek, düzey, metin)
    Log(String, String, String),
}

struct Api {
    _lib: libloading::Library,
    create: unsafe extern "C" fn() -> Handle,
    initialize: unsafe extern "C" fn(Handle) -> c_int,
    terminate_destroy: unsafe extern "C" fn(Handle),
    set_option_string: unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> c_int,
    command: unsafe extern "C" fn(Handle, *mut *const c_char) -> c_int,
    set_property_string: unsafe extern "C" fn(Handle, *const c_char, *const c_char) -> c_int,
    get_property_string: unsafe extern "C" fn(Handle, *const c_char) -> *mut c_char,
    free: unsafe extern "C" fn(*mut c_void),
    error_string: unsafe extern "C" fn(c_int) -> *const c_char,
    wait_event: unsafe extern "C" fn(Handle, f64) -> *mut RawEvent,
    request_log_messages: unsafe extern "C" fn(Handle, *const c_char) -> c_int,
    render_create: unsafe extern "C" fn(*mut RenderCtx, Handle, *mut RenderParam) -> c_int,
    render_set_update_callback: unsafe extern "C" fn(RenderCtx, Option<unsafe extern "C" fn(*mut c_void)>, *mut c_void),
    render_update: unsafe extern "C" fn(RenderCtx) -> u64,
    render_render: unsafe extern "C" fn(RenderCtx, *mut RenderParam) -> c_int,
    render_free: unsafe extern "C" fn(RenderCtx),
}

/// Aranan kütüphane adları; Windows'ta önce exe'nin klasörü denenir
fn candidates() -> Vec<std::path::PathBuf> {
    let names: &[&str] =
        if cfg!(windows) { &["libmpv-2.dll", "mpv-2.dll", "mpv-1.dll"] } else { &["libmpv.so.2", "libmpv.so", "libmpv.so.1"] };
    let mut out = Vec::new();
    if let Some(dir) = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.to_path_buf())) {
        out.extend(names.iter().map(|n| dir.join(n)));
    }
    out.extend(names.iter().map(std::path::PathBuf::from));
    out
}

fn load() -> Result<Api, String> {
    let mut last = String::new();
    for path in candidates() {
        // SAFETY: libmpv'nin başlatma kodu yan etkisizdir; semboller aşağıda C imzalarıyla alınır
        match unsafe { libloading::Library::new(&path) } {
            Ok(lib) => {
                // SAFETY: imzalar mpv/client.h ve mpv/render.h (API 2.x) ile aynı
                unsafe {
                    macro_rules! sym {
                        ($name:literal) => {
                            *lib.get(concat!($name, "\0").as_bytes()).map_err(|e| format!("{}: {e}", $name))?
                        };
                    }
                    let api = Api {
                        create: sym!("mpv_create"),
                        initialize: sym!("mpv_initialize"),
                        terminate_destroy: sym!("mpv_terminate_destroy"),
                        set_option_string: sym!("mpv_set_option_string"),
                        command: sym!("mpv_command"),
                        set_property_string: sym!("mpv_set_property_string"),
                        get_property_string: sym!("mpv_get_property_string"),
                        free: sym!("mpv_free"),
                        error_string: sym!("mpv_error_string"),
                        wait_event: sym!("mpv_wait_event"),
                        request_log_messages: sym!("mpv_request_log_messages"),
                        render_create: sym!("mpv_render_context_create"),
                        render_set_update_callback: sym!("mpv_render_context_set_update_callback"),
                        render_update: sym!("mpv_render_context_update"),
                        render_render: sym!("mpv_render_context_render"),
                        render_free: sym!("mpv_render_context_free"),
                        _lib: lib,
                    };
                    tracing::info!(path = %path.display(), "libmpv yüklendi");
                    return Ok(api);
                }
            }
            Err(e) => last = e.to_string(),
        }
    }
    Err(last)
}

fn api() -> Result<&'static Api, MpvError> {
    static API: OnceLock<Result<Api, String>> = OnceLock::new();
    API.get_or_init(load).as_ref().map_err(|e| MpvError::Missing(e.clone()))
}

/// libmpv bu bilgisayarda yüklenebiliyor mu (Salon bunu ayarlarda gösterir)
pub fn available() -> bool {
    api().is_ok()
}

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum MpvError {
    #[error("Video oynatıcı (libmpv) bulunamadı: {0}")]
    Missing(String),
    #[error("Oynatıcı başlatılamadı: {0}")]
    Init(String),
    #[error("Oynatıcı komutu başarısız: {0}")]
    Command(String),
}

fn err_text(api: &Api, code: c_int) -> String {
    // SAFETY: mpv_error_string her kod için durağan bir C dizgesi döner
    unsafe { CStr::from_ptr((api.error_string)(code)).to_string_lossy().into_owned() }
}

fn cstr(s: &str) -> CString {
    CString::new(s.replace('\0', "")).unwrap_or_default()
}

/// Bir mpv örneği (bir oynatıcı). İş parçacıkları arasında paylaşılabilir (libmpv'nin istemci
/// API'si iş parçacığı güvenlidir).
pub struct Mpv {
    api: &'static Api,
    handle: Handle,
}

// SAFETY: mpv_handle iş parçacığı güvenlidir (client.h: "thread-safe")
unsafe impl Send for Mpv {}
unsafe impl Sync for Mpv {}

impl Mpv {
    /// Yeni oynatıcı. `options` başlatmadan önce verilen mpv seçenekleridir.
    pub fn new(options: &[(&str, &str)]) -> Result<Arc<Self>, MpvError> {
        let api = api()?;
        // SAFETY: mpv_create boş tutamaç dönebilir; denetleniyor
        let handle = unsafe { (api.create)() };
        if handle.is_null() {
            return Err(MpvError::Init("mpv_create".into()));
        }
        let mpv = Self { api, handle };
        // Gömülü kullanım: kendi penceresi, kısayolları ve yapılandırma dosyaları yok
        let base = [
            ("vo", "libmpv"),
            ("config", "no"),
            ("input-default-bindings", "no"),
            ("input-vo-keyboard", "no"),
            ("osc", "no"),
            ("terminal", "no"),
            ("idle", "yes"),
            ("keep-open", "yes"),
        ];
        for (k, v) in base.iter().chain(options.iter()) {
            let (k, v) = (cstr(k), cstr(v));
            // SAFETY: geçerli tutamaç ve NUL ile biten dizgeler
            let rc = unsafe { (api.set_option_string)(handle, k.as_ptr(), v.as_ptr()) };
            if rc < 0 {
                tracing::warn!(option = ?k, error = %err_text(api, rc), "mpv seçeneği uygulanamadı");
            }
        }
        // SAFETY: geçerli tutamaç
        let rc = unsafe { (api.initialize)(handle) };
        if rc < 0 {
            return Err(MpvError::Init(err_text(api, rc)));
        }
        Ok(Arc::new(mpv))
    }

    pub fn command(&self, args: &[&str]) -> Result<(), MpvError> {
        let owned: Vec<CString> = args.iter().map(|a| cstr(a)).collect();
        let mut ptrs: Vec<*const c_char> = owned.iter().map(|c| c.as_ptr()).collect();
        ptrs.push(std::ptr::null());
        // SAFETY: NULL ile biten argüman dizisi, çağrı süresince yaşıyor
        let rc = unsafe { (self.api.command)(self.handle, ptrs.as_mut_ptr()) };
        if rc < 0 { Err(MpvError::Command(format!("{}: {}", args.first().unwrap_or(&""), err_text(self.api, rc)))) } else { Ok(()) }
    }

    pub fn set(&self, name: &str, value: &str) -> Result<(), MpvError> {
        let (n, v) = (cstr(name), cstr(value));
        // SAFETY: geçerli tutamaç ve dizgeler
        let rc = unsafe { (self.api.set_property_string)(self.handle, n.as_ptr(), v.as_ptr()) };
        if rc < 0 { Err(MpvError::Command(format!("{name}: {}", err_text(self.api, rc)))) } else { Ok(()) }
    }

    /// Özelliğin dizge değeri (yoksa ya da henüz bilinmiyorsa `None`)
    pub fn get(&self, name: &str) -> Option<String> {
        let n = cstr(name);
        // SAFETY: dönen işaretçi mpv_free ile bırakılır
        unsafe {
            let p = (self.api.get_property_string)(self.handle, n.as_ptr());
            if p.is_null() {
                return None;
            }
            let s = CStr::from_ptr(p).to_string_lossy().into_owned();
            (self.api.free)(p as *mut c_void);
            Some(s)
        }
    }

    /// Bekleyen olayları alır (beklemez). Olay kuyruğunu yalnızca tek bir yer okumalı.
    pub fn poll_events(&self) -> Vec<MpvEvent> {
        let mut out = Vec::new();
        for _ in 0..256 {
            // SAFETY: dönen olay bir sonraki wait_event çağrısına kadar geçerli; hemen kopyalanıyor
            let ev = unsafe { &*(self.api.wait_event)(self.handle, 0.0) };
            match ev.event_id {
                EVENT_NONE => break,
                EVENT_FILE_LOADED => out.push(MpvEvent::FileLoaded),
                EVENT_END_FILE if !ev.data.is_null() => {
                    // SAFETY: END_FILE olayının verisi mpv_event_end_file
                    let end = unsafe { &*(ev.data as *const RawEndFile) };
                    match end.reason {
                        END_FILE_EOF => out.push(MpvEvent::Eof),
                        END_FILE_ERROR => out.push(MpvEvent::Failed(err_text(self.api, end.error))),
                        _ => {}
                    }
                }
                EVENT_LOG_MESSAGE if !ev.data.is_null() => {
                    // SAFETY: LOG_MESSAGE olayının verisi mpv_event_log_message; dizgeler olay süresince geçerli
                    let m = unsafe { &*(ev.data as *const RawLogMessage) };
                    let text = |p: *const c_char| {
                        if p.is_null() { String::new() } else { unsafe { CStr::from_ptr(p) }.to_string_lossy().trim_end().to_string() }
                    };
                    out.push(MpvEvent::Log(text(m.prefix), text(m.level), text(m.text)));
                }
                _ => {}
            }
        }
        out
    }

    /// Bu düzeyden itibaren mpv günlüğü olay olarak gelsin ("warn", "info", "no")
    pub fn request_log(&self, level: &str) {
        let l = cstr(level);
        // SAFETY: geçerli tutamaç ve dizge
        unsafe { (self.api.request_log_messages)(self.handle, l.as_ptr()) };
    }

    pub fn get_f64(&self, name: &str) -> Option<f64> {
        self.get(name).and_then(|s| s.parse().ok())
    }

    pub fn get_flag(&self, name: &str) -> bool {
        self.get(name).as_deref() == Some("yes")
    }
}

impl Drop for Mpv {
    fn drop(&mut self) {
        // SAFETY: tutamaç burada bir kez bırakılır; çizim bağlamı (VideoFrames) Arc ile önce düşer
        unsafe { (self.api.terminate_destroy)(self.handle) }
    }
}

/// Dosyadaki bir ses/altyazı/görüntü izi (mpv `track-list`)
#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    pub id: i64,
    pub kind: String,
    pub lang: String,
    pub title: String,
    pub codec: String,
    pub default: bool,
    pub forced: bool,
    pub external: bool,
    pub selected: bool,
}

impl Track {
    /// Resim biçimindeki altyazı (PGS, VobSub, DVB)
    pub fn is_image_sub(&self) -> bool {
        matches!(self.codec.as_str(), "hdmv_pgs_subtitle" | "dvd_subtitle" | "dvb_subtitle" | "xsub")
    }
}

impl Mpv {
    /// Açık dosyanın izleri
    pub fn tracks(&self) -> Vec<Track> {
        let n = self.get("track-list/count").and_then(|v| v.parse::<usize>().ok()).unwrap_or(0);
        (0..n)
            .filter_map(|i| {
                let g = |k: &str| self.get(&format!("track-list/{i}/{k}")).unwrap_or_default();
                Some(Track {
                    id: g("id").parse().ok()?,
                    kind: g("type"),
                    lang: g("lang"),
                    title: g("title"),
                    codec: g("codec"),
                    default: g("default") == "yes",
                    forced: g("forced") == "yes",
                    external: g("external") == "yes",
                    selected: g("selected") == "yes",
                })
            })
            .collect()
    }
}

/// Oynatıcı: mpv tutamacı ve çizim bağlamı birlikte kurulur. `vo=libmpv` dosya açılırken bağlamın
/// hazır olmasını ister; bağlam ilk çizimde kurulursa video izi düşer ("No render context set").
pub struct Player {
    pub mpv: Arc<Mpv>,
    renderer: std::sync::Mutex<SoftwareRenderer>,
    /// Bu kadar çizimde daha kare, mpv bildirmese de yeniden alınır (duraklatılmışken sarma)
    refresh: std::sync::atomic::AtomicU32,
}

impl Player {
    pub fn new(options: &[(&str, &str)]) -> Result<Arc<Self>, MpvError> {
        let mpv = Mpv::new(options)?;
        let renderer = SoftwareRenderer::new(mpv.clone())?;
        Ok(Arc::new(Self { mpv, renderer: std::sync::Mutex::new(renderer), refresh: Default::default() }))
    }

    /// Çizim bağlamı (pencerenin çizim yolu kullanır)
    pub fn renderer(&self) -> std::sync::MutexGuard<'_, SoftwareRenderer> {
        self.renderer.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Yeni kare gelince çağrılacak işlev (pencereye yeniden çizim isteği). Verilmezse çizim
    /// yüzeyi oynarken sürekli yeniden çizim ister.
    pub fn set_wake(&self, wake: impl Fn() + Send + Sync + 'static) {
        let r = self.renderer();
        *r.update.wake.lock().unwrap_or_else(|e| e.into_inner()) = Some(Box::new(wake));
    }

    /// Sonraki `frames` çizimde kareyi yeniden al ve pencereyi uyandır. Duraklatılmışken sarma ya
    /// da iz değişikliğinden sonra mpv'nin son karesi kaçırılmasın diye.
    pub fn refresh(&self, frames: u32) {
        self.refresh.fetch_max(frames, Ordering::AcqRel);
        if let Ok(w) = self.renderer().update.wake.lock()
            && let Some(w) = w.as_ref()
        {
            w();
        }
    }

    /// Zorunlu yenilemeden bir adım tüketir; kalmışsa `true`
    pub fn take_refresh(&self) -> bool {
        let mut n = self.refresh.load(Ordering::Acquire);
        while n > 0 {
            match self.refresh.compare_exchange_weak(n, n - 1, Ordering::AcqRel, Ordering::Acquire) {
                Ok(_) => return true,
                Err(now) => n = now,
            }
        }
        false
    }

    pub fn refreshing(&self) -> bool {
        self.refresh.load(Ordering::Acquire) > 0
    }

    pub fn has_wake(&self) -> bool {
        self.renderer().update.wake.lock().map(|w| w.is_some()).unwrap_or(false)
    }
}

/// Yazılım çizici: mpv'nin kareyi RGBA tampona çizdiği bağlam.
pub struct SoftwareRenderer {
    mpv: Arc<Mpv>,
    ctx: RenderCtx,
    /// Geri çağrıya verilen işaretçinin sahibi (bağlam bırakılana kadar yaşamalı)
    update: Arc<UpdateState>,
}

/// mpv'nin "yeni kare var" geri çağrısının paylaştığı durum. Geri çağrı mpv'nin iş parçacığında
/// çalışır; içinde mpv çağrılmaz, yalnızca bayrak kurulur ve pencereye yeniden çizim istenir.
#[derive(Default)]
pub struct UpdateState {
    dirty: AtomicBool,
    wake: std::sync::Mutex<Option<Box<dyn Fn() + Send + Sync>>>,
}

// SAFETY: yazılım çizici bağlamı iş parçacığına bağlı değildir (GL'den farklı); eşzamanlı
// erişimi `Player` içindeki Mutex önler.
unsafe impl Send for SoftwareRenderer {}

unsafe extern "C" fn on_update(data: *mut c_void) {
    // SAFETY: `data` SoftwareRenderer'ın tuttuğu Arc<UpdateState>'in içini gösterir
    let state = unsafe { &*(data as *const UpdateState) };
    state.dirty.store(true, Ordering::Release);
    if let Ok(w) = state.wake.lock()
        && let Some(w) = w.as_ref()
    {
        w();
    }
}

impl SoftwareRenderer {
    pub fn new(mpv: Arc<Mpv>) -> Result<Self, MpvError> {
        let api = mpv.api;
        let sw = c"sw";
        let mut params = [
            RenderParam { kind: PARAM_API_TYPE, data: sw.as_ptr() as *mut c_void },
            RenderParam { kind: PARAM_INVALID, data: std::ptr::null_mut() },
        ];
        let mut ctx: RenderCtx = std::ptr::null_mut();
        // SAFETY: parametre dizisi INVALID ile biter; ctx çıktısı denetleniyor
        let rc = unsafe { (api.render_create)(&mut ctx, mpv.handle, params.as_mut_ptr()) };
        if rc < 0 || ctx.is_null() {
            return Err(MpvError::Init(err_text(api, rc)));
        }
        let update = Arc::new(UpdateState { dirty: AtomicBool::new(true), wake: Default::default() });
        // SAFETY: Arc içeriği yerinde kalır; bağlam Drop'ta Arc'tan önce bırakılır
        unsafe { (api.render_set_update_callback)(ctx, Some(on_update), Arc::as_ptr(&update) as *mut c_void) };
        Ok(Self { mpv, ctx, update })
    }

    /// Yeni kare var mı (mpv güncelleme bildirdi mi); çağrı bayrağı sıfırlar
    pub fn take_dirty(&self) -> bool {
        if !self.update.dirty.swap(false, Ordering::AcqRel) {
            return false;
        }
        // SAFETY: bağlam bu iş parçacığında
        let flags = unsafe { (self.mpv.api.render_update)(self.ctx) };
        tracing::trace!(target: "video", flags, "render_update");
        flags & UPDATE_FRAME != 0
    }

    /// Kareyi `width`×`height` RGBA tampona çizer (satır adımı 64'ün katı). Saydamlık 255 yapılır.
    pub fn render(&self, width: u32, height: u32, buf: &mut Vec<u8>) -> Result<usize, MpvError> {
        let stride = (width as usize * 4).div_ceil(64) * 64;
        buf.resize(stride * height as usize, 0);
        let mut size: [c_int; 2] = [width as c_int, height as c_int];
        let mut stride_v: usize = stride;
        let format = c"rgb0";
        let mut params = [
            RenderParam { kind: PARAM_SW_SIZE, data: size.as_mut_ptr() as *mut c_void },
            RenderParam { kind: PARAM_SW_FORMAT, data: format.as_ptr() as *mut c_void },
            RenderParam { kind: PARAM_SW_STRIDE, data: &mut stride_v as *mut usize as *mut c_void },
            RenderParam { kind: PARAM_SW_POINTER, data: buf.as_mut_ptr() as *mut c_void },
            RenderParam { kind: PARAM_INVALID, data: std::ptr::null_mut() },
        ];
        // SAFETY: tampon stride*height bayt; parametreler çağrı süresince yaşıyor
        let rc = unsafe { (self.mpv.api.render_render)(self.ctx, params.as_mut_ptr()) };
        if rc < 0 {
            return Err(MpvError::Command(err_text(self.mpv.api, rc)));
        }
        // "rgb0"ın dördüncü baytı tanımsız: opak yap
        for a in buf.iter_mut().skip(3).step_by(4) {
            *a = 255;
        }
        Ok(stride)
    }
}

impl Drop for SoftwareRenderer {
    fn drop(&mut self) {
        // SAFETY: bağlam bir kez bırakılır; mpv tutamacı (Arc) hâlâ yaşıyor
        unsafe {
            (self.mpv.api.render_set_update_callback)(self.ctx, None, std::ptr::null_mut());
            (self.mpv.api.render_free)(self.ctx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn library_names_per_platform() {
        let c = candidates();
        assert!(!c.is_empty());
        let names: Vec<String> = c.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        if cfg!(windows) {
            assert!(names.contains(&"libmpv-2.dll".to_string()));
        } else {
            assert!(names.contains(&"libmpv.so.2".to_string()));
        }
    }
}
