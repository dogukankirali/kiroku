//! Liste işlemleri: sürükle-bırak sıralama ve sayfalama hesapları.

/// `from` konumundaki öğeyi `to` konumuna taşır (diğerleri kayar). Sınır dışı konumlar
/// listenin sonuna kırpılır; aynı konumsa hiçbir şey değişmez.
pub fn move_item<T>(items: &mut Vec<T>, from: usize, to: usize) {
    if items.is_empty() || from >= items.len() {
        return;
    }
    let to = to.min(items.len() - 1);
    if from == to {
        return;
    }
    let item = items.remove(from);
    items.insert(to, item);
}

/// Sürüklenen satırın imleç konumuna göre hedef sırası (sabit satır yüksekliği).
pub fn drop_index(pointer_y: f64, row_height: f64, len: usize) -> usize {
    if len == 0 || row_height <= 0.0 {
        return 0;
    }
    ((pointer_y / row_height).floor().max(0.0) as usize).min(len - 1)
}

/// Sayfalama düğmeleri: her zaman ilk ve son sayfa, geçerli sayfanın çevresi ve aradaki
/// boşluklar için `None` (üç nokta). Sayfalar 1'den başlar.
pub fn page_buttons(current: usize, total: usize) -> Vec<Option<usize>> {
    if total == 0 {
        return Vec::new();
    }
    let current = current.clamp(1, total);
    if total <= 7 {
        return (1..=total).map(Some).collect();
    }
    let mut out = vec![Some(1)];
    let start = current.saturating_sub(1).max(2);
    let end = (current + 1).min(total - 1);
    if start > 2 {
        out.push(None);
    }
    out.extend((start..=end).map(Some));
    if end < total - 1 {
        out.push(None);
    }
    out.push(Some(total));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn move_item_down_and_up() {
        let mut v = vec!['a', 'b', 'c', 'd'];
        move_item(&mut v, 0, 2);
        assert_eq!(v, ['b', 'c', 'a', 'd']);
        move_item(&mut v, 3, 0);
        assert_eq!(v, ['d', 'b', 'c', 'a']);
        move_item(&mut v, 1, 99);
        assert_eq!(v, ['d', 'c', 'a', 'b']);
        move_item(&mut v, 9, 0);
        assert_eq!(v, ['d', 'c', 'a', 'b']);
    }

    #[test]
    fn drop_index_clamps() {
        assert_eq!(drop_index(-5.0, 44.0, 5), 0);
        assert_eq!(drop_index(50.0, 44.0, 5), 1);
        assert_eq!(drop_index(10_000.0, 44.0, 5), 4);
        assert_eq!(drop_index(10.0, 44.0, 0), 0);
    }

    #[test]
    fn page_buttons_with_gaps() {
        assert_eq!(page_buttons(1, 5), vec![Some(1), Some(2), Some(3), Some(4), Some(5)]);
        assert_eq!(page_buttons(1, 20), vec![Some(1), Some(2), None, Some(20)]);
        assert_eq!(page_buttons(10, 20), vec![Some(1), None, Some(9), Some(10), Some(11), None, Some(20)]);
        assert_eq!(page_buttons(20, 20), vec![Some(1), None, Some(19), Some(20)]);
        assert!(page_buttons(3, 0).is_empty());
    }
}
