//! AniList'te manga (web `Services/anilist.ts` "Manga" bölümü, `lib/seriesTitle.ts`): "Manga ekle"
//! araması, yöneticinin katalog senkronu ve AniList ilişkilerinden seri adı.

use serde::Deserialize;

use crate::anilist::{AniListError, query};
use crate::api::manga::Manga;

const MANGA_FIELDS: &str = "id idMal title { romaji english native } chapters volumes status format averageScore genres
  coverImage { extraLarge large } siteUrl relations { edges { relationType node { type title { romaji english } } } }";

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct RelTitle {
    pub romaji: Option<String>,
    pub english: Option<String>,
    pub native: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct RelNode {
    #[serde(rename = "type")]
    pub kind: String,
    pub title: RelTitle,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Relation {
    pub relation_type: String,
    pub node: RelNode,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct RelEdges {
    pub edges: Vec<Relation>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Covers {
    pub extra_large: Option<String>,
    pub large: Option<String>,
}

/// Web `AniListManga`
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AniListManga {
    pub id: i64,
    pub id_mal: Option<i64>,
    pub title: RelTitle,
    pub chapters: Option<i64>,
    pub volumes: Option<i64>,
    pub status: Option<String>,
    pub format: Option<String>,
    pub average_score: Option<i64>,
    pub genres: Vec<String>,
    pub cover_image: Option<Covers>,
    pub site_url: String,
    pub relations: Option<RelEdges>,
}

impl AniListManga {
    pub fn display_title(&self) -> String {
        self.title.romaji.clone().or_else(|| self.title.english.clone()).unwrap_or_default()
    }

    pub fn thumb(&self) -> String {
        self.cover_image.as_ref().and_then(|c| c.large.clone()).unwrap_or_default()
    }

    /// Sonuç satırının alt metni: İngilizce ad · biçim · N bölüm · yayın durumu
    pub fn meta(&self) -> String {
        let mut parts = Vec::new();
        if let Some(e) = self.title.english.as_ref().filter(|e| !e.is_empty()) {
            parts.push(e.clone());
        }
        if let Some(f) = self.format.as_ref().filter(|f| !f.is_empty()) {
            parts.push(crate::api::manga::format_label(f));
        }
        if let Some(c) = self.chapters.filter(|c| *c > 0) {
            parts.push(format!("{c} bölüm"));
        }
        if let Some(s) = self.status.as_deref().and_then(|s| crate::api::manga::PUB_STATUSES.iter().find(|(k, _)| *k == s)) {
            parts.push(s.1.to_string());
        }
        parts.join(" · ")
    }

    /// Katalog alanlarını kayda yazar (web `fromAniList`); kullanıcı alanları korunur
    pub fn apply_to(&self, m: &mut Manga) {
        let own = self.display_title();
        m.name = own.clone();
        m.english_name = self.title.english.clone().unwrap_or_default();
        m.status = self.status.clone().unwrap_or_default();
        m.format = self.format.clone().unwrap_or_default();
        m.total_chapters = self.chapters.unwrap_or(0);
        m.total_volumes = self.volumes.unwrap_or(0);
        m.mal_score = self.average_score.map(|s| s as f64 / 10.0).unwrap_or(0.0);
        m.genres = self.genres.clone();
        m.cover = self.cover_image.as_ref().and_then(|c| c.extra_large.clone().or_else(|| c.large.clone())).unwrap_or_default();
        m.anilist_id = self.id;
        m.mal_id = self.id_mal.unwrap_or(0);
        m.mal_link = self.id_mal.map(|id| format!("https://myanimelist.net/manga/{id}")).unwrap_or_default();
        m.anilist_link = self.site_url.clone();
        m.series_name = series_name_from(&own, self.relations.as_ref().map(|r| r.edges.as_slice()).unwrap_or(&[]), "MANGA");
    }

    /// Senkron kaydı (web `syncAll`: ad hariç katalog alanları, kayıt kimliğiyle)
    pub fn sync_item(&self, id: i64) -> serde_json::Value {
        let mut m = Manga::default();
        self.apply_to(&mut m);
        let mut v = crate::api::manga::manga_body(&m, true);
        let o = v.as_object_mut().expect("nesne");
        o.retain(|k, _| {
            matches!(
                k.as_str(),
                "englishName"
                    | "status"
                    | "format"
                    | "totalChapters"
                    | "totalVolumes"
                    | "malScore"
                    | "genres"
                    | "cover"
                    | "anilistId"
                    | "malId"
                    | "malLink"
                    | "anilistLink"
                    | "seriesName"
            )
        });
        o.insert("id".into(), id.into());
        v
    }
}

#[derive(Deserialize)]
struct SearchData {
    #[serde(rename = "Page")]
    page: SearchPage,
}
#[derive(Deserialize)]
struct SearchPage {
    #[serde(default)]
    media: Vec<AniListManga>,
}

/// "Manga ekle" araması (web `searchManga`, 12 sonuç)
pub async fn search_manga(search: &str) -> Result<Vec<AniListManga>, AniListError> {
    let q = format!("query ($search: String) {{ Page(perPage: 12) {{ media(search: $search, type: MANGA) {{ {MANGA_FIELDS} }} }} }}");
    let data: SearchData = query(&q, serde_json::json!({ "search": search })).await?;
    Ok(data.page.media)
}

/// Senkron girdisi: AniList kimliği, yoksa MAL kimliği, yoksa ad
pub struct SyncEntry {
    pub anilist_id: i64,
    pub mal_id: i64,
    pub name: String,
}

/// Grup başına tek GraphQL isteği (web `mangaForSync`); bulunamayan girdi `None`
pub async fn manga_for_sync(entries: &[SyncEntry]) -> Result<Vec<Option<AniListManga>>, AniListError> {
    if entries.is_empty() {
        return Ok(Vec::new());
    }
    let mut vars = Vec::new();
    let mut values = serde_json::Map::new();
    let parts: Vec<String> = entries
        .iter()
        .enumerate()
        .map(|(i, e)| {
            let (arg, ty, val) = if e.anilist_id > 0 {
                ("id", "Int", serde_json::json!(e.anilist_id))
            } else if e.mal_id > 0 {
                ("idMal", "Int", serde_json::json!(e.mal_id))
            } else {
                ("search", "String", serde_json::json!(e.name))
            };
            vars.push(format!("$v{i}: {ty}"));
            values.insert(format!("v{i}"), val);
            format!("m{i}: Page(perPage: 1) {{ media({arg}: $v{i}, type: MANGA) {{ {MANGA_FIELDS} }} }}")
        })
        .collect();
    let q = format!("query ({}) {{ {} }}", vars.join(", "), parts.join("\n"));
    let data: serde_json::Value = query(&q, serde_json::Value::Object(values)).await?;
    Ok((0..entries.len())
        .map(|i| {
            data.get(format!("m{i}"))
                .and_then(|p| p.get("media"))
                .and_then(|m| m.as_array())
                .and_then(|a| a.first())
                .and_then(|m| serde_json::from_value(m.clone()).ok())
        })
        .collect())
}

/// Seri adının tabanı: ": " sonrası alt başlık ve sezon/cilt ekleri atılır (web `seriesBaseTitle`)
pub fn series_base_title(title: &str) -> String {
    // Yalnızca ": " (iki nokta + boşluk) ile ayrılan alt başlık atılır ("Re:Zero" bozulmaz)
    let mut t = match title.find(": ").or_else(|| title.find(":\t")) {
        Some(i) => title[..i].trim().to_string(),
        None => title.trim().to_string(),
    };
    for _ in 0..3 {
        match strip_suffix(&t) {
            Some(s) => t = s,
            None => break,
        }
    }
    t
}

/// Sondaki tek bir sezon/cilt ekini atar; ek yoksa `None`
fn strip_suffix(t: &str) -> Option<String> {
    let words: Vec<&str> = t.split_whitespace().collect();
    if words.len() < 2 {
        return None;
    }
    let lower: Vec<String> = words.iter().map(|w| w.to_lowercase()).collect();
    let n = words.len();
    let is_num = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    let is_ordinal = |s: &str| {
        let s = s.trim_start_matches('(');
        ["st", "nd", "rd", "th"].iter().any(|suf| s.strip_suffix(suf).is_some_and(is_num))
    };
    let last = lower[n - 1].as_str();
    let prev = lower[n - 2].as_str();
    // Kaç kelime atılacak
    let cut = if n >= 3 && is_ordinal(lower[n - 2].as_str()) && matches!(last.trim_end_matches(')'), "season" | "cour") {
        // "2nd Season", "(3rd Season)"
        2
    } else if (prev == "season" || prev == "part" || prev == "cour") && is_num(last) {
        // "Season 2", "Part 3"
        2
    } else if prev == "final" && last == "season" {
        if n >= 3 && lower[n - 3] == "the" { 3 } else { 2 }
    } else if let Some(rest) = last.strip_prefix("season").or_else(|| last.strip_prefix("part")).or_else(|| last.strip_prefix("cour"))
        && is_num(rest)
    {
        // "Season2"
        1
    } else if matches!(last, "2nd" | "3rd" | "ii" | "iii" | "iv" | "v" | "vi")
        || (last.ends_with("th") && is_num(&last[..last.len() - 2]))
        || (last.len() == 1 && is_num(last))
    {
        1
    } else {
        return None;
    };
    if cut >= n {
        return None;
    }
    Some(words[..n - cut].join(" "))
}

/// AniList ilişkilerinden seri adı (web `seriesNameFrom`): ebeveyn → önceki → (devamı varsa) kendi adı
pub fn series_name_from(own_title: &str, edges: &[Relation], kind: &str) -> String {
    let same: Vec<&Relation> = edges.iter().filter(|e| e.node.kind == kind).collect();
    let title = |e: &Relation| e.node.title.romaji.clone().or_else(|| e.node.title.english.clone()).unwrap_or_default().trim().to_string();
    let find = |rel: &str| same.iter().find(|e| e.relation_type == rel).copied();
    if let Some(p) = find("PARENT") {
        return series_base_title(&title(p));
    }
    if let Some(p) = find("PREQUEL") {
        return series_base_title(&title(p));
    }
    if find("SEQUEL").is_some() {
        return series_base_title(own_title);
    }
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_title_strips_subtitles_and_seasons() {
        assert_eq!(series_base_title("Re:Zero kara Hajimeru"), "Re:Zero kara Hajimeru");
        assert_eq!(series_base_title("Shingeki no Kyojin: The Final Season"), "Shingeki no Kyojin");
        assert_eq!(series_base_title("Kaguya-sama 2nd Season"), "Kaguya-sama");
        assert_eq!(series_base_title("Mob Psycho 100 III"), "Mob Psycho 100");
        assert_eq!(series_base_title("Vinland Saga Season 2"), "Vinland Saga");
        assert_eq!(series_base_title("Overlord 4"), "Overlord");
        assert_eq!(series_base_title("Monster"), "Monster");
        assert_eq!(series_base_title("Attack on Titan Final Season Part 2"), "Attack on Titan");
    }

    #[test]
    fn series_name_follows_relations() {
        let rel = |t: &str, kind: &str, name: &str| Relation {
            relation_type: t.into(),
            node: RelNode { kind: kind.into(), title: RelTitle { romaji: Some(name.into()), ..Default::default() } },
        };
        assert_eq!(series_name_from("Berserk", &[rel("SEQUEL", "MANGA", "Berserk 2")], "MANGA"), "Berserk");
        assert_eq!(series_name_from("X 2", &[rel("PREQUEL", "MANGA", "X: Başlangıç")], "MANGA"), "X");
        assert_eq!(series_name_from("X", &[rel("PREQUEL", "ANIME", "Y")], "MANGA"), "");
    }

    #[test]
    fn apply_maps_catalog_fields() {
        let m: AniListManga = serde_json::from_str(
            r#"{"id":30002,"idMal":2,"title":{"romaji":"Berserk","english":"Berserk EN"},"chapters":null,"volumes":41,
               "status":"RELEASING","format":"MANGA","averageScore":93,"genres":["Action","Drama"],
               "coverImage":{"extraLarge":"https://x/xl.jpg","large":"https://x/l.jpg"},"siteUrl":"https://anilist.co/manga/30002",
               "relations":{"edges":[]}}"#,
        )
        .unwrap();
        let mut rec = Manga { score: 9.5, notes: "not".into(), ..Manga::empty() };
        m.apply_to(&mut rec);
        assert_eq!(rec.name, "Berserk");
        assert_eq!(rec.mal_link, "https://myanimelist.net/manga/2");
        assert_eq!(rec.cover, "https://x/xl.jpg");
        assert_eq!(rec.mal_score, 9.3);
        assert_eq!((rec.score, rec.notes.as_str()), (9.5, "not"));
        let item = m.sync_item(7);
        assert_eq!(item["id"], 7);
        assert!(item.get("name").is_none() && item.get("score").is_none());
        assert_eq!(m.meta(), "Berserk EN · Manga · Devam ediyor");
    }
}
