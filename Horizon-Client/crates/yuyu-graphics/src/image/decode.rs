//! Les fichiers d'images : PNG, JPEG, WebP par les décodeurs du jeu (ou de `own-io`), reconnus à
//! leur contenu. Sans décodeur, le format est refusé.

use super::{Image, ImageError};

/// Côté maximal accepté d'une image à décoder (au-delà, refusée avant de réserver la mémoire).
pub(super) const MAX_DECODED_SIDE: u32 = 8192;

/// Un fichier d'image, reconnu à son contenu.
pub(super) fn decode(bytes: &[u8]) -> Result<Image, ImageError> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        decode_png(bytes)
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        decode_jpeg(bytes)
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        decode_webp(bytes)
    } else if looks_like_svg(bytes) {
        Image::svg(bytes)
    } else {
        Err(ImageError::UnknownFormat)
    }
}

fn looks_like_svg(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(512)];
    let text = String::from_utf8_lossy(head);
    let text = text.trim_start_matches('\u{feff}').trim_start();
    text.starts_with("<svg") || (text.starts_with("<?xml") && text.contains("<svg"))
}

/// Des pixels à `channels` composantes (1 à 4, 8 bits) → RGBA.
#[cfg_attr(not(any(feature = "own-io", game_crate = "png", game_crate = "zune_jpeg", game_crate = "image_webp")), allow(dead_code))]
fn to_rgba(data: &[u8], channels: usize, width: u32, height: u32, stride: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity((width * height * 4) as usize);
    for row in data.chunks(stride.max(1)).take(height as usize) {
        for px in row.chunks_exact(channels).take(width as usize) {
            match channels {
                1 => out.extend_from_slice(&[px[0], px[0], px[0], 255]),
                2 => out.extend_from_slice(&[px[0], px[0], px[0], px[1]]),
                3 => out.extend_from_slice(&[px[0], px[1], px[2], 255]),
                _ => out.extend_from_slice(&px[..4]),
            }
        }
    }
    out
}

#[cfg(any(feature = "own-io", game_crate = "png"))]
fn decode_png(bytes: &[u8]) -> Result<Image, ImageError> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(bytes));
    decoder.set_transformations(png::Transformations::normalize_to_color8() | png::Transformations::ALPHA);
    let mut reader = decoder.read_info().map_err(|e| ImageError::Decode(e.to_string()))?;
    let (width, height) = (reader.info().width, reader.info().height);
    if width == 0 || height == 0 || width > MAX_DECODED_SIDE || height > MAX_DECODED_SIDE {
        return Err(ImageError::BadSize);
    }
    let mut buffer = vec![0; reader.output_buffer_size().ok_or(ImageError::BadSize)?];
    let info = reader.next_frame(&mut buffer).map_err(|e| ImageError::Decode(e.to_string()))?;
    let channels = info.color_type.samples();
    Image::from_rgba(info.width, info.height, to_rgba(&buffer, channels, info.width, info.height, info.line_size))
}

#[cfg(not(any(feature = "own-io", game_crate = "png")))]
fn decode_png(_: &[u8]) -> Result<Image, ImageError> {
    Err(ImageError::Unsupported("PNG"))
}

#[cfg(any(feature = "own-io", game_crate = "zune_jpeg"))]
fn decode_jpeg(bytes: &[u8]) -> Result<Image, ImageError> {
    use zune_jpeg::zune_core::colorspace::ColorSpace;
    use zune_jpeg::zune_core::options::DecoderOptions;
    let options = DecoderOptions::default()
        .jpeg_set_out_colorspace(ColorSpace::RGBA)
        .set_max_width(MAX_DECODED_SIDE as usize)
        .set_max_height(MAX_DECODED_SIDE as usize);
    let mut decoder = zune_jpeg::JpegDecoder::new_with_options(bytes, options);
    let pixels = decoder.decode().map_err(|e| ImageError::Decode(format!("{e:?}")))?;
    let info = decoder.info().ok_or(ImageError::BadSize)?;
    let (width, height) = (u32::from(info.width), u32::from(info.height));
    let channels = decoder.get_output_colorspace().map_or(4, |c| c.num_components());
    Image::from_rgba(width, height, to_rgba(&pixels, channels, width, height, width as usize * channels))
}

#[cfg(not(any(feature = "own-io", game_crate = "zune_jpeg")))]
fn decode_jpeg(_: &[u8]) -> Result<Image, ImageError> {
    Err(ImageError::Unsupported("JPEG"))
}

#[cfg(any(feature = "own-io", game_crate = "image_webp"))]
fn decode_webp(bytes: &[u8]) -> Result<Image, ImageError> {
    let mut decoder = image_webp::WebPDecoder::new(std::io::Cursor::new(bytes)).map_err(|e| ImageError::Decode(e.to_string()))?;
    let (width, height) = decoder.dimensions();
    if width == 0 || height == 0 || width > MAX_DECODED_SIDE || height > MAX_DECODED_SIDE {
        return Err(ImageError::BadSize);
    }
    let channels = if decoder.has_alpha() { 4 } else { 3 };
    let mut buffer = vec![0; decoder.output_buffer_size().ok_or(ImageError::BadSize)?];
    decoder.read_image(&mut buffer).map_err(|e| ImageError::Decode(e.to_string()))?;
    Image::from_rgba(width, height, to_rgba(&buffer, channels, width, height, width as usize * channels))
}

#[cfg(not(any(feature = "own-io", game_crate = "image_webp")))]
fn decode_webp(_: &[u8]) -> Result<Image, ImageError> {
    Err(ImageError::Unsupported("WebP"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_inconnu_refuse() {
        assert_eq!(Image::decode(b"GIF89a....").unwrap_err(), ImageError::UnknownFormat);
    }

    #[cfg(feature = "own-io")]
    #[test]
    fn un_png_se_decode() {
        // Un PNG 1×1 rouge opaque.
        let png: &[u8] = &[
            0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x02,
            0x00, 0x00, 0x00, 0x90, 0x77, 0x53, 0xDE, 0x00, 0x00, 0x00, 0x0C, 0x49, 0x44, 0x41, 0x54, 0x08, 0xD7, 0x63, 0xF8, 0xCF, 0xC0, 0x00, 0x00, 0x03, 0x01, 0x01,
            0x00, 0x18, 0xDD, 0x8D, 0xB0, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
        ];
        let image = Image::decode(png).expect("png");
        assert_eq!(image.size(), [1, 1]);
        assert_eq!(&image.pixels([0, 0]).unwrap()[..], &[255, 0, 0, 255]);
    }
}
