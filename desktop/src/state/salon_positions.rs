//! Salon'da bölüm başına kalınan saniye (web `localStorage["kirokuSalonPos:{id}:{file}"]`).
//!
//! Oynatırken birkaç saniyede bir yazıldığı için genel tercihlerden ayrı, küçük bir dosyada
//! (`config/salon-positions.json`) tutulur; tercihler sinyali her yazımda bütün kabuğu yeniden
//! çizdirmesin. Dosya yolu verilmezse (testler) yalnızca bellekte kalır.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

/// Kayıt üst sınırı; aşılınca en eski güncellenen atılır
const MAX: usize = 1000;

#[derive(Default)]
struct Store {
    path: Option<PathBuf>,
    /// anahtar → (saniye, güncellenme sırası)
    map: BTreeMap<String, (u32, u64)>,
    tick: u64,
}

static STORE: Mutex<Option<Store>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut Store) -> R) -> R {
    let mut g = STORE.lock().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(Store::default))
}

/// Açılışta bir kez: dosyadan okur
pub fn init(path: PathBuf) {
    let map: BTreeMap<String, (u32, u64)> =
        std::fs::read_to_string(&path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
    with(|s| {
        s.tick = map.values().map(|v| v.1).max().unwrap_or(0);
        s.map = map;
        s.path = Some(path);
    });
}

pub fn get(key: &str) -> u32 {
    with(|s| s.map.get(key).map(|v| v.0).unwrap_or(0))
}

/// Saniyeyi yazar (`None` siler) ve dosyaya kaydeder
pub fn set(key: &str, seconds: Option<u32>) {
    let snapshot = with(|s| {
        match seconds {
            Some(sec) => {
                s.tick += 1;
                let t = s.tick;
                s.map.insert(key.to_string(), (sec, t));
                while s.map.len() > MAX {
                    let oldest = s.map.iter().min_by_key(|(_, v)| v.1).map(|(k, _)| k.clone()).expect("boş değil");
                    s.map.remove(&oldest);
                }
            }
            None => {
                s.map.remove(key)?;
            }
        }
        s.path.clone().map(|p| (p, serde_json::to_string(&s.map).unwrap_or_default()))
    });
    if let Some((path, text)) = snapshot {
        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let tmp = path.with_extension("json.tmp");
        if let Err(err) = std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, &path)) {
            tracing::warn!(%err, "Salon konumu kaydedilemedi");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_get_remove() {
        set("9:test/a.mkv", Some(42));
        assert_eq!(get("9:test/a.mkv"), 42);
        set("9:test/a.mkv", None);
        assert_eq!(get("9:test/a.mkv"), 0);
    }
}
