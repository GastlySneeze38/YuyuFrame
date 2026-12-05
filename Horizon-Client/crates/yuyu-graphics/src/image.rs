//! Les images : bitmaps (PNG, JPEG, WebP, ou pixels faits par le client), icônes SVG, et images
//! distantes chargées en arrière-plan.
//!
//! Une [`Image`] est un objet léger à copier (un `Arc`), identifié par un numéro unique : le moteur
//! GPU la range dans son atlas sous ce numéro (et, pour un SVG, sous la taille en pixels où il l'a
//! rendue), le moteur de repli la remplace par sa couleur moyenne.
//!
//! **Les décodeurs et le réseau** sont ceux du jeu sur PC (`game-crates` : `png`, `zune-jpeg`,
//! `image-webp`, `ureq`, que le jeu embarque déjà), ceux de la fonctionnalité `own-io` ailleurs.
//! Sans eux, [`Image::decode`] refuse le format et les images distantes échouent : le reste marche.
//! Le SVG (resvg) est toujours là : il n'est pas dans le jeu, il est compilé avec le mod.

use std::collections::{HashMap, VecDeque};
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};

use resvg::{tiny_skia, usvg};

use crate::scene::Color;

/// Côté maximal d'une image gardée : une plus grande est réduite au chargement (l'interface ne
/// montre jamais une image plus grande, et l'atlas des images fait 2048 texels de côté au plus).
pub const MAX_SIDE: u32 = 1024;
/// Côté maximal accepté d'une image à décoder (au-delà, refusée avant de réserver la mémoire).
const MAX_DECODED_SIDE: u32 = 8192;
/// Taille maximale d'un fichier téléchargé.
const MAX_DOWNLOAD: u64 = 8 << 20;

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

    /// Un fichier d'image : PNG, JPEG, WebP ou SVG, reconnu à son contenu.
    pub fn decode(bytes: &[u8]) -> Result<Image, ImageError> {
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

    /// Une icône SVG, rendue à la taille où elle est dessinée (nette à toute échelle).
    pub fn svg(bytes: &[u8]) -> Result<Image, ImageError> {
        let tree = usvg::Tree::from_data(bytes, &usvg::Options::default()).map_err(|e| ImageError::Decode(e.to_string()))?;
        let size = tree.size();
        let natural = [size.width().ceil().max(1.0) as u32, size.height().ceil().max(1.0) as u32];
        // La couleur moyenne, pour le repli : l'icône rendue en petit.
        let average = render_svg(&tree, [16, 16]).map_or(Color::TRANSPARENT, |px| average(&px));
        Ok(Image::make(natural, average, Source::Svg(Box::new(tree))))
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

    /// La taille en pixels où ranger l'image pour la dessiner sur `px` pixels : sa taille à elle
    /// pour un bitmap (le GPU l'étire), celle du dessin pour un SVG.
    #[cfg_attr(not(any(feature = "own-wgpu", game_crate = "wgpu")), allow(dead_code))]
    pub(crate) fn raster_size(&self, px: [f32; 2]) -> [u32; 2] {
        match self.0.source {
            Source::Pixels(_) => self.0.size,
            Source::Svg(_) => px.map(|v| (v.round().max(1.0) as u32).min(MAX_SIDE)),
        }
    }

    /// Les pixels (RGBA, prémultipliés) à la taille rendue par [`Image::raster_size`].
    #[cfg_attr(not(any(feature = "own-wgpu", game_crate = "wgpu")), allow(dead_code))]
    pub(crate) fn pixels(&self, size: [u32; 2]) -> Option<std::borrow::Cow<'_, [u8]>> {
        match &self.0.source {
            Source::Pixels(pixels) => Some(std::borrow::Cow::Borrowed(pixels)),
            Source::Svg(tree) => render_svg(tree, size).map(std::borrow::Cow::Owned),
        }
    }
}

fn looks_like_svg(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(512)];
    let text = String::from_utf8_lossy(head);
    let text = text.trim_start_matches('\u{feff}').trim_start();
    text.starts_with("<svg") || (text.starts_with("<?xml") && text.contains("<svg"))
}

/// Le SVG rendu à `size` pixels, étiré pour la remplir.
fn render_svg(tree: &usvg::Tree, size: [u32; 2]) -> Option<Vec<u8>> {
    let mut pixmap = tiny_skia::Pixmap::new(size[0], size[1])?;
    let natural = tree.size();
    let transform = tiny_skia::Transform::from_scale(size[0] as f32 / natural.width(), size[1] as f32 / natural.height());
    resvg::render(tree, transform, &mut pixmap.as_mut());
    Some(pixmap.take())
}

/// Réduit des pixels prémultipliés pour tenir dans [`MAX_SIDE`] (moyenne des pixels couverts).
fn fit(width: u32, height: u32, pixels: Vec<u8>) -> ([u32; 2], Vec<u8>) {
    if width <= MAX_SIDE && height <= MAX_SIDE {
        return ([width, height], pixels);
    }
    let factor = (width.max(height) as f32 / MAX_SIDE as f32).max(1.0);
    let w = ((width as f32 / factor).round() as u32).clamp(1, MAX_SIDE);
    let h = ((height as f32 / factor).round() as u32).clamp(1, MAX_SIDE);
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
    ([w, h], out)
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

/// Où en est une image distante.
#[derive(Clone, Debug, PartialEq)]
pub enum Remote {
    Loading,
    Ready(Image),
    /// La raison, pour le journal ou l'écran.
    Failed(String),
}

/// Ce qui va chercher les octets d'une adresse (rend le fichier, ou la raison de l'échec). Par
/// défaut HTTPS ; un client peut passer par autre chose (le launcher, un cache disque).
pub type Fetch = Arc<dyn Fn(&str) -> Result<Vec<u8>, String> + Send + Sync>;

/// Téléchargements menés de front, au plus.
const WORKERS: usize = 4;
/// Images distantes gardées en mémoire, au plus : au-delà, les moins récemment demandées partent.
const KEEP: usize = 256;

/// Les images distantes : demandées par adresse à chaque image, téléchargées et décodées sur des
/// fils à part, gardées en mémoire. Un objet léger à copier ; les copies partagent tout.
#[derive(Clone)]
pub struct RemoteImages {
    shared: Arc<Shared>,
}

struct Shared {
    state: Mutex<State>,
    fetch: Fetch,
}

#[derive(Default)]
struct State {
    entries: HashMap<String, Slot>,
    queue: VecDeque<String>,
    workers: usize,
    clock: u64,
}

struct Slot {
    value: Remote,
    used: u64,
}

impl Default for RemoteImages {
    fn default() -> Self {
        Self::new()
    }
}

impl RemoteImages {
    /// Par HTTPS (le client du jeu sur PC), seulement des adresses `https://`.
    pub fn new() -> Self {
        Self::with_fetch(Arc::new(https_fetch))
    }

    pub fn with_fetch(fetch: Fetch) -> Self {
        Self { shared: Arc::new(Shared { state: Mutex::new(State::default()), fetch }) }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.shared.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// L'image à cette adresse : prête, en cours (le téléchargement part à la première demande), ou
    /// en échec (pas redemandée avant d'être sortie de la mémoire).
    pub fn get(&self, url: &str) -> Remote {
        let mut state = self.state();
        state.clock += 1;
        let clock = state.clock;
        if let Some(slot) = state.entries.get_mut(url) {
            slot.used = clock;
            return slot.value.clone();
        }
        if !url.starts_with("https://") {
            let value = Remote::Failed("adresse refusée (https seulement)".into());
            state.entries.insert(url.to_string(), Slot { value: value.clone(), used: clock });
            return value;
        }
        state.entries.insert(url.to_string(), Slot { value: Remote::Loading, used: clock });
        state.queue.push_back(url.to_string());
        if state.workers < WORKERS {
            let shared = self.shared.clone();
            let spawned = std::thread::Builder::new().name("yuyu-images".into()).spawn(move || worker(&shared));
            if spawned.is_ok() {
                state.workers += 1;
            } else if let Some(slot) = state.entries.get_mut(url) {
                slot.value = Remote::Failed("fil de téléchargement impossible".into());
                state.queue.retain(|u| u != url);
            }
        }
        if state.entries.len() > KEEP {
            let oldest = state.entries.iter().filter(|(_, s)| s.value != Remote::Loading).min_by_key(|(_, s)| s.used).map(|(u, _)| u.clone());
            if let Some(oldest) = oldest {
                state.entries.remove(&oldest);
            }
        }
        Remote::Loading
    }
}

fn worker(shared: &Shared) {
    loop {
        let url = {
            let mut state = shared.state.lock().unwrap_or_else(|p| p.into_inner());
            match state.queue.pop_front() {
                Some(url) => url,
                None => {
                    state.workers -= 1;
                    return;
                }
            }
        };
        let value = match (shared.fetch)(&url) {
            Ok(bytes) => match Image::decode(&bytes) {
                Ok(image) => Remote::Ready(image),
                Err(error) => Remote::Failed(error.to_string()),
            },
            Err(error) => Remote::Failed(error),
        };
        let mut state = shared.state.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(slot) = state.entries.get_mut(&url) {
            slot.value = value;
        }
    }
}

#[cfg(any(feature = "own-io", game_crate = "ureq"))]
fn https_fetch(url: &str) -> Result<Vec<u8>, String> {
    use std::io::Read;
    if !url.starts_with("https://") {
        return Err("adresse refusée (https seulement)".into());
    }
    let agent = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(15)).user_agent("YuyuFrame").build();
    let response = agent.get(url).call().map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    response.into_reader().take(MAX_DOWNLOAD + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_DOWNLOAD {
        return Err("fichier trop lourd".into());
    }
    Ok(bytes)
}

#[cfg(not(any(feature = "own-io", game_crate = "ureq")))]
fn https_fetch(_: &str) -> Result<Vec<u8>, String> {
    let _ = MAX_DOWNLOAD;
    Err("pas de réseau dans ce build".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    const ICON: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24"><circle cx="12" cy="12" r="10" fill="#8B5CF6"/></svg>"##;

    #[test]
    fn un_svg_se_rend_a_toute_taille() {
        let image = Image::decode(ICON.as_bytes()).expect("svg");
        assert!(image.is_vector());
        assert_eq!(image.size(), [24, 24]);
        assert_eq!(image.raster_size([48.4, 12.0]), [48, 12]);
        let px = image.pixels([48, 48]).unwrap();
        assert_eq!(px.len(), 48 * 48 * 4);
        let center = (24 * 48 + 24) * 4;
        assert_eq!(px[center + 3], 255, "plein au centre");
        assert_eq!(px[3], 0, "transparent dans le coin");
        let avg = image.average();
        assert!(avg.b > avg.g && avg.a > 0.5 && avg.a < 0.9, "{avg:?}");
    }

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
    fn deux_images_n_ont_jamais_le_meme_numero() {
        let a = Image::from_rgba(1, 1, vec![0; 4]).unwrap();
        let b = Image::from_rgba(1, 1, vec![0; 4]).unwrap();
        assert_ne!(a.id(), b.id());
        assert_eq!(a.clone(), a);
    }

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

    #[test]
    fn une_adresse_non_https_echoue_sans_reseau() {
        let calls = Arc::new(AtomicU64::new(0));
        let seen = calls.clone();
        let remote = RemoteImages::with_fetch(Arc::new(move |_| {
            seen.fetch_add(1, Ordering::Relaxed);
            Err("non".into())
        }));
        assert!(matches!(remote.get("http://exemple.invalid/a.png"), Remote::Failed(_)));
        assert_eq!(calls.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn une_image_distante_arrive() {
        let remote = RemoteImages::with_fetch(Arc::new(|_| Ok(ICON.as_bytes().to_vec())));
        assert_eq!(remote.get("https://exemple.invalid/icone.svg"), Remote::Loading);
        for _ in 0..200 {
            if let Remote::Ready(image) = remote.get("https://exemple.invalid/icone.svg") {
                assert!(image.is_vector());
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("jamais arrivée");
    }
}
