//! L'aperçu hors jeu de `yuyuframe-gui` : une fenêtre qui dessine la page de démonstration avec le
//! même moteur GPU que dans le jeu, sans lancer Horizon.
//!
//! C'est une **porte** comme une autre (bibliotheque-graphique.md § Les couches) : elle remplit un
//! `GpuFrame` avec le GPU de sa fenêtre. Comme dans le jeu, la passe dessine dans une vue non sRGB
//! de l'image, par-dessus ce qui est déjà dessiné (ici un faux monde : des bandes de couleur).
//!
//! `cargo run --release --manifest-path crates/Cargo.toml -p yuyuframe-gui-preview`
//! La souris, la molette et le clavier passent à l'écran comme dans le jeu (même file d'entrées,
//! mêmes noms de touches). Touches de l'aperçu : F1 à F4 = échelle de l'interface, F5 = moteur de
//! repli (formes unies et police à taille fixe, comme sans porte), Échap = fermer (quand l'écran
//! n'en veut pas). Le presse-papiers est celui de l'aperçu, pas celui du système.

use std::sync::Arc;
use std::time::Instant;

use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::keyboard::{Key, KeyLocation, ModifiersState, NamedKey};
use winit::window::{Window, WindowId};
use yuyuframe_gui::engine::fallback::{self, Canvas};
use yuyuframe_gui::engine::gpu::{wgpu, DrawStats, GpuFrame, GpuRenderer};
use yuyuframe_gui_demo::{Demo, FrameInfo, Page};
use yuyuframe_gui::{Color, DoorCaps, Face, Fill, Layer, Quad, Rect, Scene, TextCache, TextStyle};
use yuyuframe_gui::ui::{Button, Event, Input, InputQueue};

fn main() {
    // `--png <fichier> [repli] [avance] [quads|formes|scene|texte|images|verre|echelle|composants|contenu] [souris X Y] [theme N]` :
    // une image dessinée hors écran, sans fenêtre (pour vérifier le rendu sans rien afficher) ;
    // `souris` pose le pointeur en (X, Y) pixels d'interface, pour voir un survol ; `theme` choisit
    // le thème (0 YuyuFrame, 1 neutre).
    let args: Vec<String> = std::env::args().collect();
    if let Some(at) = args.iter().position(|a| a == "--png") {
        let path = args.get(at + 1).expect("--png <fichier>");
        let use_fallback = args.iter().any(|a| a == "repli");
        let names = [
            ("formes", Page::Shapes),
            ("scene", Page::Scene),
            ("texte", Page::Text),
            ("images", Page::Images),
            ("verre", Page::Glass),
            ("echelle", Page::Scale),
            ("composants", Page::Components),
            ("contenu", Page::Content),
        ];
        let page = names.iter().find(|(name, _)| args.iter().any(|a| a == name)).map_or(Page::Quads, |(_, page)| *page);
        let advance = args.iter().any(|a| a == "avance");
        let pointer = args.iter().position(|a| a == "souris").and_then(|i| Some([args.get(i + 1)?.parse().ok()?, args.get(i + 2)?.parse().ok()?]));
        let theme = args.iter().position(|a| a == "theme").and_then(|i| args.get(i + 1)?.parse().ok()).unwrap_or(0);
        pollster::block_on(snapshot(std::path::Path::new(path), use_fallback, page, advance, pointer, theme));
        return;
    }
    let event_loop = EventLoop::new().expect("boucle d'événements");
    let mut app = App {
        gpu: None,
        started: Instant::now(),
        gui_scale: 2.0,
        fallback: false,
        frames: 0,
        last_title: Instant::now(),
        demo: {
            let mut demo = Demo::new();
            demo.set_themes(yuyu_client::theme::choices());
            demo
        },
        stats: None,
        input: InputQueue::default(),
        last_frame: Instant::now(),
        modifiers: ModifiersState::empty(),
        clipboard: String::new(),
    };
    event_loop.run_app(&mut app).expect("aperçu");
}

struct App {
    gpu: Option<Gpu>,
    started: Instant,
    gui_scale: f32,
    /// Dessiner par le moteur de repli au lieu du GPU.
    fallback: bool,
    frames: u32,
    last_title: Instant,
    demo: Demo,
    /// Ce qu'a coûté l'image précédente (par le GPU), pour le compteur.
    stats: Option<DrawStats>,
    /// Les entrées reçues depuis l'image précédente.
    input: InputQueue,
    last_frame: Instant,
    modifiers: ModifiersState,
    /// Le presse-papiers de l'aperçu (Ctrl+C, Ctrl+X, Ctrl+V entre ses champs).
    clipboard: String,
}

/// L'interface d'une image : l'écran de tests, par le GPU ou par le repli simulé. Le monde est
/// dessiné à part, avant ([`world`]) : c'est lui que le verre floute.
fn compose(demo: &mut Demo, gui: [f32; 2], gui_scale: f32, time: f32, use_fallback: bool, stats: Option<DrawStats>, input: Input) -> Scene {
    let engine = if use_fallback { "repli (F5)" } else { "GPU (F5)" };
    let info = FrameInfo { engine, door: "aperçu", stats: if use_fallback { None } else { stats }, gui_scale };
    let mut page = Scene::new(gui);
    demo.draw(&mut page, gui, time, &info, input);
    if !use_fallback {
        return page;
    }
    let mut flat = FlatCanvas { scene: Scene::new(gui), texts: TextCache::default() };
    fallback::paint(&page, &mut flat);
    flat.texts.end_frame();
    flat.scene
}

/// Le cache de pipelines de la carte (Vulkan seulement), gardé d'un lancement à l'autre dans le
/// dossier temporaire : comme le client le garde dans le dossier de l'instance.
fn pipeline_cache_path() -> std::path::PathBuf {
    std::env::temp_dir().join("yuyuframe-gui-preview.pipelines")
}

fn load_pipeline_cache() -> Option<Vec<u8>> {
    std::fs::read(pipeline_cache_path()).ok()
}

fn save_pipeline_cache(renderer: &GpuRenderer) {
    if let Some(data) = renderer.pipeline_cache_data() {
        let _ = std::fs::write(pipeline_cache_path(), data);
    }
}

/// Le device, avec l'horodatage si la carte le permet (pour le temps GPU du compteur).
async fn device(adapter: &wgpu::Adapter) -> (wgpu::Device, wgpu::Queue) {
    let wanted = wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::PIPELINE_CACHE;
    let descriptor = wgpu::DeviceDescriptor { required_features: adapter.features() & wanted, ..Default::default() };
    adapter.request_device(&descriptor).await.expect("device")
}

struct Gpu {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    /// Deux moteurs, comme dans le jeu : le monde (le jeu) puis l'interface (la porte).
    world: GpuRenderer,
    renderer: GpuRenderer,
}

impl Gpu {
    async fn new(window: Arc<Window>) -> Self {
        let instance = wgpu::Instance::default();
        let surface = instance.create_surface(window.clone()).expect("surface");
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await
            .expect("carte graphique");
        let (device, queue) = device(&adapter).await;
        let size = window.inner_size();
        let mut config = surface.get_default_config(&adapter, size.width.max(1), size.height.max(1)).expect("configuration de la surface");
        // Comme le jeu : on dessine dans une vue non sRGB de l'image, qui peut être copiée (le
        // jeu n'appelle le flou des menus que si elle le peut).
        config.view_formats = vec![config.format.remove_srgb_suffix()];
        if surface.get_capabilities(&adapter).usages.contains(wgpu::TextureUsages::COPY_SRC) {
            config.usage |= wgpu::TextureUsages::COPY_SRC;
        }
        surface.configure(&device, &config);
        // Comme une porte qui connaît le format avant d'avoir à dessiner : tout est prêt d'avance.
        let mut renderer = GpuRenderer::with_pipeline_cache(&device, load_pipeline_cache().as_deref());
        renderer.prepare(&device, config.format.remove_srgb_suffix());
        save_pipeline_cache(&renderer);
        let world = GpuRenderer::new(&device);
        Self { window, surface, device, queue, config, world, renderer }
    }

    fn resize(&mut self, size: PhysicalSize<u32>) {
        self.config.width = size.width.max(1);
        self.config.height = size.height.max(1);
        self.surface.configure(&self.device, &self.config);
    }

    #[allow(clippy::too_many_arguments)]
    fn render(&mut self, demo: &mut Demo, gui_scale: f32, time: f32, use_fallback: bool, stats: Option<DrawStats>, input: &mut InputQueue, dt: f32) -> Option<DrawStats> {
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame) | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                return stats;
            }
            _ => return stats,
        };
        let format = self.config.format.remove_srgb_suffix();
        let view = frame.texture.create_view(&wgpu::TextureViewDescriptor { format: Some(format), ..Default::default() });
        let size = [self.config.width, self.config.height];
        let gui = [size[0] as f32 / gui_scale, size[1] as f32 / gui_scale];
        let scene = compose(demo, gui, gui_scale, time, use_fallback, stats, input.frame(None, dt));
        let backdrop = self.config.usage.contains(wgpu::TextureUsages::COPY_SRC).then_some(&frame.texture);
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let drawn = paint_frame(&self.device, &self.queue, &mut encoder, &view, format, size, backdrop, &mut self.world, &mut self.renderer, &world(gui, time), &scene);
        self.queue.submit([encoder.finish()]);
        self.window.pre_present_notify();
        self.queue.present(frame);
        (!use_fallback).then_some(drawn)
    }
}

/// Une image : le fond effacé, le monde (moteur à part, comme le jeu), puis l'interface par la
/// « porte », avec le fond lisible pour le verre.
#[allow(clippy::too_many_arguments)]
fn paint_frame(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    encoder: &mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    format: wgpu::TextureFormat,
    size: [u32; 2],
    backdrop: Option<&wgpu::Texture>,
    world_renderer: &mut GpuRenderer,
    renderer: &mut GpuRenderer,
    world: &Scene,
    scene: &Scene,
) -> DrawStats {
    {
        let _clear = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Aperçu : fond"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
    }
    let caps = DoorCaps { layer: Layer::AboveAll, backdrop: false };
    world_renderer.draw(GpuFrame { device, queue, encoder, target: view, format, size, caps, backdrop: None }, world);
    let caps = DoorCaps { layer: Layer::AboveAll, backdrop: backdrop.is_some() };
    renderer.draw(GpuFrame { device, queue, encoder, target: view, format, size, caps, backdrop }, scene)
}

/// Le monde factice derrière la page : un fond et des bandes, pour voir l'ombre et la transparence.
fn world(gui: [f32; 2], time: f32) -> Scene {
    let mut world = Scene::new(gui);
    world.push(Quad::new(Rect::new(0.0, 0.0, gui[0], gui[1]), Fill::Linear {
        angle: std::f32::consts::FRAC_PI_2,
        stops: vec![(0.0, Color::argb(0xFF3B6EA8)), (1.0, Color::argb(0xFF5E8F3E))],
    }));
    for i in 0..8 {
        let x = (i as f32 * 0.13 + time * 0.02).fract() * gui[0];
        world.push(Quad::new(Rect::new(x, 0.0, 6.0, gui[1]), Fill::Solid(Color::argb(0x50FFFFFF))));
    }
    // Des taches de couleur qui bougent : ce que le verre doit flouter.
    let blobs = [0xFFF97316u32, 0xFFEC4899, 0xFFFACC15, 0xFF22D3EE, 0xFF8B5CF6];
    for (i, color) in blobs.iter().enumerate() {
        let t = time * 0.25 + i as f32 * 1.3;
        let r = 40.0 + i as f32 * 12.0;
        let cx = (0.5 + 0.38 * (t * 0.9).sin()) * gui[0];
        let cy = (0.5 + 0.35 * (t * 0.7 + i as f32).cos()) * gui[1];
        world.push(Quad::new(Rect::new(cx - r, cy - r, 2.0 * r, 2.0 * r), Fill::Solid(Color::argb(*color))).radius(r));
    }
    world
}

/// Une image de 1280×720 à l'échelle 2, dessinée hors écran et écrite en PNG.
///
/// Plusieurs images sont dessinées avant celle qui est gardée : le compteur montre alors ce
/// qu'a coûté la précédente (temps GPU compris), et les images distantes ont le temps d'arriver.
async fn snapshot(path: &std::path::Path, use_fallback: bool, page: Page, advance: bool, pointer: Option<[f32; 2]>, theme: usize) {
    let instance = wgpu::Instance::default();
    let adapter = instance.request_adapter(&Default::default()).await.expect("carte graphique");
    let (device, queue) = device(&adapter).await;
    let size = [1280u32, 720];
    // Comme la vue non sRGB du jeu.
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Aperçu"),
        size: wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let gui = [size[0] as f32 / 2.0, size[1] as f32 / 2.0];
    let mut demo = Demo::new();
    demo.set_themes(yuyu_client::theme::choices());
    demo.select_theme(theme);
    demo.set_page(page);
    let mut world_renderer = GpuRenderer::new(&device);
    let mut renderer = GpuRenderer::with_pipeline_cache(&device, load_pipeline_cache().as_deref());
    // `avance` : les pipelines préparés avant la première image, comme une porte qui connaît le
    // format à l'avance ; le temps de la préparation est donné à part.
    let mut prepare_ms = None;
    if advance {
        let started = Instant::now();
        renderer.prepare(&device, format);
        prepare_ms = Some(started.elapsed().as_secs_f32() * 1000.0);
    }
    let mut stats = None;
    // Ce qu'a coûté la toute première image (pipelines, premières lettres) : l'à-coup à l'ouverture.
    let mut first_ms = 0.0;
    // Jusqu'à 8 secondes pour les images distantes des pages Images et Contenu.
    let remote = matches!(page, Page::Images | Page::Content);
    let frames = if remote { 80 } else { 6 };
    let mut encoder = device.create_command_encoder(&Default::default());
    for frame in 0..frames {
        // La page Images défile pendant ce temps (40 secondes de grille : plus d'icônes que l'atlas
        // n'en garde, il doit en sortir).
        let time = if page == Page::Images { 1.0 + frame as f32 * 0.5 } else { 1.0 };
        let scene = compose(&mut demo, gui, 2.0, time, use_fallback, stats, Input { pointer, dt: 1.0 / 60.0, ..Input::default() });
        let drawn = paint_frame(&device, &queue, &mut encoder, &view, format, size, Some(&texture), &mut world_renderer, &mut renderer, &world(gui, 1.0), &scene);
        if frame == 0 {
            first_ms = drawn.cpu_ms;
        }
        stats = (!use_fallback).then_some(drawn);
        if frame + 1 == frames {
            break;
        }
        queue.submit([std::mem::replace(&mut encoder, device.create_command_encoder(&Default::default())).finish()]);
        device.poll(wgpu::PollType::wait_indefinitely()).expect("attente du GPU");
        if remote {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }
    let stats = stats.unwrap_or_default();
    let row = size[0] * 4;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Aperçu : relecture"),
        size: u64::from(row * size[1]),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        wgpu::TexelCopyBufferInfo { buffer: &buffer, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: Some(size[1]) } },
        wgpu::Extent3d { width: size[0], height: size[1], depth_or_array_layers: 1 },
    );
    queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |r| r.expect("relecture"));
    device.poll(wgpu::PollType::wait_indefinitely()).expect("attente du GPU");
    let pixels = buffer.slice(..).get_mapped_range().expect("tampon relu").to_vec();
    std::fs::write(path, png(size[0], size[1], &pixels)).expect("écriture du PNG");
    println!(
        "{} : {} quads, {} lettres, {} images, {} verres, {} appel(s) de dessin, {} passes de flou, CPU {:.2} ms (première image {first_ms:.2} ms), GPU {}",
        path.display(),
        stats.quads,
        stats.glyphs,
        stats.images,
        stats.glass,
        stats.draw_calls,
        stats.blur_passes,
        stats.cpu_ms,
        stats.gpu_ms.map_or("—".to_string(), |v| format!("{v:.3} ms"))
    );
    if let Some(ms) = prepare_ms {
        println!("  préparation à l'avance : {ms:.2} ms (cache de pipelines : {})", if renderer.pipeline_cache_data().is_some() { "oui" } else { "non, la carte n'en a pas" });
    }
    save_pipeline_cache(&renderer);
}

/// Un PNG RGBA 8 bits, sans compression (blocs « stored » de deflate) : assez pour un aperçu.
fn png(width: u32, height: u32, rgba: &[u8]) -> Vec<u8> {
    fn crc32(bytes: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for &b in bytes {
            crc ^= u32::from(b);
            for _ in 0..8 {
                crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
            }
        }
        !crc
    }
    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend_from_slice(data);
        out.extend_from_slice(&body);
        out.extend_from_slice(&crc32(&body).to_be_bytes());
    }
    let mut raw = Vec::with_capacity((width as usize * 4 + 1) * height as usize);
    for row in rgba.chunks(width as usize * 4) {
        raw.push(0);
        raw.extend_from_slice(row);
    }
    let mut zlib = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(65_535).collect();
    for (i, block) in blocks.iter().enumerate() {
        zlib.push(u8::from(i + 1 == blocks.len()));
        let len = block.len() as u16;
        zlib.extend_from_slice(&len.to_le_bytes());
        zlib.extend_from_slice(&(!len).to_le_bytes());
        zlib.extend_from_slice(block);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &byte in &raw {
        a = (a + u32::from(byte)) % 65_521;
        b = (b + a) % 65_521;
    }
    zlib.extend_from_slice(&((b << 16) | a).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut header = Vec::new();
    header.extend_from_slice(&width.to_be_bytes());
    header.extend_from_slice(&height.to_be_bytes());
    header.extend_from_slice(&[8, 6, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &header);
    chunk(&mut out, b"IDAT", &zlib);
    chunk(&mut out, b"IEND", &[]);
    out
}

/// Un faux `DrawContext` : les formes unies du repli, redessinées par le GPU sans arrondi, sans
/// dégradé ni anticrénelage, comme le jeu les dessine ; le texte à une seule taille (8 pixels),
/// comme la police du jeu.
struct FlatCanvas {
    scene: Scene,
    texts: TextCache,
}

impl FlatCanvas {
    const FONT: TextStyle = TextStyle::new(8.0, Face::Body);
}

impl Canvas for FlatCanvas {
    fn text(&mut self, text: &str, at: [f32; 2], argb: u32) {
        let laid = self.texts.get(text, &Self::FONT, None);
        self.scene.push_text([at[0], at[1] - 2.0], &laid, Color::argb(argb));
    }
    fn text_width(&mut self, text: &str) -> f32 {
        self.texts.get(text, &Self::FONT, None).size[0]
    }
    fn push_clip(&mut self, rect: [f32; 4]) {
        self.scene.push_clip(Rect::new(rect[0], rect[1], rect[2], rect[3]));
    }
    fn pop_clip(&mut self) {
        self.scene.pop_clip();
    }
    fn fill(&mut self, rect: [f32; 4], argb: u32) {
        self.scene.push(Quad::new(Rect::new(rect[0], rect[1], rect[2], rect[3]), Fill::Solid(Color::argb(argb))));
    }
    fn quad(&mut self, points: [[f32; 2]; 4], argb: u32) {
        // Un quadrilatère convexe tramé par bandes horizontales d'un demi-pixel d'interface : le
        // jeu le dessine en deux triangles, sans anticrénelage, et c'est à peu près ce qu'on voit.
        const STEP: f32 = 0.5;
        let y0 = points.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        let y1 = points.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
        let mut y = y0;
        while y < y1 {
            let mid = y + STEP / 2.0;
            let (mut lo, mut hi) = (f32::MAX, f32::MIN);
            for i in 0..4 {
                let (a, b) = (points[i], points[(i + 1) % 4]);
                if (a[1] <= mid && b[1] > mid) || (b[1] <= mid && a[1] > mid) {
                    let x = a[0] + (mid - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
                    lo = lo.min(x);
                    hi = hi.max(x);
                }
            }
            if hi > lo {
                self.scene.push(Quad::new(Rect::new(lo, y, hi - lo, STEP.min(y1 - y)), Fill::Solid(Color::argb(argb))));
            }
            y += STEP;
        }
    }
    fn fill_gradient(&mut self, rect: [f32; 4], top: u32, bottom: u32) {
        let fill = Fill::Linear { angle: std::f32::consts::FRAC_PI_2, stops: vec![(0.0, Color::argb(top)), (1.0, Color::argb(bottom))] };
        self.scene.push(Quad::new(Rect::new(rect[0], rect[1], rect[2], rect[3]), fill));
    }
}

impl ApplicationHandler for App {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.gpu.is_some() {
            return;
        }
        let attributes = Window::default_attributes().with_title("yuyuframe-gui — aperçu").with_inner_size(LogicalSize::new(1280.0, 720.0));
        let window = Arc::new(event_loop.create_window(attributes).expect("fenêtre"));
        self.gpu = Some(pollster::block_on(Gpu::new(window)));
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        let Some(gpu) = self.gpu.as_mut() else { return };
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => gpu.resize(size),
            WindowEvent::CursorMoved { position, .. } => {
                self.input.push(Event::Pointer([position.x as f32 / self.gui_scale, position.y as f32 / self.gui_scale]));
            }
            WindowEvent::CursorLeft { .. } => self.input.push(Event::PointerLeft),
            WindowEvent::MouseInput { state, button, .. } => {
                let ours = match button {
                    MouseButton::Left => Some(Button::Primary),
                    MouseButton::Right => Some(Button::Secondary),
                    MouseButton::Middle => Some(Button::Middle),
                    _ => None,
                };
                match (ours, state) {
                    (Some(b), ElementState::Pressed) => self.input.push(Event::Press(b)),
                    (Some(b), ElementState::Released) => self.input.push(Event::Release(b)),
                    // Les autres boutons, comme le jeu les compte (3 = « Souris 4 »).
                    (None, ElementState::Pressed) => self.input.push(Event::OtherButton(match button {
                        MouseButton::Back => 3,
                        MouseButton::Forward => 4,
                        MouseButton::Other(n) => i32::from(n),
                        _ => 5,
                    })),
                    (None, ElementState::Released) => {}
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                // Un cran vaut un ; les pixels d'un pavé tactile sont divisés par 30, comme le jeu.
                let notches = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 30.0,
                };
                self.input.push(Event::Wheel(notches));
            }
            WindowEvent::ModifiersChanged(m) => {
                self.modifiers = m.state();
                self.input.push(Event::Modifiers { shift: self.modifiers.shift_key(), ctrl: self.modifiers.control_key(), alt: self.modifiers.alt_key() });
            }
            WindowEvent::KeyboardInput { event: KeyEvent { logical_key, location, text, state: ElementState::Pressed, .. }, .. } => {
                match &logical_key {
                    Key::Named(NamedKey::F1) => self.gui_scale = 1.0,
                    Key::Named(NamedKey::F2) => self.gui_scale = 2.0,
                    Key::Named(NamedKey::F3) => self.gui_scale = 3.0,
                    Key::Named(NamedKey::F4) => self.gui_scale = 4.0,
                    Key::Named(NamedKey::F5) => self.fallback = !self.fallback,
                    Key::Named(NamedKey::Escape) if !self.demo.wants_escape() => event_loop.exit(),
                    _ => {
                        let Some(name) = vanilla_name(&logical_key, location) else { return };
                        let ctrl = self.modifiers.control_key();
                        if ctrl
                            && (name == "key.keyboard.c" || name == "key.keyboard.x")
                            && let Some(selection) = self.demo.selection()
                        {
                            self.clipboard = selection.to_string();
                        }
                        if ctrl && name == "key.keyboard.v" {
                            self.input.push(Event::Paste(self.clipboard.clone()));
                        }
                        self.input.push(Event::Key(name));
                        if !ctrl && let Some(t) = text {
                            let t: String = t.chars().filter(|c| !c.is_control()).collect();
                            if !t.is_empty() {
                                self.input.push(Event::Text(t));
                            }
                        }
                    }
                }
            }
            WindowEvent::RedrawRequested => {
                let dt = self.last_frame.elapsed().as_secs_f32();
                self.last_frame = Instant::now();
                self.stats = gpu.render(&mut self.demo, self.gui_scale, self.started.elapsed().as_secs_f32(), self.fallback, self.stats, &mut self.input, dt);
                self.frames += 1;
                if self.last_title.elapsed().as_secs_f32() >= 1.0 {
                    let fps = self.frames as f32 / self.last_title.elapsed().as_secs_f32();
                    let engine = if self.fallback { "repli" } else { "GPU" };
                    gpu.window.set_title(&format!("yuyuframe-gui — aperçu ({engine}, échelle {}, {fps:.0} i/s)", self.gui_scale));
                    self.frames = 0;
                    self.last_title = Instant::now();
                }
                gpu.window.request_redraw();
            }
            _ => {}
        }
    }
}

/// Le nom de vanilla d'une touche (`key.keyboard.left`, `key.keyboard.right.shift`), celui que le
/// jeu donne : l'écran reçoit les mêmes noms dans l'aperçu et dans le jeu.
fn vanilla_name(key: &Key, location: KeyLocation) -> Option<String> {
    let side = if location == KeyLocation::Right { "right" } else { "left" };
    let short = match key {
        Key::Character(c) => c.to_lowercase(),
        Key::Named(named) => match named {
            NamedKey::Escape => "escape".into(),
            NamedKey::Tab => "tab".into(),
            NamedKey::Enter => if location == KeyLocation::Numpad { "keypad.enter".into() } else { "enter".into() },
            NamedKey::Backspace => "backspace".into(),
            NamedKey::Delete => "delete".into(),
            NamedKey::Insert => "insert".into(),
            NamedKey::Space => "space".into(),
            NamedKey::ArrowLeft => "left".into(),
            NamedKey::ArrowRight => "right".into(),
            NamedKey::ArrowUp => "up".into(),
            NamedKey::ArrowDown => "down".into(),
            NamedKey::Home => "home".into(),
            NamedKey::End => "end".into(),
            NamedKey::PageUp => "page.up".into(),
            NamedKey::PageDown => "page.down".into(),
            NamedKey::CapsLock => "caps.lock".into(),
            NamedKey::Shift => format!("{side}.shift"),
            NamedKey::Control => format!("{side}.control"),
            NamedKey::Alt => format!("{side}.alt"),
            NamedKey::AltGraph => "right.alt".into(),
            NamedKey::Super => format!("{side}.win"),
            NamedKey::F6 => "f6".into(),
            NamedKey::F7 => "f7".into(),
            NamedKey::F8 => "f8".into(),
            NamedKey::F9 => "f9".into(),
            NamedKey::F10 => "f10".into(),
            NamedKey::F11 => "f11".into(),
            NamedKey::F12 => "f12".into(),
            _ => return None,
        },
        _ => return None,
    };
    // Un caractère d'une seule touche (lettre, chiffre, ponctuation) ; un texte composé n'a pas
    // de nom de touche.
    if short.chars().count() > 1 && matches!(key, Key::Character(_)) {
        return None;
    }
    Some(format!("key.keyboard.{short}"))
}
