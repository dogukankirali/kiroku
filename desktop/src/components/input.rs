//! Metin girdileri. Blitz 0.3 `placeholder` özniteliğini çizmediği için yer tutucu metni
//! girdinin arkasına konan ayrı bir öğedir (girdi boşken görünür).

use std::rc::Rc;

use dioxus::prelude::*;

use super::icon::{Icon, IconName};
use crate::state::ui::use_ui;

#[component]
pub fn SearchInput(
    value: String,
    #[props(into)] placeholder: String,
    on_input: EventHandler<String>,
    /// Kısayol ipucu (ör. "Ctrl K"); boşsa gösterilmez
    #[props(default, into)]
    shortcut: String,
    #[props(default, into)] id: Option<String>,
    #[props(default)] on_mounted: EventHandler<Rc<MountedData>>,
    #[props(default)] width: Option<f64>,
    /// Odak alınınca `true`, bırakılınca `false`
    #[props(default)]
    on_focus_change: EventHandler<bool>,
    /// Tuşlar önce buraya gelir (ör. öneri listesinde ↑/↓/Enter); işleyen yayılımı durdurur
    #[props(default)]
    on_key: EventHandler<KeyboardEvent>,
    /// Kısayol ipucuna tıklanınca (ör. "Ctrl K" komut paletini açar)
    #[props(default)]
    on_shortcut: Option<EventHandler<()>>,
) -> Element {
    let mut ui = use_ui();
    let style = width.map(|w| format!("width: {w}px;")).unwrap_or_default();
    let empty = value.is_empty();
    rsx! {
        label { class: "search", style: "{style}",
            Icon { name: IconName::Search, class: "icon-s".to_string() }
            div { class: "field-wrap",
                if empty {
                    span { class: "field-placeholder", aria_hidden: "true", "{placeholder}" }
                }
                input {
                    id,
                    class: "field-input",
                    r#type: "text",
                    aria_label: "{placeholder}",
                    value: "{value}",
                    onmounted: move |e: MountedEvent| on_mounted.call(e.data()),
                    oninput: move |e: FormEvent| on_input.call(e.value()),
                    onfocus: move |_| { ui.text_input_focused.set(true); on_focus_change.call(true) },
                    onblur: move |_| { ui.text_input_focused.set(false); on_focus_change.call(false) },
                    onkeydown: move |e: KeyboardEvent| {
                        on_key.call(e.clone());
                        if !e.propagates() {
                            return;
                        }
                        // Esc önce metni temizler, ikinci Esc odağı kabuğa bırakır (kabuk yakalar)
                        if e.key() == Key::Named(NamedKey::Escape) && !empty {
                            e.stop_propagation();
                            on_input.call(String::new());
                        }
                    },
                }
            }
            if !empty {
                div {
                    class: "search-clear",
                    role: "button",
                    aria_label: "Aramayı temizle",
                    onclick: move |e: MouseEvent| { e.stop_propagation(); on_input.call(String::new()) },
                    Icon { name: IconName::Close, class: "icon-s".to_string() }
                }
            } else if !shortcut.is_empty() {
                if let Some(cb) = on_shortcut {
                    span { class: "kbd clickable", title: "Komut paleti", id: "search-shortcut",
                        onclick: move |e: MouseEvent| { e.stop_propagation(); e.prevent_default(); cb.call(()) },
                        "{shortcut}"
                    }
                } else {
                    span { class: "kbd", "{shortcut}" }
                }
            }
        }
    }
}

#[component]
pub fn TextField(
    #[props(into)] label: String,
    value: String,
    on_input: EventHandler<String>,
    #[props(default, into)] placeholder: String,
    /// Doğrulama hatası; varsa alan kırmızı çerçeveyle ve altında mesajla gösterilir
    #[props(default)]
    error: Option<String>,
    #[props(default, into)] hint: String,
    #[props(default)] disabled: bool,
    #[props(default, into)] id: Option<String>,
    /// Şifre alanı: karakterler • ile gizlenir, göz düğmesi gösterir (bkz. aşağıdaki not)
    #[props(default)]
    password: bool,
    /// Enter'a basılınca (formu göndermek için)
    #[props(default)]
    on_enter: Option<EventHandler<()>>,
    /// Etiketin sağındaki küçük bağlantı (ör. "Şifremi unuttum")
    #[props(default)]
    label_action: Option<Element>,
    /// Açılınca odağı alır (web `autoFocus`). Blitz programla verilen odakta `focus` olayı
    /// göndermediği için metin girdisi bayrağı burada elle açılır (RENDERER_EVALUATION L4).
    #[props(default)]
    autofocus: bool,
    /// Kutunun sağındaki öğe (ör. "Tamamlandı olarak işaretle" düğmesi; web `endAdornment`)
    #[props(default)]
    trailing: Option<Element>,
    /// Odak bırakılınca (ör. URL alanını uygulamak için)
    #[props(default)]
    on_blur: Option<EventHandler<()>>,
    /// Çok satırlı metin (notlar): `textarea`
    #[props(default)]
    multiline: bool,
) -> Element {
    let mut ui = use_ui();
    let mut revealed = use_signal(|| false);
    let initial_text = use_hook(|| value.clone());
    let class = format!(
        "textfield{}{}{}",
        if error.is_some() { " invalid" } else { "" },
        if disabled { " disabled" } else { "" },
        if multiline { " multiline" } else { "" }
    );
    let empty = value.is_empty();
    // Blitz `type="password"` girdisini maskelemiyor (RENDERER_EVALUATION L14): metin saydam
    // çizilir, üstüne aynı eşaralıklı yazı tipinde • katmanı konur; imleç (caret-color) görünür kalır.
    let masked = password && !revealed();
    let bullets: String = "•".repeat(value.chars().count());
    rsx! {
        label { class: "{class}",
            div { class: "textfield-label",
                span { class: "t-label faint", "{crate::utils::text::tr_upper(&label)}" }
                if let Some(action) = label_action { {action} }
            }
            div { class: "textfield-box",
                div { class: "field-wrap",
                    if empty && !placeholder.is_empty() {
                        span { class: "field-placeholder", aria_hidden: "true", "{placeholder}" }
                    }
                    if masked && !empty {
                        span { class: "field-mask", aria_hidden: "true", "{bullets}" }
                    }
                    if multiline {
                        textarea {
                            id: id.clone(),
                            class: "field-input field-area",
                            aria_label: "{label}",
                            disabled,
                            value: "{value}",
                            oninput: move |e: FormEvent| on_input.call(e.value()),
                            onfocus: move |_| ui.text_input_focused.set(true),
                            onblur: move |_| { ui.text_input_focused.set(false); if let Some(h) = on_blur { h.call(()) } },
                            // Blitz çok satırlı düzenleyiciyi ilk kurarken metni `value`dan değil
                            // içerikten alıyor; yoksa var olan not/özet boş görünüyordu. Sonraki
                            // değişiklikler `value` ile gelir, içerik yalnızca ilk değerdir.
                            "{initial_text}"
                        }
                    } else {
                    input {
                        id,
                        class: if masked { "field-input masked" } else if password { "field-input mono" } else { "field-input" },
                        r#type: if password { "password" } else { "text" },
                        aria_label: "{label}",
                        disabled,
                        value: "{value}",
                        oninput: move |e: FormEvent| on_input.call(e.value()),
                        onfocus: move |_| ui.text_input_focused.set(true),
                        onblur: move |_| { ui.text_input_focused.set(false); if let Some(h) = on_blur { h.call(()) } },
                        onmounted: move |e: MountedEvent| {
                            if autofocus {
                                let el = e.data();
                                ui.text_input_focused.set(true);
                                spawn(async move {
                                    // Aynı karede kalkan bileşenler odağı kabuğa geri verebiliyor
                                    // (Ui::focus_shell); bir kare sonra odaklan
                                    crate::utils::time::sleep_ms(30).await;
                                    let _ = el.set_focus(true).await;
                                });
                            }
                        },
                        onkeydown: move |e: KeyboardEvent| {
                            if let Some(h) = on_enter && matches!(e.key(), Key::Named(NamedKey::Enter)) {
                                e.prevent_default();
                                e.stop_propagation();
                                h.call(());
                            }
                        },
                    }
                    }
                }
                if let Some(t) = trailing { {t} }
                if password {
                    div {
                        class: "field-reveal",
                        role: "button",
                        aria_label: if revealed() { "Şifreyi gizle" } else { "Şifreyi göster" },
                        title: if revealed() { "Şifreyi gizle" } else { "Şifreyi göster" },
                        onclick: move |e: MouseEvent| { e.prevent_default(); e.stop_propagation(); revealed.toggle() },
                        Icon { name: if revealed() { IconName::EyeOff } else { IconName::Eye }, class: "icon-s".to_string() }
                    }
                }
            }
            if let Some(err) = error {
                span { class: "field-error", role: "alert", "{err}" }
            } else if !hint.is_empty() {
                span { class: "field-hint", "{hint}" }
            }
        }
    }
}

pub const CSS: &str = r#"
.search {
  width: 320px; height: 38px; display: flex; align-items: center; gap: var(--space-2); flex-shrink: 1; min-width: 160px;
  padding: 0 var(--space-3); background: var(--surface-2); border: 1px solid var(--hairline); border-radius: var(--radius-m);
  color: var(--text-faint);
}
.search:hover { border-color: var(--text-faint); }
.search:focus-within { border-color: var(--accent); color: var(--text-muted); }
.field-wrap { position: relative; flex-grow: 1; min-width: 0; height: 30px; display: flex; align-items: center; }
.field-placeholder {
  position: absolute; left: 1px; top: 0; height: 30px; display: flex; align-items: center;
  color: var(--text-faint); font-size: 13.5px; white-space: nowrap; overflow: hidden; pointer-events: none;
}
.field-input {
  position: relative; width: 100%; height: 30px; border: none; outline: none; background: transparent;
  color: var(--text); font-family: var(--font-ui); font-size: 13.5px; padding: 0;
}
.search-clear { width: 22px; height: 22px; border-radius: 11px; display: flex; align-items: center; justify-content: center; cursor: pointer; color: var(--text-faint); }
.search-clear:hover { background: var(--surface-3); color: var(--text); }
.kbd { white-space: nowrap; font-size: 11px; color: var(--text-faint); border: 1px solid var(--hairline); border-radius: 5px; padding: 1px 6px; }

.textfield { display: flex; flex-direction: column; gap: 6px; min-width: 0; }
.textfield.multiline .textfield-box { height: auto; min-height: 84px; align-items: flex-start; padding-top: 8px; padding-bottom: 8px; }
.textfield.multiline .field-wrap { height: auto; min-height: 66px; align-items: flex-start; }
.field-area { height: 66px; min-height: 66px; resize: none; line-height: 1.45; }
.textfield-label { display: flex; align-items: center; justify-content: space-between; gap: var(--space-2); }
/* Blitz: flex-basis auto metin yeniden çizimde kelime kelime kırılıyordu (bkz. .pf-fill) */
.textfield-label > .t-label { flex: 1 1 0px; min-width: 0; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }
.field-input.masked, .field-input.mono, .field-mask { font-family: "Cascadia Mono", "Consolas", "DejaVu Sans Mono", "Noto Sans Mono", monospace; font-size: 14px; letter-spacing: 0; }
.field-input.masked { color: transparent; caret-color: var(--text); }
.field-mask { position: absolute; left: 0; top: 0; height: 30px; display: flex; align-items: center; color: var(--text); white-space: nowrap; overflow: hidden; right: 0; pointer-events: none; }
.field-reveal { width: 28px; height: 28px; border-radius: 14px; display: flex; align-items: center; justify-content: center; color: var(--text-faint); cursor: pointer; flex-shrink: 0; }
.field-reveal:hover { background: var(--surface-3); color: var(--text); }
.textfield-box {
  height: 38px; display: flex; align-items: center; padding: 0 var(--space-3);
  background: var(--surface-2); border: 1px solid var(--hairline); border-radius: var(--radius-m);
}
.textfield-box:hover { border-color: var(--text-faint); }
.textfield:focus-within .textfield-box { border-color: var(--accent); }
.textfield.invalid .textfield-box { border-color: var(--danger); }
.textfield.disabled { opacity: 0.5; }
.field-error { font-size: 12px; color: var(--danger); }
.field-hint { font-size: 12px; color: var(--text-faint); }
"#;

/// `DraftField` için biçimlendirici. Fonksiyon işaretçileri güvenilir biçimde
/// karşılaştırılamadığından props eşitliğinde hep eşit sayılır.
#[derive(Clone, Copy)]
pub struct Normalizer(pub fn(&str) -> String);

impl PartialEq for Normalizer {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// Yazılan metni olduğu gibi tutan, değeri ayrıştırılmış biçimde dışarı veren alan.
/// Denetimli `TextField` her tuşta `value`'yu yeniden biçimlendirdiği için "7." ya da
/// "Dram, " gibi yarım girişler kayboluyordu. Yerel metin, `normalize(yerel) == value`
/// olduğu sürece gösterilir; dışarıdan farklı bir değer gelirse (ör. IMDb'den doldurma)
/// o değer kazanır.
#[component]
pub fn DraftField(
    #[props(into)] id: String,
    #[props(into)] label: String,
    value: String,
    normalize: Normalizer,
    on_input: EventHandler<String>,
    #[props(default, into)] placeholder: String,
    #[props(default)] disabled: bool,
    #[props(default)] error: Option<String>,
) -> Element {
    let mut local = use_signal(|| value.clone());
    let shown = {
        let l = local.read();
        if (normalize.0)(&l) == value { l.clone() } else { value.clone() }
    };
    rsx! {
        TextField { id, label, value: shown, placeholder, disabled, error,
            on_input: move |v: String| {
                local.set(v.clone());
                on_input.call(v);
            }
        }
    }
}
