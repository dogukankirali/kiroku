//! Anime ayrıntı sayfası için AniList'ten ayrıntılı bilgi (web `lib/anilistDetail.ts`):
//! açıklama, stüdyo, karakterler, ilişkiler, öneriler, etiketler, sıralamalar, bağlantılar.
//! Worker AniList'e erişemediği için istemciden sorgulanır. Önce AniList kimliği, sonra MAL
//! kimliği, en son adla aranır.

use serde::Deserialize;

use crate::anilist::{AniListError, FuzzyDate, query};

const FIELDS: &str = r#"
  id idMal siteUrl
  title { romaji english native }
  description(asHtml: false)
  bannerImage
  coverImage { extraLarge large color }
  format status episodes duration source
  season seasonYear
  startDate { year month day }
  endDate { year month day }
  averageScore meanScore popularity favourites
  genres
  synonyms
  tags { name rank isMediaSpoiler }
  studios(isMain: true) { nodes { name siteUrl } }
  rankings { rank type allTime season year context }
  trailer { id site }
  nextAiringEpisode { episode airingAt }
  externalLinks { site url type }
  relations { edges { relationType node { id idMal type format status title { romaji english } coverImage { large } } } }
  characters(sort: [ROLE, RELEVANCE], perPage: 12) {
    edges { role node { id name { full } image { medium } } voiceActors(language: JAPANESE) { name { full } image { medium } } }
  }
  recommendations(sort: RATING_DESC, perPage: 10) {
    nodes { mediaRecommendation { id idMal title { romaji english } coverImage { large } averageScore format } }
  }
"#;

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Titles {
    pub romaji: Option<String>,
    pub english: Option<String>,
    pub native: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CoverImages {
    pub extra_large: Option<String>,
    pub large: Option<String>,
    pub color: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Tag {
    pub name: String,
    pub rank: i64,
    pub is_media_spoiler: bool,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Ranking {
    pub rank: i64,
    #[serde(rename = "type")]
    pub kind: String,
    pub all_time: bool,
    pub season: Option<String>,
    pub year: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Named {
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Nodes<T> {
    pub nodes: Vec<T>,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Trailer {
    pub id: String,
    pub site: String,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct NextAiring {
    pub episode: i64,
    pub airing_at: i64,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct ExternalLink {
    pub site: String,
    pub url: String,
    #[serde(rename = "type")]
    pub kind: String,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct SmallCover {
    pub large: Option<String>,
}

/// İlişkili ya da önerilen anime (web `RelatedMedia`)
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RelatedMedia {
    pub id: i64,
    pub id_mal: Option<i64>,
    #[serde(rename = "type")]
    pub kind: Option<String>,
    pub format: Option<String>,
    pub average_score: Option<i64>,
    pub title: Titles,
    pub cover_image: Option<SmallCover>,
}

impl RelatedMedia {
    pub fn display_title(&self) -> String {
        self.title.romaji.clone().or(self.title.english.clone()).unwrap_or_else(|| format!("#{}", self.id))
    }
    pub fn cover(&self) -> String {
        self.cover_image.as_ref().and_then(|c| c.large.clone()).unwrap_or_default()
    }
    /// "Film · 85%" (web MediaCard alt satırı)
    pub fn meta(&self) -> String {
        let format = self.format.as_deref().map(|f| format_tr(f).to_string());
        [format, self.average_score.filter(|s| *s > 0).map(|s| format!("{s}%"))].into_iter().flatten().collect::<Vec<_>>().join(" · ")
    }
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct RelationEdge {
    pub relation_type: String,
    pub node: RelatedMedia,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Edges<T> {
    pub edges: Vec<T>,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Image {
    pub medium: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct FullName {
    pub full: String,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct Character {
    pub id: i64,
    pub name: FullName,
    pub image: Option<Image>,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default)]
pub struct VoiceActor {
    pub name: FullName,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct CharacterEdge {
    pub role: String,
    pub node: Character,
    pub voice_actors: Vec<VoiceActor>,
}

#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Recommendation {
    pub media_recommendation: Option<RelatedMedia>,
}

/// Web `MediaDetail`
#[derive(Debug, Clone, PartialEq, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct MediaDetail {
    pub id: i64,
    pub id_mal: Option<i64>,
    pub site_url: String,
    pub title: Titles,
    pub description: Option<String>,
    pub banner_image: Option<String>,
    pub cover_image: CoverImages,
    pub format: Option<String>,
    pub status: Option<String>,
    pub episodes: Option<i64>,
    pub duration: Option<i64>,
    pub source: Option<String>,
    pub season: Option<String>,
    pub season_year: Option<i64>,
    pub start_date: Option<FuzzyDate>,
    pub end_date: Option<FuzzyDate>,
    pub average_score: Option<i64>,
    pub mean_score: Option<i64>,
    pub popularity: Option<i64>,
    pub favourites: Option<i64>,
    pub genres: Vec<String>,
    pub synonyms: Vec<String>,
    pub tags: Vec<Tag>,
    pub studios: Nodes<Named>,
    pub rankings: Vec<Ranking>,
    pub trailer: Option<Trailer>,
    pub next_airing_episode: Option<NextAiring>,
    pub external_links: Vec<ExternalLink>,
    pub relations: Edges<RelationEdge>,
    pub characters: Edges<CharacterEdge>,
    pub recommendations: Nodes<Recommendation>,
}

#[derive(Deserialize)]
struct MediaData {
    #[serde(rename = "Media")]
    media: Option<MediaDetail>,
}

/// Önce AniList kimliği, sonra MAL kimliği, en son adla arar (web `fetchMediaDetail`).
/// İlk sorgunun hatası döner (ağ yoksa "AniList'e ulaşılamıyor" gösterilir); sonrakiler
/// bulunamadı sayılır.
/// `kind`: "ANIME" ya da "MANGA" (web `fetchMediaDetail({ type })`)
pub async fn fetch_media_detail(
    anilist_id: Option<i64>,
    mal_id: Option<i64>,
    name: &str,
    kind: &str,
) -> Result<Option<MediaDetail>, AniListError> {
    let kind = if kind == "MANGA" { "MANGA" } else { "ANIME" };
    if let Some(id) = anilist_id.filter(|i| *i > 0) {
        let r: MediaData =
            query(&format!("query($id:Int){{ Media(id:$id, type:{kind}){{ {FIELDS} }} }}"), serde_json::json!({ "id": id })).await?;
        if r.media.is_some() {
            return Ok(r.media);
        }
    }
    if let Some(id) = mal_id.filter(|i| *i > 0) {
        let r: Result<MediaData, _> =
            query(&format!("query($id:Int){{ Media(idMal:$id, type:{kind}){{ {FIELDS} }} }}"), serde_json::json!({ "id": id })).await;
        if let Ok(MediaData { media: Some(m) }) = r {
            return Ok(Some(m));
        }
    }
    if !name.trim().is_empty() {
        let r: Result<MediaData, _> =
            query(&format!("query($s:String){{ Media(search:$s, type:{kind}){{ {FIELDS} }} }}"), serde_json::json!({ "s": name })).await;
        if let Ok(MediaData { media: Some(m) }) = r {
            return Ok(Some(m));
        }
    }
    Ok(None)
}

/// AniList açıklamasındaki HTML'i düz metne çevirir; satır sonları korunur (web `plainDescription`)
pub fn plain_description(html: Option<&str>) -> String {
    let Some(html) = html else { return String::new() };
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        let Some(end) = rest[start..].find('>') else {
            out.push_str(&rest[start..]);
            rest = "";
            break;
        };
        let tag = rest[start + 1..start + end].trim().to_ascii_lowercase();
        if tag.starts_with("br") {
            out.push('\n');
        }
        rest = &rest[start + end + 1..];
    }
    out.push_str(rest);
    let out = out.replace("&quot;", "\"").replace("&#039;", "'").replace("&apos;", "'").replace("&amp;", "&");
    // 3+ satır sonu → 2
    let mut collapsed = String::with_capacity(out.len());
    let mut newlines = 0;
    for c in out.chars() {
        if c == '\n' {
            newlines += 1;
            if newlines > 2 {
                continue;
            }
        } else {
            newlines = 0;
        }
        collapsed.push(c);
    }
    collapsed.trim().to_string()
}

const MONTHS: [&str; 12] = ["Oca", "Şub", "Mar", "Nis", "May", "Haz", "Tem", "Ağu", "Eyl", "Eki", "Kas", "Ara"];

/// "3 Nis 2024", "Nis 2024", "2024"; yıl yoksa `None` (web `formatFuzzy`)
pub fn format_fuzzy(d: Option<&FuzzyDate>) -> Option<String> {
    let d = d?;
    let y = d.year?;
    let mut parts = Vec::new();
    if let Some(day) = d.day.filter(|x| *x > 0) {
        parts.push(day.to_string());
    }
    if let Some(m) = d.month.filter(|m| (1..=12).contains(m)) {
        parts.push(MONTHS[m as usize - 1].to_string());
    }
    parts.push(y.to_string());
    Some(parts.join(" "))
}

pub fn format_tr(v: &str) -> &str {
    match v {
        "TV" => "TV",
        "TV_SHORT" => "TV kısa",
        "MOVIE" => "Film",
        "OVA" => "OVA",
        "ONA" => "ONA",
        "SPECIAL" => "Özel",
        "MUSIC" => "Müzik",
        other => other,
    }
}

pub fn status_tr(v: &str) -> &str {
    match v {
        "FINISHED" => "Bitti",
        "RELEASING" => "Yayında",
        "NOT_YET_RELEASED" => "Yayınlanmadı",
        "CANCELLED" => "İptal",
        "HIATUS" => "Ara verdi",
        other => other,
    }
}

pub fn season_tr(v: &str) -> &str {
    match v {
        "WINTER" => "Kış",
        "SPRING" => "İlkbahar",
        "SUMMER" => "Yaz",
        "FALL" => "Sonbahar",
        other => other,
    }
}

pub fn source_tr(v: &str) -> &str {
    match v {
        "ORIGINAL" => "Orijinal",
        "MANGA" => "Manga",
        "LIGHT_NOVEL" => "Light novel",
        "WEB_NOVEL" => "Web novel",
        "NOVEL" => "Roman",
        "VISUAL_NOVEL" => "Görsel roman",
        "VIDEO_GAME" => "Video oyunu",
        "WEB_MANGA" => "Web manga",
        "OTHER" => "Diğer",
        other => other,
    }
}

pub fn relation_tr(v: &str) -> &str {
    match v {
        "PREQUEL" => "Önceki",
        "SEQUEL" => "Devamı",
        "PARENT" => "Ana seri",
        "SIDE_STORY" => "Yan hikâye",
        "SPIN_OFF" => "Spin-off",
        "ALTERNATIVE" => "Alternatif",
        "SUMMARY" => "Özet",
        "ADAPTATION" => "Uyarlama",
        "SOURCE" => "Kaynak",
        "CHARACTER" => "Ortak karakter",
        "OTHER" => "Diğer",
        "COMPILATION" => "Derleme",
        "CONTAINS" => "İçerir",
        other => other,
    }
}

/// Karakter rolü (web: Ana karakter / Yan karakter / Figüran)
pub fn role_tr(v: &str) -> &'static str {
    match v {
        "MAIN" => "Ana karakter",
        "SUPPORTING" => "Yan karakter",
        _ => "Figüran",
    }
}

/// Sıralama satırı: ("Puan sırası", "#12 tüm zamanlar") ya da ("Popülerlik sırası", "#3 İlkbahar 2024")
pub fn ranking_row(r: &Ranking) -> (String, String) {
    let label = if r.kind == "RATED" { "Puan sırası" } else { "Popülerlik sırası" };
    let when = if r.all_time {
        "tüm zamanlar".to_string()
    } else {
        let season = r.season.as_deref().map(|s| format!("{} ", season_tr(s))).unwrap_or_default();
        format!("{season}{}", r.year.map(|y| y.to_string()).unwrap_or_default())
    };
    (label.to_string(), format!("#{} {when}", r.rank))
}

/// Türkçe sayı biçimi: 12345 → "12.345" (web `toLocaleString("tr")`)
pub fn thousands(n: i64) -> String {
    let s = n.abs().to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn description_is_plain_text_like_web() {
        let html = "A <i>quiet</i> story.<br><br><br>Second &amp; &quot;last&quot;<br/>line &#039;x&#039;";
        assert_eq!(plain_description(Some(html)), "A quiet story.\n\nSecond & \"last\"\nline 'x'");
        assert_eq!(plain_description(None), "");
    }

    #[test]
    fn dates_and_labels() {
        assert_eq!(format_fuzzy(Some(&FuzzyDate { year: Some(2024), month: Some(4), day: Some(3) })).as_deref(), Some("3 Nis 2024"));
        assert_eq!(format_fuzzy(Some(&FuzzyDate { year: Some(2024), month: None, day: None })).as_deref(), Some("2024"));
        assert_eq!(format_fuzzy(Some(&FuzzyDate::default())), None);
        assert_eq!(thousands(1234567), "1.234.567");
        assert_eq!(thousands(999), "999");
        let r = Ranking { rank: 3, kind: "POPULAR".into(), all_time: false, season: Some("SPRING".into()), year: Some(2024) };
        assert_eq!(ranking_row(&r), ("Popülerlik sırası".into(), "#3 İlkbahar 2024".into()));
        let r = Ranking { rank: 12, kind: "RATED".into(), all_time: true, ..Default::default() };
        assert_eq!(ranking_row(&r).1, "#12 tüm zamanlar");
    }

    #[test]
    fn parses_anilist_media() {
        let body = r##"{"id":1,"idMal":2,"siteUrl":"https://anilist.co/anime/1","title":{"romaji":"R","english":"E","native":"N"},
          "description":"x","bannerImage":null,"coverImage":{"extraLarge":"xl","large":"l","color":"#ff0000"},"format":"TV","status":"FINISHED",
          "episodes":12,"duration":24,"source":"MANGA","season":"FALL","seasonYear":2020,"startDate":{"year":2020,"month":10,"day":1},
          "endDate":{"year":null,"month":null,"day":null},"averageScore":81,"meanScore":82,"popularity":1000,"favourites":50,"genres":["Drama"],
          "synonyms":[],"tags":[{"name":"Iyashikei","rank":90,"isMediaSpoiler":false}],"studios":{"nodes":[{"name":"S","siteUrl":"u"}]},
          "rankings":[{"rank":1,"type":"RATED","allTime":true,"season":null,"year":null,"context":"c"}],"trailer":{"id":"abc","site":"youtube"},
          "nextAiringEpisode":null,"externalLinks":[{"site":"Netflix","url":"https://n","type":"STREAMING"}],
          "relations":{"edges":[{"relationType":"SEQUEL","node":{"id":5,"idMal":6,"type":"ANIME","format":"MOVIE","status":"FINISHED","title":{"romaji":"R2","english":null},"coverImage":{"large":"c"}}}]},
          "characters":{"edges":[{"role":"MAIN","node":{"id":9,"name":{"full":"Ginko"},"image":{"medium":"m"}},"voiceActors":[{"name":{"full":"VA"},"image":{"medium":"v"}}]}]},
          "recommendations":{"nodes":[{"mediaRecommendation":null},{"mediaRecommendation":{"id":7,"idMal":null,"title":{"romaji":"Rec","english":null},"coverImage":{"large":"r"},"averageScore":70,"format":"TV"}}]}}"##;
        let m: MediaDetail = serde_json::from_str(body).unwrap();
        assert_eq!(m.relations.edges[0].node.meta(), "Film");
        assert_eq!(m.recommendations.nodes[1].media_recommendation.as_ref().unwrap().meta(), "TV · 70%");
        assert_eq!(m.characters.edges[0].voice_actors[0].name.full, "VA");
        assert_eq!(m.trailer.unwrap().id, "abc");
    }
}
