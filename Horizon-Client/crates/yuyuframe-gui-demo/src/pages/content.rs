//! La page du contenu : ce qui montre des choses plutôt que des réglages. Une galerie d'images
//! distantes et des places d'attente, un grand titre doublé, un lien qui lance des confettis, un
//! document par blocs, le personnage en 3D posé et éclairé à côté d'une tuile en relief, une grille
//! où l'on dessine, et une vignette sur les bords.

use std::f32::consts::PI;

use yuyuframe_gui::model::{render_posed, rounded_tile, Lighting, Mesh, Pose, TileUv, View3D};
use yuyuframe_gui::particles::Particles;
use yuyuframe_gui::prelude::*;
use yuyuframe_gui::text::Span;
use yuyuframe_gui::{Image, ImageQuad, RemoteImages};

const GALLERY: [&str; 3] = ["https://cdn.modrinth.com/data/AANobbMI/icon.png", "https://mc-heads.net/avatar/MHF_Steve/64", "https://mc-heads.net/avatar/MHF_Alex/64"];
const GRID: usize = 12;

/// Ce que la page garde.
pub struct Content {
    pub gallery: usize,
    pub pixels: Vec<u32>,
    particles: Particles,
    /// Le personnage et la tuile rendus, et l'image (au trentième de seconde) dont ils datent.
    renders: Option<(u32, Image, Image)>,
    skin: Option<Image>,
    tile_texture: Option<Image>,
    pub last: String,
}

impl Default for Content {
    fn default() -> Self {
        let mut pixels = vec![0u32; GRID * GRID];
        // Un petit réticule pour commencer.
        for i in 3..9 {
            pixels[6 * GRID + i] = 0xFFFFFFFF;
            pixels[i * GRID + 6] = 0xFFFFFFFF;
        }
        Self { gallery: 0, pixels, particles: Particles::new(), renders: None, skin: None, tile_texture: None, last: String::new() }
    }
}

/// La page.
pub fn draw(ui: &mut Ui<'_>, area: Rect, c: &mut Content, remote: &RemoteImages) {
    let theme = ui.theme;
    let p = theme.palette;
    let gap = theme.space(space::S16);
    let col_w = (area.w - 2.0 * gap) / 3.0;
    let heading = theme.text_sized(theme.text_size(Text::Heading) * 0.8, Face::Strong);
    let title = |ui: &mut Ui<'_>, x: f32, y: f32, t: &str| {
        label::text(ui, [x, y], t, heading, p.accent_light(), None);
    };
    let top = area.y + theme.space(space::S4);

    // 1. Les images : une galerie, et des places d'attente.
    let x = area.x;
    title(ui, x, top, "Galerie");
    let gallery_rect = Rect::new(x, top + theme.px(18.0), col_w, (area.h * 0.55).max(80.0));
    if gallery(ui, id("contenu.galerie"), gallery_rect, &GALLERY, remote, &mut c.gallery) {
        c.last = format!("Image {} sur {}", c.gallery + 1, GALLERY.len());
    }
    let y = gallery_rect.y + gallery_rect.h + theme.space(space::S12);
    title(ui, x, y, "En attente");
    let wait = Rect::new(x, y + theme.px(18.0), col_w, theme.px(40.0));
    skeleton(ui, Rect::new(wait.x, wait.y, wait.h, wait.h), wait.h / 2.0);
    let line_h = theme.px(9.0);
    skeleton_lines(ui, Rect::new(wait.x + wait.h + theme.space(space::S8), wait.y + theme.space(space::S4), wait.w - wait.h - theme.space(space::S8), wait.h), 3, line_h);

    // 2. Le texte : un grand titre, un lien, un document.
    let x = area.x + col_w + gap;
    let size = display_title(ui, id("contenu.titre"), [x, top], "Modules", theme.px(22.0), true);
    let mut y = top + size[1] + theme.space(space::S8);
    let link_style = theme.text(Text::Body, Face::Strong);
    if link(ui, id("contenu.confettis"), [x, y], "Lancer des confettis", link_style).clicked {
        let at = [x + theme.px(60.0), y];
        c.particles.burst_confetti(at, 40, &[]);
        c.particles.burst_sparkles(at, 16, p.accent_light());
        c.last = "Confettis !".into();
    }
    y += theme.px(18.0);
    let blocks = [
        Block::Heading { level: 3, text: "Un document".into() },
        Block::Paragraph(vec![Span::new("Des paragraphes en texte riche, avec des "), Span::new("liens").link(1), Span::new(" qui se cliquent.")]),
        Block::Item { spans: vec![Span::new("des puces,")], depth: 0 },
        Block::Item { spans: vec![Span::new("des retraits")], depth: 1 },
        Block::Separator,
        Block::Images { urls: GALLERY.iter().map(|u| u.to_string()).collect(), centered: false },
    ];
    let doc_area = Rect::new(x, y, col_w, area.y + area.h - y);
    ui.scene.push_clip(doc_area);
    let doc = document(ui, id("contenu.document"), [x, y], col_w, &blocks, remote);
    ui.scene.pop_clip();
    if doc.clicked_link == Some(1) {
        c.last = "Lien du document cliqué".into();
    }

    // 3. La 3D et la grille de pixels.
    let x = area.x + 2.0 * (col_w + gap);
    title(ui, x, top, "3D posée, éclairée");
    let time = ui.time();
    let key = (time * 30.0) as u32;
    let (skin, tile_texture) = (c.skin.get_or_insert_with(skin).clone(), c.tile_texture.get_or_insert_with(tile_texture).clone());
    if c.renders.as_ref().is_none_or(|r| r.0 != key) {
        let player = Mesh::player(false, false);
        let mut view = View3D::fit([64, 128], 34.0, [0.0, 16.0, 0.0]);
        view.yaw = (time * 0.6).sin() * 0.5;
        view.pitch = -0.12;
        let mut pose = Pose::new();
        pose.rotate("right_arm", [-PI * 0.85, 0.0, 0.25 + (time * 6.0).sin() * 0.25]);
        pose.rotate("head", [0.0, (time * 0.9).sin() * 0.4, 0.0]);
        pose.rotate("left_leg", [(time * 3.0).sin() * 0.3, 0.0, 0.0]);
        pose.rotate("right_leg", [-(time * 3.0).sin() * 0.3, 0.0, 0.0]);
        let uv = TileUv { face: [0.0, 0.0, 16.0, 16.0], side: [20.0, 8.0], bevel: Some([28.0, 8.0]) };
        let tile = rounded_tile(32.0, 8.0, 7.0, 2.0, 4, uv);
        let mut tile_view = View3D::fit_mesh([64, 64], &tile);
        tile_view.yaw = time * 0.8;
        tile_view.pitch = 0.3;
        let light = Lighting::gui();
        let a = render_posed(&player, &skin, &view, [64, 128], &pose, &light);
        let b = render_posed(&tile, &tile_texture, &tile_view, [64, 64], &Pose::new(), &light);
        if let (Some(a), Some(b)) = (a, b) {
            c.renders = Some((key, a, b));
        }
    }
    let y = top + theme.px(18.0);
    if let Some((_, player, tile)) = &c.renders {
        let h = (area.h * 0.45).max(60.0);
        ui.scene.push_image(ImageQuad::new(Rect::new(x, y, h / 2.0, h), player));
        ui.scene.push_image(ImageQuad::new(Rect::new(x + h / 2.0 + theme.space(space::S12), y + h / 4.0, h / 2.0, h / 2.0), tile));
    }
    let gy = y + (area.h * 0.45).max(60.0) + theme.space(space::S8);
    title(ui, x, gy, "Dessiner au pixel");
    let grid_rect = Rect::new(x, gy + theme.px(14.0), col_w, area.y + area.h - gy - theme.px(14.0));
    let r = pixel_grid(ui, id("contenu.grille"), grid_rect, GRID, &mut c.pixels, p.accent.to_argb(), true);
    if r.committed {
        c.last = "Grille enregistrée".into();
    }
    if !c.last.is_empty() {
        let style = theme.text(Text::Small, Face::Body);
        label::line(ui, Rect::new(x, area.y + area.h - theme.px(12.0), col_w, theme.px(12.0)), &c.last, style, p.text_secondary, Align::Right);
    }

    // Par-dessus tout : les particules, et la vignette des bords.
    c.particles.advance(ui.dt());
    c.particles.draw(ui.scene);
    ui.scene.push(Quad::new(area, Fill::vignette([area.w, area.h], theme.px(36.0), Color::argb(0x70000000))));
}

/// Un skin dessiné ici : peau, cheveux, chemise, pantalon.
fn skin() -> Image {
    texture(64, 64, |x, y| {
        let skin = [222, 170, 130, 255];
        let hair = [70, 45, 30, 255];
        let shirt = [60, 170, 200, 255];
        let pants = [50, 60, 140, 255];
        match (x, y) {
            (8..16, 8..16) => if y < 10 { hair } else { skin },
            (0..32, 0..16) => hair,
            (16..40, 16..32) => shirt,
            (40..56, 16..32) | (32..48, 48..64) => if y % 16 < 8 { shirt } else { skin },
            (0..16, 16..32) | (16..32, 48..64) => pants,
            _ => [0, 0, 0, 0],
        }
    })
}

/// La texture de la tuile : une face en dégradé, la tranche, le liseré.
fn tile_texture() -> Image {
    texture(32, 16, |x, y| match x {
        0..16 => [(110 + x * 6) as u8, (70 + y * 4) as u8, 230, 255],
        16..24 => [40, 30, 70, 255],
        _ => [230, 220, 255, 255],
    })
}

fn texture(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 4]) -> Image {
    let mut px = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            px.extend_from_slice(&f(x, y));
        }
    }
    Image::from_rgba(w, h, px).expect("texture de la page")
}
