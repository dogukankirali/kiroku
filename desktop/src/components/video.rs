//! Video yüzeyi: libmpv'nin yazılım çizicisinin karelerini Blitz'in özel bileşen API'siyle
//! (`<object data=…>` → `blitz_dom::Widget`) gösterir. Kare, bileşenin o anki boyutunda çizilir
//! (mpv ölçekler ve en-boy oranını korur); altyazılar mpv tarafından kareye işlenir.
//!
//! Oynarken bileşen sürekli yeniden çizim ister; duraklatılınca istemez (boşta CPU harcamaz).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use anyrender::{PaintScene, RenderContext, Scene};
use blitz_dom::node::ComputedStyles;
use dioxus::prelude::*;
use dioxus_native::CustomWidgetAttr;
use peniko::kurbo::Affine;
use peniko::{Blob, ImageAlphaType, ImageBrush, ImageData, ImageFormat};

use crate::native::mpv::Player;

/// Kare genişliği 16'nın katına yuvarlanır: satır adımı (genişlik × 4) 64'ün katı olur, mpv'nin
/// hızlı yolu kullanılır ve tampon aralıksız kalır.
pub fn frame_size(width: u32, height: u32) -> (u32, u32) {
    let w = (width.min(3840) / 16) * 16;
    let h = height.min(2160);
    (w, h)
}

struct VideoWidget {
    player: Arc<Player>,
    wakes: bool,
    playing: Arc<AtomicBool>,
    last: Option<ImageData>,
    size: (u32, u32),
}

impl blitz_dom::Widget for VideoWidget {
    fn destroy_surfaces(&mut self) {
        self.last = None;
    }

    fn requires_redraw(&self) -> bool {
        // Pencereyi uyandıran geri çağrı varsa mpv yalnızca yeni karede çizim ister; yoksa oynarken sürekli
        (self.playing.load(Ordering::Acquire) && !self.wakes) || self.player.refreshing()
    }

    fn paint(&mut self, _ctx: &mut dyn RenderContext, _styles: &ComputedStyles, width: u32, height: u32, _scale: f64) -> Scene {
        let mut scene = Scene::new();
        let (w, h) = frame_size(width, height);
        if w == 0 || h == 0 {
            return scene;
        }
        let player = self.player.clone();
        let renderer = player.renderer();
        let resized = self.size != (w, h);
        let dirty = renderer.take_dirty();
        let forced = self.player.take_refresh();
        tracing::trace!(target: "video", dirty, forced, resized, "paint");
        if dirty || forced || resized || self.last.is_none() {
            let mut buf = Vec::new();
            match renderer.render(w, h, &mut buf) {
                Ok(_) => {
                    self.size = (w, h);
                    self.last = Some(ImageData {
                        data: Blob::new(Arc::new(buf)),
                        format: ImageFormat::Rgba8,
                        alpha_type: ImageAlphaType::Alpha,
                        width: w,
                        height: h,
                    });
                }
                Err(e) => tracing::warn!(error = %e, "kare çizilemedi"),
            }
        }
        if let Some(img) = &self.last {
            // Yuvarlamadan kalan birkaç piksel ortalanır
            let dx = ((width - img.width) / 2) as f64;
            scene.draw_image(ImageBrush::new(img.clone()).as_ref(), Affine::translate((dx, 0.0)));
        }
        scene
    }
}

/// Oynatıcı yüzeyi. `playing` oynatma sürerken `true` tutulmalı (sürekli çizim için).
#[component]
pub fn VideoSurface(player: ReadSignal<PlayerRef>, playing: ReadSignal<bool>, #[props(default, into)] id: Option<String>) -> Element {
    let flag = use_hook(|| Arc::new(AtomicBool::new(false)));
    let f = flag.clone();
    use_effect(move || f.store(playing(), Ordering::Release));
    let widget = use_hook(|| {
        let p = player.peek().0.clone();
        // Gerçek pencerede mpv her yeni karede yeniden çizim ister (headless testlerde pencere yok)
        if let Some(window) = try_consume_context::<Arc<dyn dioxus_native::winit::window::Window>>() {
            p.set_wake(move || window.request_redraw());
        }
        CustomWidgetAttr::new(VideoWidget { wakes: p.has_wake(), player: p, playing: flag.clone(), last: None, size: (0, 0) })
    });
    rsx! {
        object { id, class: "video-surface", data: widget }
    }
}

/// Props karşılaştırması için ince sarmalayıcı (aynı oynatıcı aynı sayılır)
#[derive(Clone)]
pub struct PlayerRef(pub Arc<Player>);

impl PartialEq for PlayerRef {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

pub const CSS: &str = r#"
.video-surface { display: block; width: 100%; height: 100%; background: #000; }
"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_size_aligns_width() {
        assert_eq!(frame_size(1101, 620), (1088, 620));
        assert_eq!(frame_size(8000, 5000), (3840, 2160));
        assert_eq!(frame_size(10, 10), (0, 10));
    }
}
