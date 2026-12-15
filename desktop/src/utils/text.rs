//! Metin yardımcıları.

/// Türkçe büyük harf: "i" → "İ", "ı" → "I" (CSS `text-transform: uppercase` dil bilmediği için
/// "Filtreler"i "FILTRELER" yapıyor). Büyük harfle gösterilen etiketler önce bundan geçer.
pub fn tr_upper(s: &str) -> String {
    s.chars()
        .flat_map(|c| match c {
            'i' => vec!['İ'],
            'ı' => vec!['I'],
            other => other.to_uppercase().collect(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn turkish_uppercase() {
        assert_eq!(tr_upper("Filtreler"), "FİLTRELER");
        assert_eq!(tr_upper("Sıradaki bölüm"), "SIRADAKİ BÖLÜM");
        assert_eq!(tr_upper("İşlemler"), "İŞLEMLER");
        assert_eq!(tr_upper("Başladım"), "BAŞLADIM");
    }
}
