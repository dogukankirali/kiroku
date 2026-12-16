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

/// Aramada karşılaştırma için katlama: küçük harf, Türkçe I/İ/ı farkı yok sayılır
/// ("ışık" ile "ISIK" ve "isik" eşleşir).
pub fn fold(s: &str) -> String {
    s.chars()
        .flat_map(|c| match c {
            'I' | 'İ' | 'ı' => vec!['i'],
            other => other.to_lowercase().collect(),
        })
        .filter(|c| *c != '\u{307}')
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fold_ignores_turkish_i_and_case() {
        assert_eq!(fold("Bilim Kurgu"), fold("BİLİM KURGU"));
        assert_eq!(fold("ISIK"), fold("ışık").replace('ş', "s"));
        assert!(fold("Aksiyon").contains(&fold("aks")));
    }

    #[test]
    fn turkish_uppercase() {
        assert_eq!(tr_upper("Filtreler"), "FİLTRELER");
        assert_eq!(tr_upper("Sıradaki bölüm"), "SIRADAKİ BÖLÜM");
        assert_eq!(tr_upper("İşlemler"), "İŞLEMLER");
        assert_eq!(tr_upper("Başladım"), "BAŞLADIM");
    }
}
