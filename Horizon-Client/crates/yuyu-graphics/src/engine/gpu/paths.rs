//! Les chemins du moteur GPU : chaque chemin est rendu en masque par `zeno` à la taille exacte de
//! la cible (avec son zoom de calque), changé en image blanche, et gardé tant qu'il sert ; le
//! moteur le dessine comme une image teintée de la couleur du chemin.
//!
//! La clé tient compte de la position au quart de pixel près : un chemin qui glisse se rend à
//! quelques positions, pas à chaque image.

use std::collections::HashMap;
use std::hash::{Hash, Hasher};

use swash::zeno::{self, Command, Mask, Stroke, Style, Vector};

use crate::geometry::Rect;
use crate::image::Image;
use crate::scene::{Cap, Composed, Join, PathCmd, PathRun, PathStyle};

/// Une entrée non demandée pendant ce nombre d'images est oubliée.
const KEEP_FRAMES: u64 = 120;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Key {
    path: u64,
    style: u64,
    scale: u32,
    frac: [u8; 2],
}

struct Entry {
    image: Image,
    /// Le coin de l'image, en pixels de la cible, depuis le pixel entier du point d'ancrage.
    placement: [i32; 2],
    used: u64,
}

#[derive(Default)]
pub struct PathCache {
    entries: HashMap<Key, Entry>,
    frame: u64,
}

fn style_hash(style: &PathStyle) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    match style {
        PathStyle::Fill { even_odd } => (0u8, *even_odd).hash(&mut h),
        PathStyle::Stroke { width, cap, join, dash } => {
            (1u8, width.to_bits(), cap, join).hash(&mut h);
            if let Some((d, o)) = dash {
                d.iter().map(|v| v.to_bits()).collect::<Vec<_>>().hash(&mut h);
                o.to_bits().hash(&mut h);
            }
        }
    }
    h.finish()
}

impl PathCache {
    pub fn begin_frame(&mut self) {
        self.frame += 1;
        let frame = self.frame;
        self.entries.retain(|_, e| frame - e.used <= KEEP_FRAMES);
    }

    /// L'image du chemin et son rectangle, en pixels d'interface (`scale` : pixels de la cible
    /// par pixel d'interface).
    pub fn get(&mut self, run: &PathRun, composed: &Composed, scale: f32) -> Option<(Image, Rect)> {
        let t = composed.transform;
        let total = t.scale * scale;
        if total.is_nan() || total <= 0.0 {
            return None;
        }
        // Le point d'ancrage en pixels de la cible : sa partie entière place l'image, sa partie
        // fractionnaire (au quart) fait partie de la clé.
        let anchor = t.point(run.at).map(|v| v * scale);
        let base = anchor.map(f32::floor);
        let frac = [((anchor[0] - base[0]) * 4.0).round().min(3.0) as u8, ((anchor[1] - base[1]) * 4.0).round().min(3.0) as u8];
        let key = Key { path: run.path.id(), style: style_hash(&run.style), scale: total.to_bits(), frac };
        let frame = self.frame;
        if let Some(e) = self.entries.get_mut(&key) {
            e.used = frame;
            return Some((e.image.clone(), rect(base, e.placement, e.image.size(), scale)));
        }
        let shift = [frac[0] as f32 / 4.0, frac[1] as f32 / 4.0];
        let at = |p: [f32; 2]| Vector::new(p[0] * total + shift[0], p[1] * total + shift[1]);
        let commands: Vec<Command> = run
            .path
            .commands()
            .iter()
            .map(|c| match *c {
                PathCmd::Move(p) => Command::MoveTo(at(p)),
                PathCmd::Line(p) => Command::LineTo(at(p)),
                PathCmd::Quad(c, p) => Command::QuadTo(at(c), at(p)),
                PathCmd::Cubic(c1, c2, p) => Command::CurveTo(at(c1), at(c2), at(p)),
                PathCmd::Close => Command::Close,
            })
            .collect();
        let dashes: Vec<f32>;
        let style: Style = match &run.style {
            PathStyle::Fill { even_odd } => Style::Fill(if *even_odd { zeno::Fill::EvenOdd } else { zeno::Fill::NonZero }),
            PathStyle::Stroke { width, cap, join, dash } => {
                let mut stroke = Stroke::new(width * total);
                stroke.cap(match cap {
                    Cap::Butt => zeno::Cap::Butt,
                    Cap::Square => zeno::Cap::Square,
                    Cap::Round => zeno::Cap::Round,
                });
                stroke.join(match join {
                    Join::Miter => zeno::Join::Miter,
                    Join::Bevel => zeno::Join::Bevel,
                    Join::Round => zeno::Join::Round,
                });
                if let Some((d, offset)) = dash {
                    dashes = d.iter().map(|v| v * total).collect();
                    stroke.dash(&dashes, offset * total);
                }
                Style::Stroke(stroke)
            }
        };
        let (mask, placement) = Mask::new(commands.as_slice()).style(style).render();
        if placement.width == 0 || placement.height == 0 || placement.width.max(placement.height) > crate::image::MAX_SIDE {
            return None;
        }
        // Blanc, alpha prémultiplié : la teinte de l'image donne la couleur.
        let rgba: Vec<u8> = mask.iter().flat_map(|&a| [a, a, a, a]).collect();
        let image = Image::from_premultiplied_rgba(placement.width, placement.height, rgba).ok()?;
        let entry = Entry { image: image.clone(), placement: [placement.left, placement.top], used: frame };
        let r = rect(base, entry.placement, image.size(), scale);
        self.entries.insert(key, entry);
        Some((image, r))
    }
}

fn rect(base: [f32; 2], placement: [i32; 2], size: [u32; 2], scale: f32) -> Rect {
    Rect::new((base[0] + placement[0] as f32) / scale, (base[1] + placement[1] as f32) / scale, size[0] as f32 / scale, size[1] as f32 / scale)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::paint::Color;
    use crate::scene::Path;

    #[test]
    #[ignore = "mesure"]
    fn mesure_du_rendu_des_chemins() {
        let star: Vec<[f32; 2]> = (0..10)
            .map(|i| {
                let a = i as f32 * std::f32::consts::PI / 5.0;
                let r = if i % 2 == 0 { 60.0 } else { 25.0 };
                [60.0 + r * a.cos(), 60.0 + r * a.sin()]
            })
            .collect();
        let cases = [
            ("étoile pleine 120 px", Arc::new(Path::polygon(&star)), PathStyle::fill()),
            ("cercle tracé 120 px", Arc::new(Path::new().arc([60.0, 60.0], 58.0, 0.0, std::f32::consts::TAU)), PathStyle::stroke(3.0).round()),
            ("courbe en pointillés", Arc::new(Path::new().move_to([0.0, 60.0]).cubic_to([40.0, -20.0], [80.0, 140.0], [120.0, 60.0])), PathStyle::stroke(2.0).dashed(&[6.0, 4.0], 0.0)),
        ];
        let mut cache = PathCache::default();
        for (name, path, style) in cases {
            let run = PathRun { path, at: [0.0, 0.0], style, color: Color::argb(0xFFFFFFFF) };
            let started = std::time::Instant::now();
            for i in 0..50 {
                // Une position fractionnaire différente à chaque fois : jamais servi par la mémoire.
                let shifted = PathRun { at: [i as f32 * 0.25, 0.0], ..run.clone() };
                cache.get(&shifted, &Composed::NONE, 2.0 + i as f32 * 0.01);
            }
            let cold = started.elapsed().as_secs_f64() * 1000.0 / 50.0;
            let started = std::time::Instant::now();
            for _ in 0..1000 {
                cache.get(&run, &Composed::NONE, 2.0);
            }
            let warm = started.elapsed().as_secs_f64() * 1000.0 / 1000.0;
            eprintln!("{name} (×2) : {cold:.3} ms à rendre, {warm:.4} ms depuis la mémoire");
        }
    }
}
