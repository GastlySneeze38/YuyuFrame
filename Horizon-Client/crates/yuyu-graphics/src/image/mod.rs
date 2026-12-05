//! Les images : bitmaps (PNG, JPEG, WebP, ou pixels faits par le client), icônes SVG, et images
//! distantes chargées en arrière-plan.
//!
//! Une [`Image`] est un objet léger à copier (un `Arc`), identifié par un numéro unique : le moteur
//! GPU la range dans son atlas sous ce numéro (et, pour un SVG, sous la taille en pixels où il l'a
//! rendue), le moteur de repli la remplace par sa couleur moyenne.
//!
//! - `decode.rs` : les fichiers, par les décodeurs du jeu sur PC (`game-crates` : `png`,
//!   `zune-jpeg`, `image-webp`), ceux de la fonctionnalité `own-io` ailleurs ;
//! - `svg.rs` : les icônes SVG (resvg, compilé avec le mod) ;
//! - `remote.rs` : les images distantes ([`RemoteImages`], HTTPS par l'`ureq` du jeu).

mod decode;
mod remote;
mod svg;

pub use remote::{Fetch, Remote, RemoteImages};

use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use resvg::usvg;

use crate::paint::Color;
use decode::MAX_DECODED_SIDE;

/// Côté maximal d'une image gardée : une plus grande est réduite au chargement (l'interface ne
/// montre jamais une image plus grande, et l'atlas des images fait 2048 texels de côté au plus).
pub const MAX_SIDE: u32 = 1024;

/// Pourquoi une image n'a pas pu être faite.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImageError {
    /// Ni PNG, ni JPEG, ni WebP, ni SVG.
    UnknownFormat,
    /// Un format que ce build ne sait pas lire (décodeur absent du jeu).
    Unsupported(&'static str),
    Decode(String),
    /// Dimensions nulles ou démesurées, ou pixels en nombre faux.
    BadSize,
}

impl fmt::Display for ImageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ImageError::UnknownFormat => write!(f, "format d'image inconnu"),
            ImageError::Unsupported(format) => write!(f, "{format} illisible dans ce build"),
            ImageError::Decode(error) => write!(f, "image illisible : {error}"),
            ImageError::BadSize => write!(f, "taille d'image refusée"),
        }
    }
}

impl std::error::Error for ImageError {}

/// Une image, prête à dessiner.
#[derive(Clone)]
pub struct Image(Arc<Inner>);

struct Inner {
    id: u64,
    /// Taille naturelle (en pixels) : celle des pixels gardés, ou celle déclarée par le SVG.
    size: [u32; 2],
    average: Color,
    source: Source,
}

enum Source {
    /// RGBA 8 bits, sRGB, **alpha prémultiplié**, `size[0] × size[1]`.
    Pixels(Vec<u8>),
    Svg(Box<usvg::Tree>),
}

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

impl fmt::Debug for Image {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let kind = if self.is_vector() { "SVG" } else { "bitmap" };
        write!(f, "Image#{} ({kind} {}×{})", self.0.id, self.0.size[0], self.0.size[1])
    }
}

impl PartialEq for Image {
    fn eq(&self, other: &Self) -> bool {
        self.0.id == other.0.id
    }
}

impl Image {
    /// Des pixels RGBA 8 bits sRGB, alpha **non** prémultiplié (la forme des fichiers), ligne par
    /// ligne. Réduits à [`MAX_SIDE`] au besoin.
    pub fn from_rgba(width: u32, height: u32, mut rgba: Vec<u8>) -> Result<Image, ImageError> {
        if width == 0 || height == 0 || width > MAX_DECODED_SIDE || height > MAX_DECODED_SIDE || rgba.len() != (width * height * 4) as usize {
            return Err(ImageError::BadSize);
        }
        for px in rgba.as_chunks_mut::<4>().0 {
            let a = u32::from(px[3]);
            for c in &mut px[..3] {
                *c = ((u32::from(*c) * a + 127) / 255) as u8;
            }
        }
        let (size, pixels) = fit(width, height, rgba);
        let average = average(&pixels);
        Ok(Image::make(size, average, Source::Pixels(pixels)))
    }

    /// Des pixels RGBA déjà prémultipliés (ce que rend `swash` pour une lettre en couleur).
    #[cfg_attr(not(any(feature = "own-wgpu", game_crate = "wgpu")), allow(dead_code))]
    pub(crate) fn from_premultiplied_rgba(width: u32, height: u32, rgba: Vec<u8>) -> Result<Image, ImageError> {
        if width == 0 || height == 0 || width > MAX_DECODED_SIDE || height > MAX_DECODED_SIDE || rgba.len() != (width * height * 4) as usize {
            return Err(ImageError::BadSize);
        }
        let (size, pixels) = fit(width, height, rgba);
        let average = average(&pixels);
        Ok(Image::make(size, average, Source::Pixels(pixels)))
    }

    /// Un fichier d'image : PNG, JPEG, WebP ou SVG, reconnu à son contenu.
    pub fn decode(bytes: &[u8]) -> Result<Image, ImageError> {
        decode::decode(bytes)
    }

    fn make(size: [u32; 2], average: Color, source: Source) -> Image {
        Image(Arc::new(Inner { id: NEXT_ID.fetch_add(1, Ordering::Relaxed), size, average, source }))
    }

    /// Le numéro de l'image : deux images faites séparément n'ont jamais le même.
    pub fn id(&self) -> u64 {
        self.0.id
    }

    /// Taille naturelle, en pixels.
    pub fn size(&self) -> [u32; 2] {
        self.0.size
    }

    /// La couleur moyenne (alpha compris) : ce que le moteur de repli dessine à sa place.
    pub fn average(&self) -> Color {
        self.0.average
    }

    pub fn is_vector(&self) -> bool {
        matches!(self.0.source, Source::Svg(_))
    }

    /// La taille en pixels où ranger l'image pour la dessiner sur `px` pixels :
    ///
    /// - un SVG, à la taille du dessin ;
    /// - un bitmap dessiné à peu près à sa taille ou plus grand, à sa taille à lui (le GPU l'étire) ;
    /// - un bitmap dessiné nettement plus petit, **réduit d'avance** par moyenne des pixels couverts
    ///   (`UiIcon.crisp` du client Java : le filtrage du GPU ne réduit proprement qu'à moitié, une
    ///   icône de 100 px dessinée à 16 sort pixelisée). Les tailles réduites suivent une échelle de
    ///   √2 en √2 à partir de la taille naturelle : on prend la plus petite qui reste plus grande
    ///   que le dessin, donc le GPU ne réduit jamais de plus de √2, et un zoom animé ne fait ranger
    ///   que quelques tailles ;
    /// - un bitmap de pixel art (`pixelated`), toujours à sa taille.
    #[cfg_attr(not(any(feature = "own-wgpu", game_crate = "wgpu")), allow(dead_code))]
    pub(crate) fn raster_size(&self, px: [f32; 2], pixelated: bool) -> [u32; 2] {
        match self.0.source {
            Source::Pixels(_) => {
                let native = self.0.size;
                let ratio = (native[0] as f32 / px[0].max(1.0)).min(native[1] as f32 / px[1].max(1.0));
                if pixelated || !ratio.is_finite() || ratio < std::f32::consts::SQRT_2 {
                    return native;
                }
                // Le nombre de crans de √2 qui tiennent dans le rapport.
                let steps = (ratio.ln() / std::f32::consts::SQRT_2.ln()).floor();
                let factor = std::f32::consts::SQRT_2.powf(steps);
                native.map(|v| ((v as f32 / factor).round() as u32).max(1))
            }
            Source::Svg(_) => px.map(|v| (v.round().max(1.0) as u32).min(MAX_SIDE)),
        }
    }

    /// Les pixels (RGBA, prémultipliés) à la taille rendue par [`Image::raster_size`].
    #[cfg_attr(not(any(feature = "own-wgpu", game_crate = "wgpu")), allow(dead_code))]
    pub(crate) fn pixels(&self, size: [u32; 2]) -> Option<std::borrow::Cow<'_, [u8]>> {
        match &self.0.source {
            Source::Pixels(pixels) => {
                let native = self.0.size;
                if size == native || size[0] == 0 || size[1] == 0 || size[0] > native[0] || size[1] > native[1] {
                    Some(std::borrow::Cow::Borrowed(pixels))
                } else {
                    Some(std::borrow::Cow::Owned(resize(native[0], native[1], pixels, size[0], size[1])))
                }
            }
            Source::Svg(tree) => svg::render(tree, size).map(std::borrow::Cow::Owned),
        }
    }
}

/// Réduit des pixels prémultipliés pour tenir dans [`MAX_SIDE`] (moyenne des pixels couverts).
fn fit(width: u32, height: u32, pixels: Vec<u8>) -> ([u32; 2], Vec<u8>) {
    if width <= MAX_SIDE && height <= MAX_SIDE {
        return ([width, height], pixels);
    }
    let factor = (width.max(height) as f32 / MAX_SIDE as f32).max(1.0);
    let w = ((width as f32 / factor).round() as u32).clamp(1, MAX_SIDE);
    let h = ((height as f32 / factor).round() as u32).clamp(1, MAX_SIDE);
    ([w, h], resize(width, height, &pixels, w, h))
}

/// Des pixels prémultipliés réduits à `w × h`, chaque pixel la moyenne de ceux qu'il couvre.
fn resize(width: u32, height: u32, pixels: &[u8], w: u32, h: u32) -> Vec<u8> {
    let mut out = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        let y0 = (y * height / h) as usize;
        let y1 = (((y + 1) * height).div_ceil(h) as usize).max(y0 + 1);
        for x in 0..w {
            let x0 = (x * width / w) as usize;
            let x1 = (((x + 1) * width).div_ceil(w) as usize).max(x0 + 1);
            let mut sum = [0u32; 4];
            for sy in y0..y1.min(height as usize) {
                for sx in x0..x1.min(width as usize) {
                    let at = (sy * width as usize + sx) * 4;
                    for c in 0..4 {
                        sum[c] += u32::from(pixels[at + c]);
                    }
                }
            }
            let n = ((y1.min(height as usize) - y0) * (x1.min(width as usize) - x0)).max(1) as u32;
            let at = ((y * w + x) * 4) as usize;
            for c in 0..4 {
                out[at + c] = (sum[c] / n) as u8;
            }
        }
    }
    out
}

/// La couleur moyenne de pixels prémultipliés.
fn average(pixels: &[u8]) -> Color {
    let mut sum = [0u64; 4];
    for px in pixels.as_chunks::<4>().0 {
        for c in 0..4 {
            sum[c] += u64::from(px[c]);
        }
    }
    let n = (pixels.len() / 4).max(1) as f32;
    if sum[3] == 0 {
        return Color::TRANSPARENT;
    }
    let a = sum[3] as f32;
    Color { r: sum[0] as f32 / a, g: sum[1] as f32 / a, b: sum[2] as f32 / a, a: a / 255.0 / n }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixels_premultiplies_et_reduits() {
        let rgba = [255u8, 0, 0, 128].repeat(2048 * 4);
        let image = Image::from_rgba(2048, 4, rgba).unwrap();
        assert_eq!(image.size(), [1024, 2]);
        let px = image.pixels([0, 0]).unwrap();
        assert_eq!(&px[..4], &[128, 0, 0, 128]);
        assert!((image.average().r - 1.0).abs() < 0.01);
        assert_eq!(Image::from_rgba(2, 2, vec![0; 3]), Err(ImageError::BadSize));
    }

    #[test]
    fn une_icone_dessinee_petite_est_reduite_d_avance_par_crans() {
        let image = Image::from_rgba(100, 100, [255u8; 4].repeat(100 * 100)).unwrap();
        assert_eq!(image.raster_size([100.0, 100.0], false), [100, 100]);
        assert_eq!(image.raster_size([80.0, 80.0], false), [100, 100], "moins de √2 : le GPU s'en charge");
        // 100 → 16 : rapport 6,25, soit 5,3 crans de √2 ; 5 crans donnent 18, jamais moins que le dessin.
        assert_eq!(image.raster_size([16.0, 16.0], false), [18, 18]);
        assert_eq!(image.raster_size([16.0, 16.0], true), [100, 100], "le pixel art garde ses pixels");
        let small = image.pixels([18, 18]).unwrap();
        assert_eq!(small.len(), 18 * 18 * 4);
        assert_eq!(&small[..4], &[255; 4]);
    }

    #[test]
    fn deux_images_n_ont_jamais_le_meme_numero() {
        let a = Image::from_rgba(1, 1, vec![0; 4]).unwrap();
        let b = Image::from_rgba(1, 1, vec![0; 4]).unwrap();
        assert_ne!(a.id(), b.id());
        assert_eq!(a.clone(), a);
    }
}
