//! Le moteur de repli : la scène dessinée avec les formes unies que le jeu sait dessiner (le
//! `DrawContext` d'Horizon, branché côté mod par le trait [`Canvas`]).
//!
//! Il sert quand aucune porte ne donne le GPU (accroche disparue sur ce build, sortie HDR, porte
//! qui ne s'ouvre plus) : le rendu est proche, pas identique. Coins arrondis en éventails de
//! triangles, contour par superposition, ombre en quelques couches translucides, dégradés réduits à
//! leur couleur moyenne (sauf un dégradé vertical sans coins, que le jeu sait faire), images en
//! couleur moyenne, verre opaque, découpes sans coins arrondis. Le texte est
//! redessiné ligne par ligne avec la police du jeu, à sa taille à elle : les lignes restent à leur
//! place, les lettres n'ont ni notre police ni notre taille.

use crate::image::Image;
use crate::scene::{Fill, Primitive, Quad, Rect, Scene};
use crate::text::{TextAlign, TextRun};

/// Ce que le jeu sait dessiner, en pixels d'interface. Côté mod, c'est le `DrawContext`.
pub trait Canvas {
    fn fill(&mut self, rect: [f32; 4], argb: u32);
    /// Un quadrilatère quelconque, coins dans l'ordre ; un triangle répète son dernier coin.
    fn quad(&mut self, points: [[f32; 2]; 4], argb: u32);
    /// Un dégradé vertical, de `top` en haut à `bottom` en bas.
    fn fill_gradient(&mut self, rect: [f32; 4], top: u32, bottom: u32);
    /// Une ligne de texte avec la police du jeu, coin haut-gauche en `at`.
    fn text(&mut self, text: &str, at: [f32; 2], argb: u32) {
        let _ = (text, at, argb);
    }
    /// La largeur d'une ligne avec la police du jeu.
    fn text_width(&mut self, text: &str) -> f32 {
        text.chars().count() as f32 * 6.0
    }
    /// La hauteur des lettres de la police du jeu.
    fn text_height(&self) -> f32 {
        8.0
    }
    /// Découpe ce qui suit à `rect` (déjà intersecté avec la découpe en cours).
    fn push_clip(&mut self, rect: [f32; 4]) {
        let _ = rect;
    }
    fn pop_clip(&mut self) {}
    /// Une image, si le jeu sait la dessiner ; faux sinon (sa couleur moyenne est dessinée à sa
    /// place).
    fn image(&mut self, rect: [f32; 4], image: &Image, tint: u32) -> bool {
        let _ = (rect, image, tint);
        false
    }
}

/// Dessine toute la scène. Rend le nombre de formes envoyées au jeu.
///
/// Ce que le repli ne sait pas faire : les images deviennent leur couleur moyenne (sauf si le
/// `Canvas` sait les dessiner), le verre un panneau opaque ([`crate::Glass::opaque`]), une découpe
/// arrondie une découpe rectangulaire.
pub fn paint(scene: &Scene, canvas: &mut dyn Canvas) -> usize {
    let mut counter = Counting { inner: canvas, shapes: 0 };
    let mut clips: Vec<Rect> = Vec::new();
    for item in scene.items() {
        match item {
            Primitive::Quad(quad) => paint_quad(quad, &mut counter),
            Primitive::Text(run) => paint_text(run, &mut counter),
            Primitive::Image(image) => {
                let r = image.rect;
                counter.shapes += 1;
                if !counter.inner.image([r.x, r.y, r.w, r.h], &image.image, image.tint.to_argb()) {
                    counter.shapes -= 1;
                    paint_quad(&image.placeholder(), &mut counter);
                }
            }
            Primitive::Glass(glass) => paint_quad(&glass.opaque(), &mut counter),
            Primitive::ClipPush(clip) => {
                let rect = clips.last().map_or(clip.rect, |outer| outer.intersect(&clip.rect));
                clips.push(rect);
                counter.inner.push_clip([rect.x, rect.y, rect.w, rect.h]);
            }
            Primitive::ClipPop => {
                if clips.pop().is_some() {
                    counter.inner.pop_clip();
                }
            }
        }
    }
    // Une découpe laissée ouverte ne doit pas couper ce que le jeu dessine ensuite.
    for _ in clips {
        counter.inner.pop_clip();
    }
    counter.shapes
}

fn paint_text(run: &TextRun, canvas: &mut Counting<'_>) {
    let argb = run.color.to_argb();
    let glyph_height = canvas.inner.text_height();
    for line in &run.layout.lines {
        let text = line.text.trim_end();
        if text.is_empty() {
            continue;
        }
        // Les lignes gardent leur place ; dans la ligne, la police du jeu n'a pas notre largeur,
        // donc l'alignement est refait avec sa largeur à elle.
        let width = canvas.inner.text_width(text);
        let box_width = run.layout.size[0];
        let x = match run.layout.style.align {
            TextAlign::Left => line.x,
            TextAlign::Center => (box_width - width) / 2.0,
            TextAlign::Right => box_width - width,
        };
        let y = line.top + (line.height - glyph_height) / 2.0;
        canvas.shapes += 1;
        canvas.inner.text(text, [(run.at[0] + x).round(), (run.at[1] + y).round()], argb);
    }
}

struct Counting<'a> {
    inner: &'a mut dyn Canvas,
    shapes: usize,
}

impl Canvas for Counting<'_> {
    fn fill(&mut self, rect: [f32; 4], argb: u32) {
        self.shapes += 1;
        self.inner.fill(rect, argb);
    }
    fn quad(&mut self, points: [[f32; 2]; 4], argb: u32) {
        self.shapes += 1;
        self.inner.quad(points, argb);
    }
    fn fill_gradient(&mut self, rect: [f32; 4], top: u32, bottom: u32) {
        self.shapes += 1;
        self.inner.fill_gradient(rect, top, bottom);
    }
}

fn paint_quad(quad: &Quad, canvas: &mut dyn Canvas) {
    let radii = quad.clamped_radii();
    if let Some(shadow) = quad.shadow.filter(|s| s.color.a > 0.0) {
        // Trois couches qui s'élargissent et s'effacent : assez pour lire une ombre.
        const LAYERS: usize = 3;
        for i in 0..LAYERS {
            let t = (i + 1) as f32 / LAYERS as f32;
            let grow = shadow.spread + shadow.blur * 0.5 * t;
            let rect = Rect::new(
                quad.rect.x + shadow.offset[0] - grow,
                quad.rect.y + shadow.offset[1] - grow,
                quad.rect.w + grow * 2.0,
                quad.rect.h + grow * 2.0,
            );
            let color = shadow.color.with_alpha(shadow.color.a / LAYERS as f32 * (1.0 - t * 0.5));
            rounded(canvas, rect, radii.map(|r| r + grow), color.to_argb());
        }
    }
    match &quad.border {
        Some(border) if border.width > 0.0 && border.color.a > 0.0 => {
            rounded(canvas, quad.rect, radii, border.color.to_argb());
            let w = border.width.min(quad.rect.w / 2.0).min(quad.rect.h / 2.0);
            let inner = Rect::new(quad.rect.x + w, quad.rect.y + w, quad.rect.w - 2.0 * w, quad.rect.h - 2.0 * w);
            fill(canvas, &quad.fill, inner, radii.map(|r| (r - w).max(0.0)));
        }
        _ => fill(canvas, &quad.fill, quad.rect, radii),
    }
}

fn fill(canvas: &mut dyn Canvas, fill: &Fill, rect: Rect, radii: [f32; 4]) {
    if rect.w <= 0.0 || rect.h <= 0.0 {
        return;
    }
    // Le seul dégradé que le jeu dessine : vertical, sur un rectangle à angles droits.
    if let Fill::Linear { angle, .. } = fill {
        let vertical = (angle - std::f32::consts::FRAC_PI_2).abs() < 0.01;
        if vertical && radii.iter().all(|r| *r == 0.0) {
            let stops = fill.stops();
            if let (Some((_, top)), Some((_, bottom))) = (stops.first(), stops.last()) {
                canvas.fill_gradient([rect.x, rect.y, rect.w, rect.h], top.to_argb(), bottom.to_argb());
                return;
            }
        }
    }
    let color = fill.average();
    if color.a > 0.0 {
        rounded(canvas, rect, radii, color.to_argb());
    }
}

/// Un rectangle arrondi plein : une croix de trois rectangles et un éventail par coin.
fn rounded(canvas: &mut dyn Canvas, rect: Rect, radii: [f32; 4], argb: u32) {
    let max = (rect.w.min(rect.h) / 2.0).max(0.0);
    let [tl, tr, br, bl] = radii.map(|r| r.clamp(0.0, max));
    if tl == 0.0 && tr == 0.0 && br == 0.0 && bl == 0.0 {
        canvas.fill([rect.x, rect.y, rect.w, rect.h], argb);
        return;
    }
    let (x0, y0, x1, y1) = (rect.x, rect.y, rect.x + rect.w, rect.y + rect.h);
    // Bande du milieu, de haut en bas, entre les coins de gauche et de droite.
    let left = tl.max(bl);
    let right = tr.max(br);
    canvas.fill([x0 + left, y0, rect.w - left - right, rect.h], argb);
    // Colonnes de gauche et de droite, entre leurs deux coins.
    canvas.fill([x0, y0 + tl, left, rect.h - tl - bl], argb);
    canvas.fill([x1 - right, y0 + tr, right, rect.h - tr - br], argb);
    // Ce que les coins de taille différente laissent dans les colonnes.
    if tl < left {
        canvas.fill([x0 + tl, y0, left - tl, tl], argb);
    }
    if bl < left {
        canvas.fill([x0 + bl, y1 - bl, left - bl, bl], argb);
    }
    if tr < right {
        canvas.fill([x1 - right, y0, right - tr, tr], argb);
    }
    if br < right {
        canvas.fill([x1 - right, y1 - br, right - br, br], argb);
    }
    corner(canvas, [x0 + tl, y0 + tl], tl, std::f32::consts::PI, argb);
    corner(canvas, [x1 - tr, y0 + tr], tr, std::f32::consts::FRAC_PI_2 * 3.0, argb);
    corner(canvas, [x1 - br, y1 - br], br, 0.0, argb);
    corner(canvas, [x0 + bl, y1 - bl], bl, std::f32::consts::FRAC_PI_2, argb);
}

/// Un quart de disque de centre `c`, de l'angle `from` à `from + π/2` (y vers le bas).
fn corner(canvas: &mut dyn Canvas, c: [f32; 2], r: f32, from: f32, argb: u32) {
    if r <= 0.0 {
        return;
    }
    // Assez de segments pour que l'arrondi ne se voie pas en facettes, sans exploser le nombre
    // de formes : 2 pour un petit coin, 12 au plus.
    let segments = ((r / 1.5).ceil() as usize).clamp(2, 12);
    let step = std::f32::consts::FRAC_PI_2 / segments as f32;
    let point = |a: f32| [c[0] + r * a.cos(), c[1] + r * a.sin()];
    // Deux segments par quadrilatère : un éventail de quadrilatères plutôt que de triangles.
    let mut i = 0;
    while i < segments {
        let a0 = point(from + step * i as f32);
        let a1 = point(from + step * (i + 1) as f32);
        let a2 = point(from + step * (i + 2).min(segments) as f32);
        canvas.quad([c, a0, a1, a2], argb);
        i += 2;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::{Color, Shadow};

    #[derive(Default)]
    struct Recorder {
        fills: Vec<([f32; 4], u32)>,
        quads: usize,
        gradients: usize,
    }

    impl Canvas for Recorder {
        fn fill(&mut self, rect: [f32; 4], argb: u32) {
            self.fills.push((rect, argb));
        }
        fn quad(&mut self, _: [[f32; 2]; 4], _: u32) {
            self.quads += 1;
        }
        fn fill_gradient(&mut self, _: [f32; 4], _: u32, _: u32) {
            self.gradients += 1;
        }
    }

    fn scene(quad: Quad) -> Scene {
        let mut scene = Scene::new([320.0, 240.0]);
        scene.push(quad);
        scene
    }

    #[test]
    fn un_rectangle_droit_est_un_seul_fill() {
        let mut canvas = Recorder::default();
        let n = paint(&scene(Quad::new(Rect::new(1.0, 2.0, 30.0, 10.0), Fill::Solid(Color::argb(0xFF112233)))), &mut canvas);
        assert_eq!(n, 1);
        assert_eq!(canvas.fills, [([1.0, 2.0, 30.0, 10.0], 0xFF112233)]);
    }

    #[test]
    fn les_coins_arrondis_ne_debordent_pas() {
        let mut canvas = Recorder::default();
        paint(&scene(Quad::new(Rect::new(10.0, 10.0, 40.0, 20.0), Fill::Solid(Color::argb(0xFFFFFFFF))).radius(6.0)), &mut canvas);
        assert!(canvas.quads >= 4, "un éventail par coin");
        for (rect, _) in &canvas.fills {
            assert!(rect[0] >= 10.0 && rect[1] >= 10.0 && rect[0] + rect[2] <= 50.0 + 1e-4 && rect[1] + rect[3] <= 30.0 + 1e-4, "{rect:?}");
            assert!(rect[2] >= 0.0 && rect[3] >= 0.0, "{rect:?}");
        }
    }

    #[test]
    fn degrade_vertical_sans_coins_par_le_jeu() {
        let mut canvas = Recorder::default();
        let fill = Fill::Linear { angle: std::f32::consts::FRAC_PI_2, stops: vec![(0.0, Color::argb(0xFF000000)), (1.0, Color::argb(0xFFFFFFFF))] };
        paint(&scene(Quad::new(Rect::new(0.0, 0.0, 10.0, 10.0), fill)), &mut canvas);
        assert_eq!(canvas.gradients, 1);
    }

    #[test]
    fn ombre_contour_et_fond_dans_l_ordre() {
        let mut canvas = Recorder::default();
        let quad = Quad::new(Rect::new(0.0, 0.0, 20.0, 20.0), Fill::Solid(Color::argb(0xFF0000FF)))
            .border(2.0, Color::argb(0xFFFF0000))
            .shadow(Shadow { offset: [0.0, 2.0], blur: 6.0, spread: 0.0, color: Color::argb(0x80000000) });
        paint(&scene(quad), &mut canvas);
        let colors: Vec<u32> = canvas.fills.iter().map(|(_, c)| *c).collect();
        let border = colors.iter().position(|c| *c == 0xFFFF0000).unwrap();
        let body = colors.iter().position(|c| *c == 0xFF0000FF).unwrap();
        assert!(border < body && border > 0, "ombre, puis contour, puis fond : {colors:x?}");
    }
}
