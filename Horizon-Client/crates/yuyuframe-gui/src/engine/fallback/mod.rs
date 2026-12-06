//! Le moteur de repli : la scène dessinée avec les formes unies que le jeu sait dessiner (le
//! `DrawContext` d'Horizon, branché côté mod par le trait [`Canvas`]).
//!
//! Il sert quand aucune porte ne donne le GPU (accroche disparue sur ce build, sortie HDR, porte
//! qui ne s'ouvre plus) : le rendu est proche, pas identique. Coins arrondis en éventails de
//! triangles, contour par superposition, ombre en quelques couches translucides, dégradés réduits à
//! leur couleur moyenne (sauf un dégradé vertical sans coins, que le jeu sait faire), images en
//! couleur moyenne, verre opaque, découpes sans coins arrondis. Le texte est redessiné ligne par
//! ligne avec la police du jeu, à sa taille à elle : les lignes restent à leur place, les lettres
//! n'ont ni notre police ni notre taille.
//!
//! Une primitive nouvelle a ici son pendant (un fichier par primitive quand il y a de quoi : le
//! quad est dans `quad.rs`).

mod canvas;
mod path;
mod quad;

pub use canvas::Canvas;

use crate::geometry::Rect;
use crate::scene::{Composed, LayerStack, Primitive, Scene, TextRun};
use crate::text::TextAlign;
use quad::paint_quad;

/// Dessine toute la scène. Rend le nombre de formes envoyées au jeu.
///
/// Ce que le repli ne sait pas faire : les images deviennent leur couleur moyenne (sauf si le
/// `Canvas` sait les dessiner), le verre un panneau opaque ([`crate::Glass::opaque`]), une découpe
/// arrondie une découpe rectangulaire.
pub fn paint(scene: &Scene, canvas: &mut dyn Canvas) -> usize {
    let mut counter = Counting { inner: canvas, shapes: 0 };
    let mut clips: Vec<Rect> = Vec::new();
    let mut layers = LayerStack::new();
    for item in scene.items() {
        let layer = layers.current();
        match item {
            Primitive::Quad(quad) => paint_quad(&layer.quad(quad), &mut counter),
            Primitive::Text(run) => paint_text(run, &layer, &mut counter),
            Primitive::Image(image) => {
                let image = layer.image(image);
                let r = image.rect;
                counter.shapes += 1;
                if !counter.inner.image([r.x, r.y, r.w, r.h], &image.image, image.tint.to_argb()) {
                    counter.shapes -= 1;
                    paint_quad(&image.placeholder(), &mut counter);
                }
            }
            Primitive::Glass(glass) => paint_quad(&layer.glass(glass).opaque(), &mut counter),
            Primitive::ClipPush(clip) => {
                let clip = layer.clip(clip);
                let rect = clips.last().map_or(clip.rect, |outer| outer.intersect(&clip.rect));
                clips.push(rect);
                counter.inner.push_clip([rect.x, rect.y, rect.w, rect.h]);
            }
            Primitive::ClipPop => {
                if clips.pop().is_some() {
                    counter.inner.pop_clip();
                }
            }
            // Le repli dessine dans l'ordre poussé : un calque qui suit sa règle (fond, image,
            // texte) se dessine pareil. Son opacité et sa transformation s'appliquent comme sur le
            // GPU, sauf à la taille des lettres (la police du jeu a la sienne).
            Primitive::LayerPush(style) => layers.push(style),
            // Le repli n'a pas de flou : le monde se dessine comme le reste.
            Primitive::WorldEnd => {}
            Primitive::Path(run) => path::paint_path(run, &layer, &mut counter),
            Primitive::LayerPop => layers.pop(),
        }
    }
    // Une découpe laissée ouverte ne doit pas couper ce que le jeu dessine ensuite.
    for _ in clips {
        counter.inner.pop_clip();
    }
    counter.shapes
}

fn paint_text(run: &TextRun, layer: &Composed, canvas: &mut Counting<'_>) {
    let argb = layer.color(run.color).to_argb();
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
        let at = layer.transform.point([run.at[0] + x, run.at[1] + y]);
        canvas.inner.text(text, [at[0].round(), at[1].round()], argb);
    }
}

/// Compte les formes envoyées au jeu.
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::paint::{Color, Fill, Shadow};
    use crate::scene::Quad;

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
    fn un_calque_decale_zoome_et_estompe_aussi_le_repli() {
        let mut scene = Scene::new([320.0, 240.0]);
        scene.push_layer_styled(crate::scene::LayerStyle::new().opacity(0.5).zoom(2.0, [0.0, 0.0], [5.0, 0.0]));
        scene.push(Quad::new(Rect::new(1.0, 2.0, 30.0, 10.0), Fill::Solid(Color::argb(0xFF112233))));
        scene.pop_layer();
        scene.push(Quad::new(Rect::new(1.0, 2.0, 30.0, 10.0), Fill::Solid(Color::argb(0xFF112233))));
        let mut canvas = Recorder::default();
        paint(&scene, &mut canvas);
        assert_eq!(canvas.fills, [([7.0, 4.0, 60.0, 20.0], 0x80112233), ([1.0, 2.0, 30.0, 10.0], 0xFF112233)]);
    }

    #[test]
    fn la_vignette_du_repli_laisse_le_centre_libre() {
        let mut canvas = Recorder::default();
        let fill = Fill::vignette([320.0, 240.0], 40.0, Color::argb(0xFF000000));
        paint(&scene(Quad::new(Rect::new(0.0, 0.0, 320.0, 240.0), fill)), &mut canvas);
        assert!(!canvas.fills.is_empty());
        for (rect, _) in &canvas.fills {
            let inside = rect[0] >= 40.0 && rect[1] >= 40.0 && rect[0] + rect[2] <= 280.0 && rect[1] + rect[3] <= 200.0;
            assert!(!inside, "aucune bande au milieu : {rect:?}");
        }
        // La bande collée au bord est la plus sombre.
        let outer = canvas.fills.iter().find(|(r, _)| r[1] == 0.0).map(|(_, c)| c >> 24).unwrap();
        assert!(canvas.fills.iter().all(|(_, c)| c >> 24 <= outer));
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
