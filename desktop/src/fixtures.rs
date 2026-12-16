//! Renderer prototipinin test verisi.
//!
//! Bu modül yalnızca Faz 1 ölçümleri içindir: Blitz'in büyük ızgaraları, raster görselleri ve
//! metni nasıl çizdiğini ağdan bağımsız denemek için sentetik kayıtlar ve PNG afişler üretir.
//! Gerçek uygulamada veri Kiroku API'sinden gelir (Faz 3); bu modül oraya taşınmayacak.

use base64::Engine as _;

use crate::models::{Anime, MediaItem, WatchState};

const TITLES: &[(&str, &str)] = &[
    ("Kaze no Kioku", "Memory of the Wind"),
    ("Tsuki to Kitsune", "The Moon and the Fox"),
    ("Hoshizora Toshokan", "Starlit Library"),
    ("Aoi Kaidan", "The Blue Staircase"),
    ("Yoru no Kissaten", "Night Café"),
    ("Sakura Koubou", "Cherry Workshop"),
    ("Tetsu no Hana", "Iron Blossom"),
    ("Shiroi Ressha", "White Train"),
    ("Kumo no Ue", "Above the Clouds"),
    ("Umi no Tegami", "Letters from the Sea"),
    ("Kage Boushi", "Shadow Hat"),
    ("Hikari no Machi", "City of Light"),
    ("Mizu Kagami", "Water Mirror"),
    ("Akai Ito", "The Red Thread"),
    ("Fuyu no Uta", "Winter Song"),
    ("Yume Nikki Kissa", "Dream Diary Café"),
    ("Kokoro Densha", "Heart Line"),
    ("Ginga Yuubin", "Galaxy Post"),
    ("Hanabi Shoutengai", "Fireworks Arcade"),
    ("Kitsune Tsuki", "Fox-Possessed"),
    ("Ame Furu Mori", "Rainy Forest"),
    ("Sora Iro Pen", "Sky-Colored Pen"),
    ("Doro no Ou", "King of Mud"),
    ("Tokei Jikake", "Clockwork"),
];

const GENRES: &[&str] =
    &["Drama", "Mystery", "Slice of Life", "Fantasy", "Action", "Romance", "Sci-Fi", "Comedy", "Supernatural", "Adventure"];
const FORMATS: &[&str] = &["TV", "TV", "TV", "Film", "OVA", "ONA"];

/// Afiş renk çiftleri (üst, alt). Tasarım paletinin dışında kalmasın diye koyu ve doygunluğu düşük.
const POSTER_PALETTES: &[([u8; 3], [u8; 3])] = &[
    ([92, 74, 170], [20, 18, 40]),
    ([170, 84, 98], [34, 16, 26]),
    ([58, 128, 150], [12, 26, 36]),
    ([176, 134, 66], [38, 26, 14]),
    ([84, 150, 112], [14, 32, 26]),
    ([136, 92, 160], [30, 18, 38]),
    ([70, 96, 170], [14, 20, 42]),
    ([160, 110, 80], [36, 20, 16]),
];

/// `count` adet sentetik kayıt üretir. Afişler 8 farklı PNG'den döngüyle seçilir.
pub fn sample_items(count: usize) -> Vec<MediaItem> {
    let posters: Vec<String> = (0..POSTER_PALETTES.len()).map(poster_data_uri).collect();
    (0..count)
        .map(|i| {
            let (title, subtitle) = TITLES[i % TITLES.len()];
            let season = i / TITLES.len();
            let status = WatchState::ALL[(i * 7 + i / 3) % WatchState::ALL.len()];
            let episodes = [12, 13, 24, 26, 1, 10, 48][i % 7];
            let watched = match status {
                WatchState::Completed => episodes,
                WatchState::Planning => 0,
                _ => ((i * 5) % (episodes as usize + 1)) as i64,
            };
            MediaItem {
                id: i as i64 + 1,
                title: if season == 0 { title.to_string() } else { format!("{title} {}", season + 1) },
                subtitle: subtitle.to_string(),
                year: (1998 + (i * 3) % 28).to_string(),
                format: FORMATS[i % FORMATS.len()].to_string(),
                episodes,
                watched,
                score: if matches!(status, WatchState::Planning) { 0.0 } else { (50 + (i * 37) % 50) as f64 },
                genres: (0..3).map(|k| GENRES[(i + k * 3) % GENRES.len()].to_string()).collect(),
                poster: posters[i % posters.len()].clone(),
                status,
            }
        })
        .collect()
}

const AIR_STATUS: &[&str] = &["Finished", "Finished", "Currently Airing", "Finished", "Not yet aired"];
const SERIES: &[&str] = &["", "", "Kaze Serisi", "", "Tsuki Monogatari", ""];

/// Tablo denemesi için web'in `get-anime-table` yanıtıyla aynı biçimde sentetik anime kayıtları.
/// Bütün hücre durumları görünsün diye karışık: izlenecek (P rozeti), tamamlanmış, yarıda,
/// bölüm sayısı bilinmeyen, puansız (-1), film/TV, yayında olan ve sıradaki bölümü belli olan.
pub fn sample_anime(count: usize) -> Vec<Anime> {
    let posters: Vec<String> = (0..POSTER_PALETTES.len()).map(poster_data_uri).collect();
    (0..count)
        .map(|i| {
            let (title, english) = TITLES[i % TITLES.len()];
            let season = i / TITLES.len();
            let is_movie = i % 9 == 4;
            let total = if is_movie { 1 } else { [12, 13, 24, 26, 0, 10, 48][i % 7] };
            let plan = (i + i / TITLES.len()) % 6 == 2;
            let watched = match i % 5 {
                _ if plan => 0,
                0 => total,
                1 => (total / 2).max(1),
                2 => 0,
                3 => total.min(3),
                _ => total,
            };
            let status = AIR_STATUS[i % AIR_STATUS.len()];
            let airing = status == "Currently Airing";
            let series = SERIES[i % SERIES.len()];
            let genres: Vec<&str> = (0..(2 + i % 4)).map(|k| GENRES[(i + k * 3) % GENRES.len()]).collect();
            Anime {
                id: i as i64 + 1,
                name: if season == 0 { title.to_string() } else { format!("{title} {}", season + 1) },
                english_name: if i % 4 == 3 { String::new() } else { english.to_string() },
                anime_status: status.to_string(),
                watch_status: watched,
                total_episodes: total,
                is_movie,
                genre: genres.join(", "),
                score: if plan || i % 11 == 7 { -1.0 } else { (35 + (i * 37) % 66) as f64 },
                mal_score: 6.5 + ((i * 13) % 30) as f64 / 10.0,
                notes: if i % 7 == 1 { "Örnek not: ikinci yarısı çok daha iyi.".to_string() } else { String::new() },
                anime_link: if i % 3 == 0 { "https://example.com/izle".to_string() } else { String::new() },
                mal_anime_link: format!("https://myanimelist.net/anime/{}", 1000 + i),
                cover: posters[i % posters.len()].clone(),
                series: if series.is_empty() { 0 } else { 1 + (i % SERIES.len()) as i64 },
                series_name: series.to_string(),
                plan_to_watch: plan,
                in_my_list: !plan,
                anilist_id: 2000 + i as i64,
                next_episode: if airing { (watched + 1).max(1) } else { 0 },
                next_episode_at: if airing { format!("2026-12-{:02}T15:00:00Z", 16 + i % 12) } else { String::new() },
                aired_episodes: if airing { watched + 1 } else { 0 },
                started_at: if watched > 0 { format!("2025-{:02}-{:02}", 1 + i % 12, 1 + i % 28) } else { String::new() },
                finished_at: if watched > 0 && watched == total {
                    if i % 10 == 0 { "2000-01-01".to_string() } else { format!("2025-{:02}-15", 1 + i % 12) }
                } else {
                    String::new()
                },
                wait_list: false,
                start_date: (1998 + (i * 3) % 28).to_string(),
            }
        })
        .collect()
}

/// 160×240 dikey degrade + ince yatay çizgili bir PNG'yi `data:` adresi olarak döndürür.
pub fn poster_data_uri(index: usize) -> String {
    let png = poster_png(index);
    format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png))
}

pub fn poster_png(index: usize) -> Vec<u8> {
    const W: u32 = 160;
    const H: u32 = 240;
    let (top, bottom) = POSTER_PALETTES[index % POSTER_PALETTES.len()];
    let mut pixels = Vec::with_capacity((W * H * 3) as usize);
    for y in 0..H {
        let t = y as f32 / (H - 1) as f32;
        let stripe = if (y / 6) % 2 == 0 { 1.0 } else { 0.94 };
        for x in 0..W {
            // Sağ üstte yumuşak bir "ay" lekesi: görsel ölçek/kırpma hatalarını gözle fark etmek için
            let dx = x as f32 - 118.0;
            let dy = y as f32 - 62.0;
            let moon = (1.0 - ((dx * dx + dy * dy).sqrt() / 34.0)).clamp(0.0, 1.0);
            for c in 0..3 {
                let base = top[c] as f32 * (1.0 - t) + bottom[c] as f32 * t;
                let v = base * stripe + moon * (236.0 - base) * 0.85;
                pixels.push(v.clamp(0.0, 255.0) as u8);
            }
        }
    }
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, W, H);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().expect("PNG başlığı yazılamadı");
        writer.write_image_data(&pixels).expect("PNG verisi yazılamadı");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_requested_count_with_valid_posters() {
        let items = sample_items(500);
        assert_eq!(items.len(), 500);
        assert!(items.iter().all(|i| i.poster.starts_with("data:image/png;base64,")));
        assert!(items.iter().all(|i| i.watched <= i.episodes));
        // Aynı adlar sezon numarasıyla ayrışır
        assert_eq!(items[TITLES.len()].title, format!("{} 2", TITLES[0].0));
    }

    #[test]
    fn sample_anime_covers_every_cell_state() {
        use crate::utils::anime::{EpisodeCell, episode_cell};
        let rows = sample_anime(60);
        assert!(rows.iter().any(|a| episode_cell(a) == EpisodeCell::PlanToWatch));
        assert!(rows.iter().any(|a| episode_cell(a) == EpisodeCell::Completed));
        assert!(rows.iter().any(|a| matches!(episode_cell(a), EpisodeCell::Progress { total, .. } if total > 0)));
        assert!(rows.iter().any(|a| a.total_episodes == 0));
        assert!(rows.iter().any(|a| a.score == -1.0));
        assert!(rows.iter().any(|a| a.is_movie));
        assert!(rows.iter().any(|a| a.anime_status == "Currently Airing" && !a.next_episode_at.is_empty()));
    }

    #[test]
    fn poster_is_a_decodable_png() {
        let bytes = poster_png(3);
        let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        let reader = decoder.read_info().unwrap();
        assert_eq!((reader.info().width, reader.info().height), (160, 240));
    }
}
