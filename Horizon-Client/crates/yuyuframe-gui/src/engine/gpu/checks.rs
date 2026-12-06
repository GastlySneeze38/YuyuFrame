//! Vérifications sur une vraie carte graphique, ignorées par défaut (pas de GPU partout) :
//! `cargo test -p yuyuframe-gui --features own-wgpu,own-io -- --ignored`.

use super::{wgpu, GpuFrame, GpuRenderer};
use crate::engine::door::{DoorCaps, Layer};
use crate::geometry::Rect;
use crate::paint::{Color, Fill};
use crate::scene::{Glass, Quad, Scene};

const SIZE: [u32; 2] = [640, 360];

fn device() -> (wgpu::Device, wgpu::Queue) {
    pollster::block_on(async {
        let instance = wgpu::Instance::default();
        let adapter = instance.request_adapter(&Default::default()).await.expect("carte graphique");
        adapter.request_device(&Default::default()).await.expect("device")
    })
}

/// Un monde coloré qui bouge peu : des bandes et des taches.
fn world() -> Scene {
    let mut world = Scene::new([SIZE[0] as f32, SIZE[1] as f32]);
    world.push(Quad::new(Rect::new(0.0, 0.0, 640.0, 360.0), Fill::Linear { angle: 0.7, stops: vec![(0.0, Color::argb(0xFF3B6EA8)), (1.0, Color::argb(0xFF5E8F3E))] }));
    for i in 0..12 {
        let x = i as f32 * 53.0;
        world.push(Quad::new(Rect::new(x, 0.0, 7.0, 360.0), Fill::Solid(Color::argb(0xC0FFFFFF))));
        world.push(Quad::new(Rect::new(x * 0.9, 30.0 * (i % 7) as f32, 40.0, 40.0), Fill::Solid(Color::argb(0xFFF97316 ^ (i * 0x00102030)))).radius(20.0));
    }
    world
}

/// Le monde, puis l'interface par-dessus avec le fond lisible ; rend les pixels.
fn render(device: &wgpu::Device, queue: &wgpu::Queue, scene: &Scene) -> Vec<u8> {
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: SIZE[0], height: SIZE[1], depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    let caps = DoorCaps { layer: Layer::AboveAll, backdrop: true };
    GpuRenderer::new(device).draw(GpuFrame { device, queue, encoder: &mut encoder, target: &view, format, size: SIZE, caps, backdrop: None }, &world());
    GpuRenderer::new(device).draw(GpuFrame { device, queue, encoder: &mut encoder, target: &view, format, size: SIZE, caps, backdrop: Some(&texture) }, scene);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(SIZE[0] * SIZE[1] * 4),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        wgpu::TexelCopyBufferInfo { buffer: &buffer, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(SIZE[0] * 4), rows_per_image: Some(SIZE[1]) } },
        wgpu::Extent3d { width: SIZE[0], height: SIZE[1], depth_or_array_layers: 1 },
    );
    queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(wgpu::MapMode::Read, |r| r.expect("relecture"));
    device.poll(wgpu::PollType::wait_indefinitely()).expect("attente du GPU");
    buffer.slice(..).get_mapped_range().expect("tampon relu").to_vec()
}

/// Le plus grand écart d'une composante entre deux rendus, dans `rect`.
fn worst(a: &[u8], b: &[u8], rect: Rect) -> u8 {
    let mut worst = 0;
    for y in rect.y as u32..(rect.y + rect.h) as u32 {
        for x in rect.x as u32..(rect.x + rect.w) as u32 {
            let at = ((y * SIZE[0] + x) * 4) as usize;
            for c in 0..4 {
                worst = worst.max(a[at + c].abs_diff(b[at + c]));
            }
        }
    }
    worst
}

#[test]
#[ignore = "demande une carte graphique"]
fn le_flou_limite_aux_panneaux_donne_le_meme_verre() {
    let (device, queue) = device();
    let small = Rect::new(60.0, 50.0, 110.0, 70.0);
    // Un flou léger (3 niveaux) et un flou fort (5 niveaux, départ au quart).
    for blur in [6.0, 40.0] {
        let alone = {
            let mut scene = Scene::new([SIZE[0] as f32, SIZE[1] as f32]);
            scene.push_glass(Glass::new(small).radius(12.0).blur(blur));
            render(&device, &queue, &scene)
        };
        // Un second panneau à l'autre bout : le flou couvre alors tout l'écran.
        let with_far = {
            let mut scene = Scene::new([SIZE[0] as f32, SIZE[1] as f32]);
            scene.push_glass(Glass::new(small).radius(12.0).blur(blur));
            scene.push_glass(Glass::new(Rect::new(560.0, 300.0, 70.0, 50.0)).blur(blur));
            render(&device, &queue, &scene)
        };
        assert_eq!(worst(&alone, &with_far, small), 0, "flou {blur} : le petit panneau doit être le même");
    }
}

#[test]
#[ignore = "demande une carte graphique"]
fn un_atlas_plein_ajoute_une_page_sans_rien_perdre() {
    let (device, queue) = device();
    let mut renderer = GpuRenderer::new(&device);
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: SIZE[0], height: SIZE[1], depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    // Quatre images de 600² ne tiennent pas dans une page de 1026² : il en faut au moins deux,
    // dans la même image (rien ne peut sortir).
    let images: Vec<_> = (0..4u8).map(|i| crate::image::Image::from_rgba(600, 600, vec![i * 60; 600 * 600 * 4]).expect("image")).collect();
    let mut scene = Scene::new([300.0, 180.0]);
    for (i, image) in images.iter().enumerate() {
        // En pixel art : rangées à leur taille, sans réduction d'avance.
        scene.push_image(crate::scene::ImageQuad::new(Rect::new(i as f32 * 70.0, 0.0, 60.0, 60.0), image).pixelated());
    }
    let mut encoder = device.create_command_encoder(&Default::default());
    let caps = DoorCaps { layer: Layer::AboveAll, backdrop: false };
    let stats = renderer.draw(GpuFrame { device: &device, queue: &queue, encoder: &mut encoder, target: &view, format, size: SIZE, caps, backdrop: None }, &scene);
    queue.submit([encoder.finish()]);
    device.poll(wgpu::PollType::wait_indefinitely()).expect("attente du GPU");
    assert_eq!(stats.images, 4, "aucune image remplacée par sa couleur moyenne");
    assert!(stats.image_pages >= 2, "{stats:?}");
    assert_eq!(stats.draw_calls, 1, "les quatre images en un appel, sur plusieurs pages");
}

#[test]
#[ignore = "demande une carte graphique"]
fn un_calque_zoome_dessine_comme_la_forme_deja_zoomee() {
    let (device, queue) = device();
    let quad = |rect: Rect, radius: f32, border: f32| {
        Quad::new(rect, Fill::Linear { angle: 0.4, stops: vec![(0.0, Color::argb(0xFF8B5CF6)), (1.0, Color::argb(0xFF22D3EE))] })
            .radius(radius)
            .border(border, Color::argb(0xC0FFFFFF))
            .shadow(crate::paint::Shadow { offset: [0.0, 3.0], blur: 8.0, spread: 1.0, color: Color::argb(0x90000000) })
    };
    let in_layer = {
        let mut scene = Scene::new([SIZE[0] as f32, SIZE[1] as f32]);
        scene.push_layer_styled(crate::scene::LayerStyle::new().opacity(0.6).zoom(1.5, [100.0, 100.0], [20.0, -10.0]));
        scene.push(quad(Rect::new(60.0, 60.0, 80.0, 50.0), 10.0, 2.0));
        scene.push_glass(Glass::new(Rect::new(160.0, 60.0, 60.0, 40.0)).radius(8.0));
        scene.pop_layer();
        render(&device, &queue, &scene)
    };
    let already = {
        let mut scene = Scene::new([SIZE[0] as f32, SIZE[1] as f32]);
        // p' = 1,5·p + (100·(1 − 1,5) + 20, 100·(1 − 1,5) − 10) = 1,5·p + (−30, −60)
        let mut q = quad(Rect::new(60.0, 30.0, 120.0, 75.0), 15.0, 3.0);
        q.fill = q.fill.faded(0.6);
        q.border = q.border.map(|b| crate::paint::Border { color: b.color.with_alpha(b.color.a * 0.6), ..b });
        q.shadow = q.shadow.map(|s| crate::paint::Shadow { offset: [0.0, 4.5], blur: 12.0, spread: 1.5, color: s.color.with_alpha(s.color.a * 0.6) });
        scene.push(q);
        let mut glass = Glass::new(Rect::new(210.0, 30.0, 90.0, 60.0)).radius(12.0);
        glass.opacity = 0.6;
        scene.push_glass(glass);
        render(&device, &queue, &scene)
    };
    assert!(worst(&in_layer, &already, Rect::new(0.0, 0.0, SIZE[0] as f32, SIZE[1] as f32)) <= 1);
}

#[test]
#[ignore = "demande une carte graphique"]
fn un_texte_decale_est_le_meme_texte() {
    let (device, queue) = device();
    let layout = std::sync::Arc::new(crate::text::layout("Décalé, pas flou", &crate::text::TextStyle::new(18.0, crate::text::Face::Body), None));
    let white = Color::argb(0xFFFFFFFF);
    let in_layer = {
        let mut scene = Scene::new([SIZE[0] as f32, SIZE[1] as f32]);
        scene.push_layer_styled(crate::scene::LayerStyle::new().offset(30.0, 12.0));
        scene.push_text([20.0, 20.0], &layout, white);
        scene.pop_layer();
        render(&device, &queue, &scene)
    };
    let already = {
        let mut scene = Scene::new([SIZE[0] as f32, SIZE[1] as f32]);
        scene.push_text([50.0, 32.0], &layout, white);
        render(&device, &queue, &scene)
    };
    assert_eq!(worst(&in_layer, &already, Rect::new(0.0, 0.0, SIZE[0] as f32, SIZE[1] as f32)), 0);
    // Zoomé : les lettres sont dessinées (agrandies), pas perdues.
    let zoomed = {
        let mut scene = Scene::new([SIZE[0] as f32, SIZE[1] as f32]);
        scene.push_layer_styled(crate::scene::LayerStyle::new().zoom(1.3, [20.0, 20.0], [0.0, 0.0]));
        scene.push_text([20.0, 20.0], &layout, white);
        scene.pop_layer();
        render(&device, &queue, &scene)
    };
    let world_only = render(&device, &queue, &Scene::new([SIZE[0] as f32, SIZE[1] as f32]));
    // Au repos le texte s'arrête à 20 + largeur ; zoomé de 1,3 autour de son coin, il va jusqu'à
    // 20 + 1,3 × largeur.
    let end = 20.0 + layout.size[0];
    let beyond = Rect::new(end + 2.0, 20.0, layout.size[0] * 0.25, layout.size[1] * 1.3);
    let rest = {
        let mut scene = Scene::new([SIZE[0] as f32, SIZE[1] as f32]);
        scene.push_text([20.0, 20.0], &layout, white);
        render(&device, &queue, &scene)
    };
    assert_eq!(worst(&rest, &world_only, beyond), 0, "le texte au repos ne va pas jusque-là");
    assert!(worst(&zoomed, &world_only, beyond) > 100, "la fin du texte zoomé dépasse là où le texte au repos s'arrête");
}

#[test]
#[ignore = "demande une carte graphique"]
fn un_emoji_est_dessine_en_couleur_et_un_texte_riche_en_plusieurs() {
    let (device, queue) = device();
    let style = crate::text::TextStyle::new(28.0, crate::text::Face::Body);
    let emoji = std::sync::Arc::new(crate::text::layout("😀", &style, None));
    if emoji.glyphs.first().is_none_or(|g| g.glyph.glyph_id == 0) {
        return; // pas de police d'émojis sur cette machine
    }
    let mut scene = Scene::new([SIZE[0] as f32, SIZE[1] as f32]);
    scene.push(Quad::new(Rect::new(0.0, 0.0, 640.0, 360.0), Fill::Solid(Color::argb(0xFF000000))));
    scene.push_text([20.0, 20.0], &emoji, Color::argb(0xFFFFFFFF));
    let spans = [crate::text::Span::new("rouge ").color(Color::argb(0xFFFF0000)), crate::text::Span::new("vert").color(Color::argb(0xFF00FF00))];
    let rich = std::sync::Arc::new(crate::text::layout_rich(&spans, &style, None));
    scene.push_text([20.0, 100.0], &rich, Color::argb(0xFFFFFFFF));
    let pixels = render(&device, &queue, &scene);
    let at = |x: u32, y: u32| &pixels[((y * SIZE[0] + x) * 4) as usize..][..4];
    // Le visage jaune : du rouge et du vert, peu de bleu.
    let yellow = (20..60).flat_map(|x| (20..60).map(move |y| (x, y))).filter(|&(x, y)| {
        let p = at(x, y);
        p[0] > 180 && p[1] > 120 && p[2] < 90
    });
    assert!(yellow.count() > 50, "l'émoji est en couleur");
    let row = |y0: u32| (20..200).flat_map(move |x| (y0..y0 + 30).map(move |y| (x, y)));
    assert!(row(100).any(|(x, y)| at(x, y)[0] > 200 && at(x, y)[1] < 60), "du rouge");
    assert!(row(100).any(|(x, y)| at(x, y)[1] > 200 && at(x, y)[0] < 60), "du vert");
}

#[test]
#[ignore = "demande une carte graphique"]
fn les_formes_et_les_degrades_tombent_ou_il_faut() {
    use std::f32::consts::{FRAC_PI_2, PI};
    let (device, queue) = device();
    let white = Fill::Solid(Color::argb(0xFFFFFFFF));
    let mut scene = Scene::new([SIZE[0] as f32, SIZE[1] as f32]);
    scene.push(Quad::new(Rect::new(0.0, 0.0, 640.0, 360.0), Fill::Solid(Color::argb(0xFF000000))));
    // Un demi-anneau qui part du haut et tourne vers la droite (sens des aiguilles d'une montre).
    scene.push(Quad::arc([60.0, 60.0], 40.0, 10.0, -FRAC_PI_2, PI, white.clone()));
    scene.push(Quad::diamond(Rect::new(120.0, 20.0, 80.0, 80.0), white.clone()));
    scene.push(Quad::segment([220.0, 30.0], [300.0, 90.0], 6.0, white.clone()));
    let corners = Fill::Corners([Color::argb(0xFFFF0000), Color::argb(0xFF00FF00), Color::argb(0xFF0000FF), Color::argb(0xFFFFFFFF)]);
    scene.push(Quad::new(Rect::new(20.0, 140.0, 100.0, 100.0), corners));
    let conic = Fill::Conic { center: [0.5, 0.5], angle: 0.0, stops: vec![(0.0, Color::argb(0xFF000000)), (1.0, Color::argb(0xFFFFFFFF))] };
    scene.push(Quad::new(Rect::new(140.0, 140.0, 100.0, 100.0), conic));
    let between = Fill::LinearBetween { from: [0.0, 0.0], to: [0.0, 1.0], stops: vec![(0.0, Color::argb(0xFFFF0000)), (1.0, Color::argb(0xFF0000FF))] };
    scene.push(Quad::new(Rect::new(260.0, 140.0, 100.0, 100.0), between));
    // Les bords : blanc sur les bords, noir au milieu (bande de 20 px).
    let edges = Fill::edges([200.0, 100.0], 20.0, vec![(0.0, Color::argb(0xFF000000)), (1.0, Color::argb(0xFFFFFFFF))]);
    scene.push(Quad::new(Rect::new(400.0, 140.0, 200.0, 100.0), edges));
    let pixels = render(&device, &queue, &scene);
    let at = |x: u32, y: u32| [0, 1, 2].map(|c| pixels[((y * SIZE[0] + x) * 4 + c) as usize]);
    // Anneau : à droite (dans le demi-tour) plein, à gauche vide, au centre vide.
    assert_eq!(at(95, 60), [255; 3], "bord droit de l'anneau");
    assert_eq!(at(25, 60), [0; 3], "le bord gauche n'est pas dans le demi-tour");
    assert_eq!(at(60, 60), [0; 3], "le trou");
    // Losange : centre plein, coin du rectangle vide.
    assert_eq!(at(160, 60), [255; 3]);
    assert_eq!(at(125, 25), [0; 3]);
    // Trait : son milieu plein, hors du trait vide.
    assert_eq!(at(260, 60), [255; 3]);
    assert_eq!(at(260, 35), [0; 3]);
    // Quatre coins : rouge en haut à gauche, bleu en bas à droite.
    let tl = at(21, 141);
    assert!(tl[0] > 240 && tl[1] < 20 && tl[2] < 20, "{tl:?}");
    let br = at(118, 238);
    assert!(br[2] > 240 && br[0] < 20, "{br:?}");
    // Conique : sombre juste sous l'axe de départ (début du tour), clair juste au-dessus (fin).
    assert!(at(220, 192)[0] < 40, "{:?}", at(220, 192));
    assert!(at(220, 188)[0] > 215, "{:?}", at(220, 188));
    // Entre deux points, de haut en bas : rouge en haut, bleu en bas.
    assert!(at(310, 142)[0] > 240 && at(310, 238)[2] > 240);
    // Bords : clair contre le bord, noir au centre et passé la bande, coin plus clair que le côté.
    assert!(at(401, 190)[0] > 220, "{:?}", at(401, 190));
    assert!(at(500, 190)[0] < 10 && at(430, 190)[0] < 10, "{:?} {:?}", at(500, 190), at(430, 190));
    assert!(at(405, 145)[0] > at(405, 190)[0], "{:?} {:?}", at(405, 145), at(405, 190));
}

#[test]
#[ignore = "demande une carte graphique"]
fn pixel_art_net_neuf_morceaux_et_icone_reduite() {
    let (device, queue) = device();
    let image = |w: u32, h: u32, f: &dyn Fn(u32, u32) -> [u8; 4]| {
        let mut px = Vec::new();
        for y in 0..h {
            for x in 0..w {
                px.extend_from_slice(&f(x, y));
            }
        }
        crate::image::Image::from_rgba(w, h, px).expect("image")
    };
    // 2 × 2 : rouge, vert / bleu, blanc.
    let checker = image(2, 2, &|x, y| [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255], [255, 255, 255, 255]][(y * 2 + x) as usize]);
    // 3 × 3 : un cadre rouge autour d'un centre bleu.
    let frame = image(3, 3, &|x, y| if x == 1 && y == 1 { [0, 0, 255, 255] } else { [255, 0, 0, 255] });
    // Une grille d'un pixel sur deux, noir et blanc.
    let fine = image(128, 128, &|x, y| if (x + y) % 2 == 0 { [255, 255, 255, 255] } else { [0, 0, 0, 255] });
    let mut scene = Scene::new([SIZE[0] as f32, SIZE[1] as f32]);
    scene.push(Quad::new(Rect::new(0.0, 0.0, 640.0, 360.0), Fill::Solid(Color::argb(0xFF000000))));
    scene.push_image(crate::scene::ImageQuad::new(Rect::new(10.0, 10.0, 40.0, 40.0), &checker).pixelated());
    scene.push_image(crate::scene::ImageQuad::new(Rect::new(70.0, 10.0, 80.0, 30.0), &frame).nine_slice([1.0; 4], [4.0; 4]));
    scene.push_image(crate::scene::ImageQuad::new(Rect::new(170.0, 10.0, 16.0, 16.0), &fine));
    let pixels = render(&device, &queue, &scene);
    let at = |x: u32, y: u32| [0, 1, 2].map(|c| pixels[((y * SIZE[0] + x) * 4 + c) as usize]);
    // Au plus proche : chaque quart d'une seule couleur, jusqu'au bord commun.
    assert_eq!(at(29, 29), [255, 0, 0]);
    assert_eq!(at(30, 29), [0, 255, 0]);
    assert_eq!(at(29, 30), [0, 0, 255]);
    // Neuf morceaux : 4 pixels de bord rouge, le milieu bleu sur toute la longueur.
    assert_eq!(at(71, 20), [255, 0, 0]);
    assert_eq!(at(110, 11), [255, 0, 0], "le bord haut s'étire");
    assert_eq!(at(110, 25), [0, 0, 255], "le milieu aussi");
    assert_eq!(at(148, 25), [255, 0, 0]);
    // Une grille fine réduite d'avance : un gris régulier, pas des taches noires et blanches.
    for y in 12..24 {
        for x in 172..184 {
            let v = at(x, y)[0];
            assert!((96..=160).contains(&v), "({x}, {y}) = {v}");
        }
    }
}

#[test]
#[ignore = "demande une carte graphique"]
fn le_verre_voit_le_monde_de_la_scene_et_porte_son_relief() {
    let (device, queue) = device();
    let pane = Rect::new(200.0, 100.0, 200.0, 140.0);
    let glass = || Glass::new(pane).radius(16.0).tint(Color::argb(0x10000000)).blur(4.0);
    // Sans monde : le verre floute l'image du jeu (le monde de `render`).
    let plain = {
        let mut scene = Scene::new([SIZE[0] as f32, SIZE[1] as f32]);
        scene.push_glass(glass());
        render(&device, &queue, &scene)
    };
    // Avec un monde rouge uni posé par la scène : le verre le voit rouge.
    let with_world = {
        let mut scene = Scene::new([SIZE[0] as f32, SIZE[1] as f32]);
        scene.push(Quad::new(Rect::new(0.0, 0.0, 640.0, 360.0), Fill::Solid(Color::argb(0xFFD02020))));
        scene.end_world();
        scene.push_glass(glass());
        render(&device, &queue, &scene)
    };
    let at = |p: &[u8], x: u32, y: u32| [0, 1, 2].map(|c| p[((y * SIZE[0] + x) * 4 + c) as usize]);
    let center = at(&with_world, 300, 170);
    assert!(center[0] > 170 && center[1] < 60, "le verre montre le monde de la scène : {center:?}");
    assert_ne!(at(&plain, 300, 170), center);
    // Le liseré : le coin haut-gauche éclairé est plus clair que le coin haut-droite, à l'ombre.
    let lit = at(&with_world, 230, 101);
    let unlit = at(&with_world, 370, 101);
    assert!(lit[1] > unlit[1] + 20, "coin éclairé {lit:?}, coin à l'ombre {unlit:?}");
}

#[test]
#[ignore = "demande une carte graphique"]
fn un_chemin_trace_et_un_titre_a_contour() {
    use std::sync::Arc;
    let (device, queue) = device();
    let mut scene = Scene::new([SIZE[0] as f32, SIZE[1] as f32]);
    scene.push(Quad::new(Rect::new(0.0, 0.0, 640.0, 360.0), Fill::Solid(Color::argb(0xFF000000))));
    // Un « V » tracé de 6 pixels, bouts ronds.
    let v = Arc::new(crate::scene::Path::new().move_to([0.0, 0.0]).line_to([30.0, 60.0]).line_to([60.0, 0.0]));
    scene.push_path([20.0, 20.0], &v, crate::scene::PathStyle::stroke(6.0).round(), Color::argb(0xFFFFFFFF));
    // Un triangle plein.
    let tri = Arc::new(crate::scene::Path::polygon(&[[0.0, 0.0], [40.0, 0.0], [20.0, 30.0]]));
    scene.push_path([120.0, 20.0], &tri, crate::scene::PathStyle::fill(), Color::argb(0xFF00FF00));
    // Un titre à contour rouge.
    let laid = Arc::new(crate::text::layout("YU", &crate::text::TextStyle::new(40.0, crate::text::Face::Display), None));
    let outline = Arc::new(crate::text::outline(&laid));
    scene.push_text_outlined([200.0, 20.0], &laid, Color::argb(0xFFFFFFFF), &outline, Color::argb(0xFFFF0000), 2.0);
    let pixels = render(&device, &queue, &scene);
    let at = |x: u32, y: u32| [0, 1, 2].map(|c| pixels[((y * SIZE[0] + x) * 4 + c) as usize]);
    assert_eq!(at(50, 80), [255; 3], "la pointe du V");
    assert_eq!(at(50, 40), [0; 3], "le creux du V");
    assert_eq!(at(140, 25), [0, 255, 0], "dans le triangle");
    assert_eq!(at(125, 45), [0; 3], "hors du triangle");
    let red = (200..300).flat_map(|x| (20..80).map(move |y| (x, y))).filter(|&(x, y)| { let p = at(x, y); p[0] > 200 && p[1] < 60 }).count();
    let white = (200..300).flat_map(|x| (20..80).map(move |y| (x, y))).filter(|&(x, y)| at(x, y) == [255; 3]).count();
    assert!(red > 60 && white > 100, "un contour rouge ({red}) autour de lettres blanches ({white})");
}

#[test]
#[ignore = "demande une carte graphique"]
fn multiplier_assombrit_et_ecran_eclaircit() {
    let (device, queue) = device();
    let mut scene = Scene::new([SIZE[0] as f32, SIZE[1] as f32]);
    scene.push(Quad::new(Rect::new(0.0, 0.0, 640.0, 360.0), Fill::Solid(Color::argb(0xFF808080))));
    scene.push(Quad::new(Rect::new(10.0, 10.0, 40.0, 40.0), Fill::Solid(Color::argb(0xFFFF0000))).blend(crate::paint::Blend::Multiply));
    scene.push(Quad::new(Rect::new(60.0, 10.0, 40.0, 40.0), Fill::Solid(Color::argb(0xFF0000FF))).blend(crate::paint::Blend::Screen));
    scene.push(Quad::new(Rect::new(110.0, 10.0, 40.0, 40.0), Fill::Solid(Color::argb(0xFF00FF00))));
    let pixels = render(&device, &queue, &scene);
    let at = |x: u32, y: u32| [0, 1, 2].map(|c| pixels[((y * SIZE[0] + x) * 4 + c) as usize]);
    assert_eq!(at(30, 30), [128, 0, 0], "gris × rouge");
    assert_eq!(at(80, 30), [128, 128, 255], "écran : gris éclairci, bleu plein");
    assert_eq!(at(130, 30), [0, 255, 0], "par-dessus, comme avant");
}

#[test]
#[ignore = "demande une carte graphique"]
fn la_clarte_du_fond_se_relit_en_differe() {
    let (device, queue) = device();
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: SIZE[0], height: SIZE[1], depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    // Le monde : blanc à gauche, noir à droite.
    let mut world = Scene::new([SIZE[0] as f32, SIZE[1] as f32]);
    world.push(Quad::new(Rect::new(0.0, 0.0, 320.0, 360.0), Fill::Solid(Color::argb(0xFFFFFFFF))));
    world.push(Quad::new(Rect::new(320.0, 0.0, 320.0, 360.0), Fill::Solid(Color::argb(0xFF000000))));
    let mut painter = GpuRenderer::new(&device);
    let mut renderer = GpuRenderer::new(&device);
    renderer.want_backdrop_tone(true);
    let ui = {
        let mut s = Scene::new([SIZE[0] as f32, SIZE[1] as f32]);
        s.push(Quad::new(Rect::new(0.0, 0.0, 1.0, 1.0), Fill::Solid(Color::TRANSPARENT)));
        s
    };
    for _ in 0..4 {
        let mut encoder = device.create_command_encoder(&Default::default());
        let caps = DoorCaps { layer: Layer::AboveAll, backdrop: false };
        painter.draw(GpuFrame { device: &device, queue: &queue, encoder: &mut encoder, target: &view, format, size: SIZE, caps, backdrop: None }, &world);
        let caps = DoorCaps { layer: Layer::AboveAll, backdrop: true };
        renderer.draw(GpuFrame { device: &device, queue: &queue, encoder: &mut encoder, target: &view, format, size: SIZE, caps, backdrop: Some(&texture) }, &ui);
        queue.submit([encoder.finish()]);
        device.poll(wgpu::PollType::wait_indefinitely()).expect("attente du GPU");
    }
    let tone = renderer.backdrop_tone().expect("clarté relue");
    assert!(tone.is_light([0.1, 0.1, 0.2, 0.5]), "{}", tone.luminance([0.1, 0.1, 0.2, 0.5]));
    assert!(tone.luminance([0.7, 0.1, 0.2, 0.5]) < 0.05);
}
