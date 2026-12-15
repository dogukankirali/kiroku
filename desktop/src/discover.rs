//! Kişiye özel keşif önerileri (web `lib/discover.ts` ile aynı algoritma; AniList istemci tarafında).
//!
//! 1. Zevk profili: kullanıcının puanlarından tür ağırlıkları (ortalamanın üstü türü güçlendirir).
//! 2. Tohumlar: ortalamanın üstünde puanlananlardan ağırlıklı rastgele 4 tanesi; AniList'in
//!    "bunu sevenler şunu da sevdi" önerileri alınır.
//! 3. Tür keşfi: sevilen türlerden ağırlıklı rastgele 2 tanesiyle rastgele bir sayfadan yüksek puanlılar.
//! 4. Arşivdekiler, izlenmeyen serinin devam sezonları ve özel bölüm/özetler elenir.
//! 5. Puan = tür uyumu + tohum desteği + AniList puanı; son seçim ağırlıklı rastgele (A-Res).
//!    Son iki seçkide gösterilenler cezalandırılır, böylece her "Karıştır" farklı bir seçki getirir.

use std::collections::{HashMap, HashSet};

use serde::Deserialize;
use serde_json::{Value, json};

use crate::anilist::{AniListError, mal_id_from_link};
use crate::models::Anime;
use crate::utils::genres::genre_label;

/// AniList'in tür listesi (`genre_in` yalnızca bunları kabul eder)
const ANILIST_GENRES: [&str; 18] = [
    "Action",
    "Adventure",
    "Comedy",
    "Drama",
    "Ecchi",
    "Fantasy",
    "Horror",
    "Mahou Shoujo",
    "Mecha",
    "Music",
    "Mystery",
    "Psychological",
    "Romance",
    "Sci-Fi",
    "Slice of Life",
    "Sports",
    "Supernatural",
    "Thriller",
];
const SKIP_GENRES: [&str; 2] = ["Ecchi", "Hentai"];
const OK_FORMATS: [&str; 4] = ["TV", "TV_SHORT", "MOVIE", "ONA"];
const SERIES_FORMATS: [&str; 3] = ["TV", "TV_SHORT", "ONA"];

const FIELDS: &str =
    "id idMal title { romaji english native } synonyms format episodes seasonYear averageScore status genres isAdult siteUrl
  coverImage { extraLarge large }
  relations { edges { relationType node { id idMal type format title { romaji } } } }";

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct DTitle {
    pub romaji: Option<String>,
    pub english: Option<String>,
    pub native: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DCover {
    pub extra_large: Option<String>,
    pub large: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DRelNode {
    pub id: i64,
    pub id_mal: Option<i64>,
    #[serde(rename = "type")]
    pub kind: String,
    pub format: Option<String>,
    pub title: DTitle,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DRelEdge {
    pub relation_type: String,
    pub node: DRelNode,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct DRelations {
    pub edges: Vec<DRelEdge>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct DiscoverMedia {
    pub id: i64,
    pub id_mal: Option<i64>,
    pub title: DTitle,
    pub synonyms: Vec<String>,
    pub format: Option<String>,
    pub episodes: Option<i64>,
    pub season_year: Option<i64>,
    pub average_score: Option<i64>,
    pub status: Option<String>,
    pub genres: Vec<String>,
    pub is_adult: bool,
    pub site_url: String,
    pub cover_image: Option<DCover>,
    pub relations: Option<DRelations>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiscoveryKind {
    Seed,
    Genre,
    Sequel,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Discovery {
    pub media: DiscoverMedia,
    pub reason: String,
    pub kind: DiscoveryKind,
}

/// Karşılaştırma anahtarı: küçük harf, yalnızca harf ve rakam ("N.H.K ni Youkoso!" = "NHK ni Youkoso")
pub fn norm_title(s: &str) -> String {
    crate::utils::text::fold(s).chars().filter(|c| c.is_alphanumeric()).collect()
}

fn title_keys(m: &DiscoverMedia) -> Vec<String> {
    let mut v: Vec<&str> =
        [m.title.romaji.as_deref(), m.title.english.as_deref(), m.title.native.as_deref()].into_iter().flatten().collect();
    v.extend(m.synonyms.iter().map(String::as_str));
    v.into_iter().map(norm_title).filter(|k| !k.is_empty()).collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Seed {
    pub mal_id: i64,
    pub name: String,
    pub weight: f64,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TasteProfile {
    /// Türkçe etiket → ağırlık (0–1)
    pub genre_weights: HashMap<String, f64>,
    /// AniList tür adı ve ağırlığı, büyükten küçüğe
    pub anilist_genres: Vec<(String, f64)>,
    pub seeds: Vec<Seed>,
    pub catalog_mal: HashSet<i64>,
    pub catalog_names: HashSet<String>,
    /// Eklenen ya da "ilgilenmiyorum" denen AniList kimlikleri
    pub excluded_ids: HashSet<i64>,
    pub watched_mal: HashSet<i64>,
}

fn labels_of(genre: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for g in genre.split(',').map(str::trim).filter(|g| !g.is_empty()) {
        let l = genre_label(g).to_string();
        if !out.contains(&l) {
            out.push(l);
        }
    }
    out
}

pub fn build_taste_profile(catalog: &[Anime], excluded: impl IntoIterator<Item = i64>) -> TasteProfile {
    let mut p = TasteProfile { excluded_ids: excluded.into_iter().collect(), ..Default::default() };
    let mut rated: Vec<(&Anime, f64)> = Vec::new();
    for a in catalog {
        let mal = mal_id_from_link(&a.mal_anime_link);
        if let Some(m) = mal {
            p.catalog_mal.insert(m);
        }
        p.catalog_names.insert(norm_title(&a.name));
        let score = if a.score.is_finite() { a.score } else { 0.0 };
        let watched = a.watch_status > 0 || score > 0.0;
        if a.in_my_list
            && watched
            && let Some(m) = mal
        {
            p.watched_mal.insert(m);
        }
        if a.in_my_list && score > 0.0 {
            rated.push((a, score));
        }
    }
    let mean = if rated.is_empty() { 70.0 } else { rated.iter().map(|(_, s)| s).sum::<f64>() / rated.len() as f64 };
    let mut raw: HashMap<String, f64> = HashMap::new();
    for (a, score) in &rated {
        // Ortalamanın üstü türü güçlendirir, altı zayıflatır; +1 hiç puanı olmayan türlerden ayırır
        let w = (score - mean) / 10.0 + 1.0;
        for l in labels_of(&a.genre) {
            *raw.entry(l).or_default() += w;
        }
    }
    let max = raw.values().copied().fold(1.0_f64, f64::max);
    p.genre_weights = raw.into_iter().filter(|(_, w)| *w > 0.0).map(|(g, w)| (g, w / max)).collect();
    let mut ag: Vec<(String, f64)> = ANILIST_GENRES
        .iter()
        .filter(|g| !SKIP_GENRES.contains(g))
        .map(|g| (g.to_string(), p.genre_weights.get(genre_label(g)).copied().unwrap_or(0.0)))
        .filter(|(_, w)| *w > 0.0)
        .collect();
    ag.sort_by(|a, b| b.1.total_cmp(&a.1));
    p.anilist_genres = ag;
    // Tohumlar: ortalamanın üstünde puanlananlar, puan arttıkça seçilme şansı artar
    p.seeds = rated
        .iter()
        .filter(|(_, s)| *s >= mean)
        .filter_map(|(a, s)| {
            mal_id_from_link(&a.mal_anime_link).map(|mal_id| Seed {
                mal_id,
                name: a.name.clone(),
                weight: (s - mean + 5.0).max(1.0).powi(2),
            })
        })
        .collect();
    p
}

/// Ağırlıklı, yerine koymadan rastgele örnek (Efraimidis–Spirakis)
pub fn weighted_sample<T: Clone>(rng: &mut fastrand::Rng, items: &[T], weight: impl Fn(&T) -> f64, k: usize) -> Vec<T> {
    let mut keyed: Vec<(f64, &T)> = items.iter().map(|it| (rng.f64().powf(1.0 / weight(it).max(1e-6)), it)).collect();
    keyed.sort_by(|a, b| b.0.total_cmp(&a.0));
    keyed.into_iter().take(k).map(|(_, it)| it.clone()).collect()
}

/// Tek GraphQL isteğinin değişkenleri ve parçaları
#[derive(Debug, Clone, PartialEq)]
pub struct DiscoverQuery {
    pub text: String,
    pub vars: Value,
    pub seeds: Vec<Seed>,
}

pub fn build_query(rng: &mut fastrand::Rng, profile: &TasteProfile) -> DiscoverQuery {
    let seeds = weighted_sample(rng, &profile.seeds, |s| s.weight, 4);
    let pool: Vec<(String, f64)> = profile.anilist_genres.iter().take(8).cloned().collect();
    let genres = if pool.is_empty() { Vec::new() } else { weighted_sample(rng, &pool, |g| g.1 * g.1, pool.len().min(2)) };
    let mut page = || 1 + rng.u32(0..4);

    let mut parts = Vec::new();
    let mut defs = Vec::new();
    let mut vars = serde_json::Map::new();
    for (i, s) in seeds.iter().enumerate() {
        defs.push(format!("$m{i}: Int"));
        vars.insert(format!("m{i}"), json!(s.mal_id));
        parts.push(format!(
            "s{i}: Media(idMal: $m{i}, type: ANIME) {{ recommendations(sort: RATING_DESC, perPage: 15) {{ nodes {{ rating mediaRecommendation {{ {FIELDS} }} }} }} }}"
        ));
    }
    for (i, (g, _)) in genres.iter().enumerate() {
        defs.push(format!("$g{i}: [String]"));
        defs.push(format!("$p{i}: Int"));
        vars.insert(format!("g{i}"), json!([g]));
        vars.insert(format!("p{i}"), json!(page()));
        parts.push(format!(
            "g{i}: Page(page: $p{i}, perPage: 25) {{ media(type: ANIME, genre_in: $g{i}, sort: [SCORE_DESC], averageScore_greater: 72, isAdult: false) {{ {FIELDS} }} }}"
        ));
    }
    if genres.len() == 2 {
        defs.push("$gb: [String]".into());
        defs.push("$pb: Int".into());
        vars.insert("gb".into(), json!(genres.iter().map(|g| g.0.clone()).collect::<Vec<_>>()));
        vars.insert("pb".into(), json!(page()));
        parts.push(format!(
            "gb: Page(page: $pb, perPage: 25) {{ media(type: ANIME, genre_in: $gb, sort: [POPULARITY_DESC], averageScore_greater: 70, isAdult: false) {{ {FIELDS} }} }}"
        ));
    }
    if parts.is_empty() {
        // Hiç puan yoksa: genel olarak en beğenilenlerden rastgele bir sayfa
        defs.push("$p: Int".into());
        vars.insert("p".into(), json!(page()));
        parts.push(format!(
            "top: Page(page: $p, perPage: 40) {{ media(type: ANIME, sort: [SCORE_DESC], isAdult: false, format_in: [TV, MOVIE, ONA]) {{ {FIELDS} }} }}"
        ));
    }
    DiscoverQuery { text: format!("query ({}) {{ {} }}", defs.join(", "), parts.join("\n")), vars: Value::Object(vars), seeds }
}

struct Candidate {
    media: DiscoverMedia,
    seed_votes: f64,
    seed_names: Vec<String>,
}

fn is_special(m: &DiscoverMedia) -> bool {
    let text = format!("{} {}", m.title.romaji.as_deref().unwrap_or(""), m.title.english.as_deref().unwrap_or("")).to_lowercase();
    let words: Vec<&str> = text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).collect();
    let has = |w: &str| words.contains(&w);
    has("special")
        || has("specials")
        || has("recap")
        || has("recaps")
        || words.windows(2).any(|p| p == ["picture", "drama"] || p == ["mini", "anime"])
}

/// AniList yanıtını puanlar ve `count` tanesini ağırlıklı rastgele seçer
pub fn pick(
    rng: &mut fastrand::Rng,
    profile: &TasteProfile,
    q: &DiscoverQuery,
    data: &Value,
    count: usize,
    recently_shown: &HashSet<i64>,
) -> Vec<Discovery> {
    let mut order: Vec<i64> = Vec::new();
    let mut candidates: HashMap<i64, Candidate> = HashMap::new();
    let mut add = |m: DiscoverMedia, seed: Option<(&str, f64)>| {
        let id = m.id;
        let c = candidates.entry(id).or_insert_with(|| {
            order.push(id);
            Candidate { media: m, seed_votes: 0.0, seed_names: Vec::new() }
        });
        if let Some((name, rating)) = seed {
            // AniList öneri oyu çok değişken; log ile yumuşatılır
            c.seed_votes += (rating.max(1.0) + 1.0).log10();
            if !c.seed_names.iter().any(|n| n == name) {
                c.seed_names.push(name.to_string());
            }
        }
    };
    for (i, s) in q.seeds.iter().enumerate() {
        let nodes = data.get(format!("s{i}")).and_then(|v| v.pointer("/recommendations/nodes")).and_then(Value::as_array);
        for n in nodes.into_iter().flatten() {
            let Some(m) = n.get("mediaRecommendation").filter(|v| !v.is_null()) else { continue };
            let Ok(m) = serde_json::from_value::<DiscoverMedia>(m.clone()) else { continue };
            let rating = n.get("rating").and_then(Value::as_f64).unwrap_or(0.0);
            add(m, Some((&s.name, rating)));
        }
    }
    if let Some(obj) = data.as_object() {
        let mut keys: Vec<&String> = obj.keys().filter(|k| k.starts_with('g') || *k == "top").collect();
        keys.sort();
        for k in keys {
            for m in obj[k].get("media").and_then(Value::as_array).into_iter().flatten() {
                if let Ok(m) = serde_json::from_value::<DiscoverMedia>(m.clone()) {
                    add(m, None);
                }
            }
        }
    }

    let mut scored: Vec<(Discovery, f64)> = Vec::new();
    for id in order {
        let c = &candidates[&id];
        let m = &c.media;
        if m.is_adult || !OK_FORMATS.contains(&m.format.as_deref().unwrap_or("")) || m.status.as_deref() == Some("NOT_YET_RELEASED") {
            continue;
        }
        // ONA olarak işaretlenmiş özel bölüm/özet derlemeleri de elenir
        if is_special(m) {
            continue;
        }
        // Arşivde olanlar önerilmez
        if m.id_mal.is_some_and(|mal| profile.catalog_mal.contains(&mal))
            || profile.excluded_ids.contains(&m.id)
            || title_keys(m).iter().any(|k| profile.catalog_names.contains(k))
        {
            continue;
        }
        // Devam sezonu: önceki sezonu izlediyse "devamı" olarak önerilir, izlemediyse elenir
        let edges = m.relations.as_ref().map(|r| r.edges.as_slice()).unwrap_or_default();
        let prequels: Vec<&DRelEdge> = edges
            .iter()
            .filter(|e| {
                e.relation_type == "PREQUEL" && e.node.kind == "ANIME" && SERIES_FORMATS.contains(&e.node.format.as_deref().unwrap_or(""))
            })
            .collect();
        let mut sequel_of: Option<String> = None;
        if !prequels.is_empty() {
            let Some(w) = prequels.iter().find(|e| e.node.id_mal.is_some_and(|mal| profile.watched_mal.contains(&mal))) else { continue };
            sequel_of = Some(w.node.title.romaji.clone().unwrap_or_else(|| "önceki sezon".into()));
        }

        let labels = labels_of(&m.genres.join(","));
        let mut liked: Vec<(String, f64)> =
            labels.iter().map(|l| (l.clone(), profile.genre_weights.get(l).copied().unwrap_or(0.0))).collect();
        liked.sort_by(|a, b| b.1.total_cmp(&a.1));
        let affinity = liked.iter().map(|x| x.1).sum::<f64>() / (labels.len().max(1) as f64).sqrt();
        let quality = m.average_score.unwrap_or(60) as f64 / 100.0;
        let mut w = 0.45 * affinity + 0.35 * c.seed_votes.min(3.0) + 0.4 * quality + if sequel_of.is_some() { 0.5 } else { 0.0 };
        if recently_shown.contains(&m.id) {
            w *= 0.15;
        }
        let top: Vec<String> = liked.iter().filter(|x| x.1 > 0.0).take(2).map(|x| x.0.clone()).collect();
        let reason = if let Some(s) = &sequel_of {
            format!("İzlediğin {s} serisinin devamı")
        } else if !c.seed_names.is_empty() {
            format!("{} sevdiğin için", c.seed_names.iter().take(2).cloned().collect::<Vec<_>>().join(" ve "))
        } else if !top.is_empty() {
            format!("{} sevdiğin için", top.join(", "))
        } else {
            "Yüksek puanlı".to_string()
        };
        let kind = if sequel_of.is_some() {
            DiscoveryKind::Sequel
        } else if !c.seed_names.is_empty() {
            DiscoveryKind::Seed
        } else {
            DiscoveryKind::Genre
        };
        scored.push((Discovery { media: m.clone(), reason, kind }, w.max(0.01)));
    }
    // Ağırlıklı rastgele seçim: güçlü adaylar daha olası ama her seferinde farklı karışım
    weighted_sample(rng, &scored, |s| s.1.powi(3), count).into_iter().map(|s| s.0).collect()
}

/// AniList'e tek istek. Bir tohumun MAL kimliği AniList'te yoksa yanıt 404 olur ama diğer takma
/// adların verisi yine gelir; bu yüzden durum koduna değil `data` alanına bakılır. 429'da bir kez
/// `Retry-After` kadar beklenip yeniden denenir (web ile aynı).
async fn query_partial(q: &DiscoverQuery) -> Result<Value, AniListError> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .user_agent(concat!("Kiroku-Desktop/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|e| AniListError::Network(e.to_string()))?;
    for attempt in 0..2 {
        let res = client
            .post(crate::anilist::endpoint())
            .header("Accept", "application/json")
            .json(&json!({ "query": q.text, "variables": q.vars }))
            .send()
            .await
            .map_err(|e| AniListError::Network(e.to_string()))?;
        if res.status().as_u16() == 429 {
            let retry: u64 = res.headers().get("Retry-After").and_then(|v| v.to_str().ok()).and_then(|v| v.parse().ok()).unwrap_or(15);
            if attempt == 0 {
                crate::utils::time::sleep_ms(retry.min(60) * 1000).await;
                continue;
            }
            return Err(AniListError::RateLimited(retry));
        }
        let body: Value = res.json().await.map_err(|e| AniListError::Decode(e.to_string()))?;
        return match body.get("data") {
            Some(d) if d.is_object() => Ok(d.clone()),
            _ => Err(AniListError::Decode("data alanı yok".into())),
        };
    }
    Err(AniListError::RateLimited(15))
}

/// Bir seçki: sorgu kurulur, AniList'e gidilir, sonuç puanlanıp seçilir
pub async fn discover(profile: &TasteProfile, count: usize, recently_shown: &HashSet<i64>) -> Result<Vec<Discovery>, String> {
    let mut rng = fastrand::Rng::new();
    let q = build_query(&mut rng, profile);
    let data = query_partial(&q).await.map_err(|e| match e {
        AniListError::RateLimited(_) => "AniList'e ulaşılamadı (istek sınırı, biraz sonra tekrar dene)".to_string(),
        _ => "AniList'e ulaşılamadı".to_string(),
    })?;
    Ok(pick(&mut rng, profile, &q, &data, count, recently_shown))
}

impl DiscoverMedia {
    pub fn display_title(&self) -> String {
        self.title
            .romaji
            .clone()
            .or_else(|| self.title.english.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| format!("#{}", self.id))
    }

    pub fn cover(&self) -> String {
        self.cover_image.as_ref().and_then(|c| c.large.clone().or(c.extra_large.clone())).unwrap_or_default()
    }

    /// "TV · 2023 · 12 bölüm"
    pub fn meta(&self) -> String {
        let format = match self.format.as_deref() {
            Some("TV") => Some("TV".to_string()),
            Some("TV_SHORT") => Some("TV kısa".to_string()),
            Some("MOVIE") => Some("Film".to_string()),
            Some("ONA") => Some("ONA".to_string()),
            Some(other) => Some(other.to_string()),
            None => None,
        };
        [format, self.season_year.map(|y| y.to_string()), self.episodes.filter(|e| *e > 0).map(|e| format!("{e} bölüm"))]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ")
    }

    pub fn site(&self) -> String {
        if self.site_url.is_empty() { format!("https://anilist.co/anime/{}", self.id) } else { self.site_url.clone() }
    }

    /// "İzleneceklere ekle": kataloğa Plan to Watch olarak eklenecek kayıt (web `discoveryToAnime`)
    pub fn to_anime(&self) -> Anime {
        let status = match self.status.as_deref() {
            Some("FINISHED") => "Finished",
            Some("RELEASING") => "Currently Airing",
            Some("NOT_YET_RELEASED") => "Not yet aired",
            _ => "Unknown",
        };
        Anime {
            name: self.display_title(),
            english_name: self.title.english.clone().unwrap_or_default(),
            anime_status: status.into(),
            watch_status: 0,
            total_episodes: self.episodes.unwrap_or(0),
            is_movie: self.format.as_deref() == Some("MOVIE"),
            score: 0.0,
            mal_score: self.average_score.map(|s| s as f64 / 10.0).unwrap_or(0.0),
            genre: self.genres.join(", "),
            plan_to_watch: true,
            mal_anime_link: self.id_mal.map(|id| format!("https://myanimelist.net/anime/{id}")).unwrap_or_default(),
            cover: self.cover_image.as_ref().and_then(|c| c.extra_large.clone().or(c.large.clone())).unwrap_or_default(),
            ..Default::default()
        }
    }

    /// "İzledim": bitirdiklerine eklenir, Plan to Watch kapalı, tüm bölümler izlendi
    pub fn to_watched_anime(&self) -> Anime {
        Anime { plan_to_watch: false, watch_status: self.episodes.unwrap_or(0), ..self.to_anime() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn anime(name: &str, mal: i64, score: f64, genre: &str) -> Anime {
        Anime {
            name: name.into(),
            mal_anime_link: format!("https://myanimelist.net/anime/{mal}"),
            score,
            genre: genre.into(),
            in_my_list: true,
            watch_status: if score > 0.0 { 12 } else { 0 },
            total_episodes: 12,
            ..Default::default()
        }
    }

    fn media(id: i64, mal: i64, title: &str, genres: &[&str]) -> Value {
        json!({ "id": id, "idMal": mal, "title": { "romaji": title }, "format": "TV", "status": "FINISHED", "averageScore": 80,
                "genres": genres, "isAdult": false, "siteUrl": format!("https://anilist.co/anime/{id}"), "relations": { "edges": [] } })
    }

    #[test]
    fn taste_profile_weights_above_mean_genres() {
        let cat = vec![anime("A", 1, 90.0, "Action, Drama"), anime("B", 2, 50.0, "Comedy"), anime("C", 3, 0.0, "Horror")];
        let p = build_taste_profile(&cat, [7]);
        // ortalama 70: Action/Drama 3, Comedy -1 (elenir)
        assert_eq!(p.genre_weights.get(genre_label("Action")), Some(&1.0));
        assert!(!p.genre_weights.contains_key(genre_label("Comedy")));
        assert_eq!(p.seeds.len(), 1);
        assert_eq!(p.seeds[0].mal_id, 1);
        assert_eq!(p.seeds[0].weight, 625.0);
        assert!(p.catalog_mal.contains(&3) && p.excluded_ids.contains(&7));
        assert_eq!(p.anilist_genres.iter().map(|g| g.0.as_str()).collect::<Vec<_>>(), vec!["Action", "Drama"]);
    }

    #[test]
    fn query_without_ratings_falls_back_to_top_page() {
        let p = build_taste_profile(&[], []);
        let q = build_query(&mut fastrand::Rng::with_seed(1), &p);
        assert!(q.text.contains("top: Page"));
        assert!(q.seeds.is_empty());
    }

    #[test]
    fn query_has_seeds_genres_and_intersection() {
        let cat = vec![anime("A", 1, 95.0, "Action, Drama"), anime("B", 2, 85.0, "Action"), anime("C", 3, 60.0, "Romance")];
        let p = build_taste_profile(&cat, []);
        let q = build_query(&mut fastrand::Rng::with_seed(3), &p);
        assert!(q.text.contains("s0: Media(idMal: $m0"));
        assert!(q.text.contains("g0: Page"));
        assert!(q.text.contains("gb: Page"));
        assert_eq!(q.vars["gb"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn pick_filters_archive_sequels_specials_and_explains() {
        let cat = vec![anime("Seed Show", 1, 95.0, "Action"), anime("Other", 2, 60.0, "Drama")];
        let p = build_taste_profile(&cat, [500]);
        let q =
            DiscoverQuery { text: String::new(), vars: json!({}), seeds: vec![Seed { mal_id: 1, name: "Seed Show".into(), weight: 1.0 }] };
        let mut sequel_ok = media(10, 100, "Sequel Two", &["Action"]);
        sequel_ok["relations"] = json!({ "edges": [{ "relationType": "PREQUEL", "node": { "id": 9, "idMal": 1, "type": "ANIME", "format": "TV", "title": { "romaji": "Seed Show" } } }] });
        let mut sequel_bad = media(11, 101, "Sequel Unwatched", &["Action"]);
        sequel_bad["relations"] = json!({ "edges": [{ "relationType": "PREQUEL", "node": { "id": 8, "idMal": 999, "type": "ANIME", "format": "TV", "title": { "romaji": "X" } } }] });
        let data = json!({
            "s0": { "recommendations": { "nodes": [
                { "rating": 50, "mediaRecommendation": media(20, 200, "Recommended", &["Action"]) },
                { "rating": 5, "mediaRecommendation": media(21, 2, "Already In Archive", &["Action"]) },
                { "rating": 5, "mediaRecommendation": null },
            ] } },
            "g0": { "media": [
                media(30, 300, "Genre Pick", &["Action", "Comedy"]),
                media(31, 301, "Show Recap", &["Action"]),
                media(500, 302, "Hidden One", &["Action"]),
                media(32, 303, "N.H.K. Other!", &["Action"]),
                sequel_ok, sequel_bad,
            ] }
        });
        let out = pick(&mut fastrand::Rng::with_seed(5), &p, &q, &data, 12, &HashSet::new());
        let mut titles: Vec<String> = out.iter().map(|d| d.media.display_title()).collect();
        titles.sort();
        assert_eq!(titles, vec!["Genre Pick", "N.H.K. Other!", "Recommended", "Sequel Two"]);
        let by = |t: &str| out.iter().find(|d| d.media.display_title() == t).unwrap();
        assert_eq!(by("Recommended").reason, "Seed Show sevdiğin için");
        assert_eq!(by("Recommended").kind, DiscoveryKind::Seed);
        assert_eq!(by("Sequel Two").reason, "İzlediğin Seed Show serisinin devamı");
        assert_eq!(by("Sequel Two").kind, DiscoveryKind::Sequel);
        assert_eq!(by("Genre Pick").reason, format!("{} sevdiğin için", genre_label("Action")));
    }

    #[test]
    fn name_match_excludes_archive_titles() {
        let mut a = anime("NHK ni Youkoso", 0, 0.0, "");
        a.mal_anime_link.clear();
        let p = build_taste_profile(&[a], []);
        let q = DiscoverQuery { text: String::new(), vars: json!({}), seeds: vec![] };
        let data = json!({ "top": { "media": [media(1, 9, "N.H.K ni Youkoso!", &["Drama"])] } });
        assert!(pick(&mut fastrand::Rng::with_seed(1), &p, &q, &data, 12, &HashSet::new()).is_empty());
    }

    #[test]
    fn discovery_to_anime_matches_web() {
        let m: DiscoverMedia =
            serde_json::from_value(json!({ "id": 5, "idMal": 77, "title": { "romaji": "R", "english": "E" }, "format": "MOVIE",
            "episodes": 1, "status": "RELEASING", "averageScore": 83, "genres": ["Action", "Drama"],
            "coverImage": { "extraLarge": "xl", "large": "l" } }))
            .unwrap();
        let a = m.to_anime();
        assert_eq!(a.name, "R");
        assert_eq!(a.anime_status, "Currently Airing");
        assert!(a.is_movie && a.plan_to_watch);
        assert_eq!(a.mal_score, 8.3);
        assert_eq!(a.genre, "Action, Drama");
        assert_eq!(a.mal_anime_link, "https://myanimelist.net/anime/77");
        assert_eq!(a.cover, "xl");
        let w = m.to_watched_anime();
        assert!(!w.plan_to_watch);
        assert_eq!(w.watch_status, 1);
        assert_eq!(m.meta(), "Film · 1 bölüm");
        assert_eq!(m.cover(), "l");
    }

    #[test]
    fn weighted_sample_is_without_replacement() {
        let items: Vec<i32> = (0..10).collect();
        let mut out = weighted_sample(&mut fastrand::Rng::with_seed(9), &items, |_| 1.0, 10);
        out.sort();
        assert_eq!(out, items);
    }
}
