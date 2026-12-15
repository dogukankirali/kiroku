//! Avatar görseli: seçilen dosya ortadan kare kırpılıp 256 px'e küçültülür ve JPEG (%85) data URL
//! olur (web `avatarFromFile`; API sınırı ~300 KB).

use base64::Engine;
use image::ImageEncoder;

pub const AVATAR_SIZE: u32 = 256;

pub fn avatar_data_url(bytes: &[u8]) -> Result<String, String> {
    let img = image::load_from_memory(bytes).map_err(|_| "Görsel okunamadı".to_string())?;
    let side = img.width().min(img.height());
    if side == 0 {
        return Err("Görsel okunamadı".into());
    }
    let x = (img.width() - side) / 2;
    let y = (img.height() - side) / 2;
    let square = img.crop_imm(x, y, side, side).resize_exact(AVATAR_SIZE, AVATAR_SIZE, image::imageops::FilterType::Triangle).to_rgb8();
    let mut out = Vec::new();
    image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, 85)
        .write_image(square.as_raw(), AVATAR_SIZE, AVATAR_SIZE, image::ExtendedColorType::Rgb8)
        .map_err(|e| format!("Görsel hazırlanamadı: {e}"))?;
    Ok(format!("data:image/jpeg;base64,{}", base64::engine::general_purpose::STANDARD.encode(out)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crops_to_square_jpeg_under_limit() {
        let img = image::RgbImage::from_fn(900, 300, |x, _| image::Rgb([(x % 255) as u8, 80, 160]));
        let mut png = Vec::new();
        image::DynamicImage::ImageRgb8(img).write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png).unwrap();
        let url = avatar_data_url(&png).unwrap();
        assert!(url.starts_with("data:image/jpeg;base64,"));
        assert!(url.len() < 400_000);
        let raw = base64::engine::general_purpose::STANDARD.decode(&url[23..]).unwrap();
        let back = image::load_from_memory(&raw).unwrap();
        assert_eq!((back.width(), back.height()), (AVATAR_SIZE, AVATAR_SIZE));
        assert!(avatar_data_url(b"not an image").is_err());
    }
}
