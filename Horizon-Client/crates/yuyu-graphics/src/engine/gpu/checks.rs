//! Vérifications sur une vraie carte graphique, ignorées par défaut (pas de GPU partout) :
//! `cargo test -p yuyu-graphics --features own-wgpu,own-io -- --ignored`.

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
        scene.push_image(crate::scene::ImageQuad::new(Rect::new(i as f32 * 70.0, 0.0, 60.0, 60.0), image));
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
