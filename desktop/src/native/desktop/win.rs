//! Windows uygulaması. Win32 çağrıları `windows` crate'iyle; tepsi `tray-icon` ile.

use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

use dioxus_native::winit::raw_window_handle::RawWindowHandle;
use dioxus_native::winit::window::Window;
use windows::Win32::Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Storage::EnhancedStorage::PKEY_AppUserModel_ID;
use windows::Win32::System::Com::StructuredStorage::{PROPVARIANT, PropVariantClear};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemAlloc, IPersistFile,
};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_READ, KEY_SET_VALUE, REG_SZ, RRF_RT_REG_SZ, RegCloseKey, RegDeleteValueW, RegGetValueW, RegOpenKeyExW,
    RegSetValueExW,
};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::System::Variant::VT_LPWSTR;
use windows::Win32::UI::Shell::PropertiesSystem::IPropertyStore;
use windows::Win32::UI::Shell::{
    DefSubclassProc, FOLDERID_Programs, IShellLinkW, KF_FLAG_DEFAULT, SHGetKnownFolderPath, SetCurrentProcessExplicitAppUserModelID,
    SetWindowSubclass, ShellLink,
};
use windows::Win32::UI::WindowsAndMessaging::{
    ASFW_ANY, AllowSetForegroundWindow, HWND_BROADCAST, IsIconic, PostMessageW, RegisterWindowMessageW, SW_HIDE, SW_RESTORE, SW_SHOW,
    SetForegroundWindow, ShowWindow, WM_CLOSE,
};
use windows::core::{HSTRING, Interface, PCWSTR, PWSTR, w};

use super::{APP_ID, CLOSE_TO_TRAY, LaunchArgs};

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const RUN_VALUE: PCWSTR = w!("Kiroku");
const SHORTCUT_NAME: &str = "Kiroku.lnk";

/// Ana pencere (alt sınıf kurulduktan sonra); tepsi menüsü ve diğer örneğin mesajları kullanır
static MAIN_HWND: AtomicIsize = AtomicIsize::new(0);
/// Çıkış istendi: WM_CLOSE artık pencereyi gizlemez, uygulamayı kapatır
static QUITTING: AtomicBool = AtomicBool::new(false);
/// "Tepside çalışıyor" bildirimi oturumda bir kez
static HIDE_NOTICE_SHOWN: AtomicBool = AtomicBool::new(false);

thread_local! {
    /// Tepsi simgesi ana iş parçacığında yaşar (Win32 mesaj döngüsü orada)
    static TRAY: RefCell<Option<tray_icon::TrayIcon>> = const { RefCell::new(None) };
}

fn messages() -> (u32, u32) {
    static IDS: OnceLock<(u32, u32)> = OnceLock::new();
    *IDS.get_or_init(|| unsafe {
        (RegisterWindowMessageW(w!("Kiroku.Desktop.Activate")), RegisterWindowMessageW(w!("Kiroku.Desktop.Quit")))
    })
}

pub fn init_process() {
    // SAFETY: işlem başında, pencere açılmadan bir kez
    if let Err(err) = unsafe { SetCurrentProcessExplicitAppUserModelID(&HSTRING::from(APP_ID)) } {
        tracing::warn!(%err, "uygulama kimliği ayarlanamadı");
    }
}

/// Birincil örnek mi. Değilse çalışan örneğe "öne gel" (ya da `--quit` ile "kapan") mesajı
/// gönderilir ve bu işlem pencere açmadan çıkmalıdır.
pub fn single_instance(args: &LaunchArgs) -> bool {
    // SAFETY: adlandırılmış muteks; tutamaç işlem boyunca açık kalır (bilerek bırakılmaz)
    let already = unsafe {
        let handle = CreateMutexW(None, false, w!("Local\\Kiroku.Desktop.Instance"));
        let exists = GetLastError() == ERROR_ALREADY_EXISTS;
        if let Err(err) = &handle {
            tracing::warn!(%err, "tek örnek denetimi yapılamadı");
            return !args.quit;
        }
        exists
    };
    if !already {
        return !args.quit;
    }
    let (activate, quit) = messages();
    let msg = if args.quit { quit } else { activate };
    // SAFETY: yayın yalnızca bizim kayıtlı mesajımızı taşır; diğer pencereler tanımaz
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        let _ = PostMessageW(Some(HWND_BROADCAST), msg, WPARAM(0), LPARAM(0));
    }
    tracing::info!(quit = args.quit, "Kiroku zaten çalışıyor; mesaj gönderildi");
    false
}

/// Pencere açmadan çalışan komutlar (`--register`, `--unregister`)
pub fn run_command(args: &LaunchArgs) {
    if args.register
        && let Err(err) = register()
    {
        tracing::warn!(%err, "kısayol oluşturulamadı");
    }
    if args.unregister {
        let _ = std::fs::remove_file(shortcut_path().unwrap_or_default());
        let _ = set_autostart(false);
        tracing::info!("kısayol ve otomatik başlatma kaldırıldı");
    }
}

fn hwnd_of(window: &dyn Window) -> Option<HWND> {
    let handle = window.rwh_06_window_handle().window_handle().ok()?;
    match handle.as_raw() {
        RawWindowHandle::Win32(h) => Some(HWND(h.hwnd.get() as *mut _)),
        _ => None,
    }
}

/// Ana pencereye alt sınıf (kapatınca gizle, diğer örneğin mesajları) ve tepsi simgesi kurar.
/// Ana iş parçacığında, pencere oluştuktan sonra bir kez çağrılır.
pub fn attach_window(window: &dyn Window) {
    let Some(hwnd) = hwnd_of(window) else {
        tracing::warn!("pencere tutamacı alınamadı; tepsi kurulmadı");
        return;
    };
    if MAIN_HWND.swap(hwnd.0 as isize, Ordering::AcqRel) != 0 {
        return;
    }
    // SAFETY: pencere bu iş parçacığına ait ve uygulama boyunca yaşar
    if !unsafe { SetWindowSubclass(hwnd, Some(subclass_proc), 1, 0) }.as_bool() {
        tracing::warn!("pencere alt sınıfı kurulamadı");
    }
    create_tray();
    // Kurulu sürümde kısayol silinmişse yeniden oluşturulur (bildirimler için gerekli)
    if is_installed() && !shortcut_path().is_some_and(|p| p.exists()) {
        let _ = register();
    }
}

unsafe extern "system" fn subclass_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _id: usize, _data: usize) -> LRESULT {
    let (activate, quit) = messages();
    if msg == WM_CLOSE && CLOSE_TO_TRAY.load(Ordering::Acquire) && !QUITTING.load(Ordering::Acquire) {
        // SAFETY: kendi penceremiz
        unsafe {
            let _ = ShowWindow(hwnd, SW_HIDE);
        }
        if !HIDE_NOTICE_SHOWN.swap(true, Ordering::AcqRel) {
            crate::native::notify::show_text("Kiroku arka planda çalışıyor", "Tepsideki simgeden yeniden açabilir ya da çıkabilirsin.");
        }
        tracing::info!("pencere tepsiye gizlendi");
        return LRESULT(0);
    }
    if msg == activate {
        show_main();
        return LRESULT(0);
    }
    if msg == quit {
        request_quit();
        return LRESULT(0);
    }
    // SAFETY: işlenmeyen mesajlar zincirdeki bir sonraki pencere işlevine
    unsafe { DefSubclassProc(hwnd, msg, wparam, lparam) }
}

fn main_hwnd() -> Option<HWND> {
    let raw = MAIN_HWND.load(Ordering::Acquire);
    (raw != 0).then_some(HWND(raw as *mut _))
}

/// Gizli ya da simge durumundaki pencereyi gösterir ve öne getirir
fn show_main() {
    let Some(hwnd) = main_hwnd() else { return };
    // SAFETY: kendi penceremiz
    unsafe {
        let _ = ShowWindow(hwnd, if IsIconic(hwnd).as_bool() { SW_RESTORE } else { SW_SHOW });
        let _ = SetForegroundWindow(hwnd);
    }
}

/// Uygulamadan gerçekten çık (tepsi menüsü, güncelleme, kurulum paketi)
pub fn request_quit() {
    QUITTING.store(true, Ordering::Release);
    TRAY.with(|t| t.borrow_mut().take());
    if let Some(hwnd) = main_hwnd() {
        // SAFETY: WM_CLOSE winit'e ulaşır; Blitz pencereyi kapatıp döngüden çıkar
        unsafe {
            let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    } else {
        std::process::exit(0);
    }
}

fn tray_icon_image() -> Option<tray_icon::Icon> {
    let decoder = png::Decoder::new(std::io::Cursor::new(include_bytes!("../../../assets/icon-32.png").as_slice()));
    let mut reader = decoder.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    buf.truncate(info.buffer_size());
    if info.color_type != png::ColorType::Rgba {
        return None;
    }
    tray_icon::Icon::from_rgba(buf, info.width, info.height).ok()
}

fn create_tray() {
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

    let show = MenuItem::new("Kiroku'yu aç", true, None);
    let quit = MenuItem::new("Çıkış", true, None);
    let menu = Menu::new();
    if menu.append_items(&[&show, &PredefinedMenuItem::separator(), &quit]).is_err() {
        return;
    }
    let (show_id, quit_id) = (show.id().clone(), quit.id().clone());
    MenuEvent::set_event_handler(Some(std::sync::Arc::new(move |e: MenuEvent| {
        if e.id == show_id {
            show_main();
        } else if e.id == quit_id {
            request_quit();
        }
    })));
    TrayIconEvent::set_event_handler(Some(|e: TrayIconEvent| match e {
        TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } => show_main(),
        TrayIconEvent::DoubleClick { .. } => show_main(),
        _ => {}
    }));
    let mut builder = TrayIconBuilder::new().with_tooltip("Kiroku").with_menu(Box::new(menu)).with_menu_on_left_click(false);
    if let Some(icon) = tray_icon_image() {
        builder = builder.with_icon(icon);
    }
    match builder.build() {
        Ok(tray) => TRAY.with(|t| *t.borrow_mut() = Some(tray)),
        Err(err) => tracing::warn!(%err, "tepsi simgesi oluşturulamadı"),
    }
}

// ---- Windows ile başlat (HKCU\...\Run) ----

fn exe_path() -> Option<PathBuf> {
    std::env::current_exe().ok()
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn open_run_key(access: windows::Win32::System::Registry::REG_SAM_FLAGS) -> Option<HKEY> {
    let mut key = HKEY::default();
    // SAFETY: çıktı tutamacı yalnızca başarıda kullanılır ve kapatılır
    unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, RUN_KEY, None, access, &mut key) }.is_ok().then_some(key)
}

pub fn autostart_enabled() -> bool {
    let Some(key) = open_run_key(KEY_READ) else { return false };
    let mut size = 0u32;
    // SAFETY: yalnızca değerin var olup olmadığı soruluyor (boyut)
    let ok = unsafe { RegGetValueW(key, None, RUN_VALUE, RRF_RT_REG_SZ, None, None, Some(&mut size)) }.is_ok();
    unsafe {
        let _ = RegCloseKey(key);
    }
    ok
}

pub fn set_autostart(on: bool) -> Result<(), String> {
    let key = open_run_key(KEY_SET_VALUE).ok_or("Kayıt defteri anahtarı açılamadı")?;
    let result = if on {
        let exe = exe_path().ok_or("Uygulama yolu bulunamadı")?;
        let data = wide(&format!("\"{}\" --hidden", exe.display()));
        let bytes = unsafe { std::slice::from_raw_parts(data.as_ptr() as *const u8, data.len() * 2) };
        // SAFETY: REG_SZ, sonu sıfırla biten UTF-16
        unsafe { RegSetValueExW(key, RUN_VALUE, None, REG_SZ, Some(bytes)) }
    } else {
        // SAFETY: değer yoksa hata döner; önemsiz
        let r = unsafe { RegDeleteValueW(key, RUN_VALUE) };
        if r.is_err() { windows::Win32::Foundation::ERROR_SUCCESS } else { r }
    };
    unsafe {
        let _ = RegCloseKey(key);
    }
    result.ok().map_err(|e| format!("Kayıt defterine yazılamadı: {e}"))?;
    tracing::info!(on, "Windows ile başlat");
    Ok(())
}

// ---- Başlat menüsü kısayolu (AUMID ile; Windows toast bildirimleri için gerekli) ----

fn shortcut_path() -> Option<PathBuf> {
    // SAFETY: dönen bellek CoTaskMemFree ile değil, PWSTR::to_string sonrası işletim sistemine bırakılır
    let dir = unsafe { SHGetKnownFolderPath(&FOLDERID_Programs, KF_FLAG_DEFAULT, None) }.ok()?;
    let s = unsafe { dir.to_string() }.ok()?;
    Some(PathBuf::from(s).join(SHORTCUT_NAME))
}

/// Kurulum paketiyle kurulmuş mu (exe'nin yanında kaldırıcı var)
pub fn is_installed() -> bool {
    exe_path().and_then(|p| p.parent().map(|d| d.join("uninstall.exe").exists())).unwrap_or(false)
}

/// Bildirimlerde kullanılacak uygulama kimliği: kısayol varsa bizimki, yoksa Windows'un
/// varsayılanı (notify-rust'ın PowerShell kimliği; bildirim yine görünür)
pub fn toast_app_id() -> Option<&'static str> {
    shortcut_path().is_some_and(|p| p.exists()).then_some(APP_ID)
}

/// Başlat menüsüne uygulama kimlikli kısayol yazar
pub fn register() -> Result<(), String> {
    let exe = exe_path().ok_or("Uygulama yolu bulunamadı")?;
    let lnk = shortcut_path().ok_or("Başlat menüsü klasörü bulunamadı")?;
    // SAFETY: COM nesneleri bu işlevde oluşturulup bırakılır; PROPVARIANT CoTaskMemAlloc ile
    // ayrılır ve PropVariantClear ile serbest bırakılır
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let link: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(|e| e.to_string())?;
        let exe_w = HSTRING::from(exe.as_os_str());
        link.SetPath(&exe_w).map_err(|e| e.to_string())?;
        if let Some(dir) = exe.parent() {
            let _ = link.SetWorkingDirectory(&HSTRING::from(dir.as_os_str()));
        }
        let _ = link.SetDescription(w!("Kiroku: anime, dizi, film ve kitap arşivi"));
        let _ = link.SetIconLocation(&exe_w, 0);
        let store: IPropertyStore = link.cast().map_err(|e| e.to_string())?;
        let id = wide(APP_ID);
        let mem = CoTaskMemAlloc(id.len() * 2) as *mut u16;
        if mem.is_null() {
            return Err("Bellek ayrılamadı".into());
        }
        std::ptr::copy_nonoverlapping(id.as_ptr(), mem, id.len());
        let mut pv = PROPVARIANT::default();
        (*pv.Anonymous.Anonymous).vt = VT_LPWSTR;
        (*pv.Anonymous.Anonymous).Anonymous.pwszVal = PWSTR(mem);
        let set = store.SetValue(&PKEY_AppUserModel_ID, &pv);
        let _ = PropVariantClear(&mut pv);
        set.map_err(|e| e.to_string())?;
        store.Commit().map_err(|e| e.to_string())?;
        let file: IPersistFile = link.cast().map_err(|e| e.to_string())?;
        file.Save(&HSTRING::from(lnk.as_os_str()), true).map_err(|e| e.to_string())?;
    }
    tracing::info!("Başlat menüsü kısayolu yazıldı");
    Ok(())
}
