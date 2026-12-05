//! Les icônes de l'interface, tracées en traits par le shader des quads (`Quad::segment`,
//! `Quad::ring`) : nettes à toute taille, animables, sans image ni atlas. Une icône, jamais une
//! lettre (« x », « < ») : une lettre a la graisse et la ligne de base du texte.

use std::f32::consts::PI;

use yuyu_graphics::{Color, Fill, Quad, Rect, Scene};

/// Une icône.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    Close,
    Back,
    ChevronLeft,
    ChevronRight,
    ChevronUp,
    ChevronDown,
    Check,
    Plus,
    Minus,
    Search,
    Menu,
    More,
    Info,
}

/// Dessine `icon` centrée dans `rect` (un carré de préférence), traits de `stroke` pixels.
pub fn draw(scene: &mut Scene, icon: Icon, rect: Rect, color: Color, stroke: f32) {
    let s = rect.w.min(rect.h);
    let c = [rect.x + rect.w / 2.0, rect.y + rect.h / 2.0];
    // Les points en fractions du carré, depuis son centre (-0,5 à 0,5).
    let at = |x: f32, y: f32| [c[0] + x * s, c[1] + y * s];
    let mut segments: Vec<([f32; 2], [f32; 2])> = Vec::new();
    let mut line = |a: [f32; 2], b: [f32; 2]| segments.push((a, b));
    match icon {
        Icon::Close => {
            line(at(-0.28, -0.28), at(0.28, 0.28));
            line(at(0.28, -0.28), at(-0.28, 0.28));
        }
        Icon::Back => {
            line(at(-0.3, 0.0), at(0.3, 0.0));
            line(at(-0.3, 0.0), at(-0.05, -0.25));
            line(at(-0.3, 0.0), at(-0.05, 0.25));
        }
        Icon::ChevronLeft => {
            line(at(0.1, -0.25), at(-0.15, 0.0));
            line(at(-0.15, 0.0), at(0.1, 0.25));
        }
        Icon::ChevronRight => {
            line(at(-0.1, -0.25), at(0.15, 0.0));
            line(at(0.15, 0.0), at(-0.1, 0.25));
        }
        Icon::ChevronUp => {
            line(at(-0.25, 0.1), at(0.0, -0.15));
            line(at(0.0, -0.15), at(0.25, 0.1));
        }
        Icon::ChevronDown => {
            line(at(-0.25, -0.1), at(0.0, 0.15));
            line(at(0.0, 0.15), at(0.25, -0.1));
        }
        Icon::Check => {
            line(at(-0.28, 0.02), at(-0.08, 0.22));
            line(at(-0.08, 0.22), at(0.3, -0.2));
        }
        Icon::Plus => {
            line(at(-0.28, 0.0), at(0.28, 0.0));
            line(at(0.0, -0.28), at(0.0, 0.28));
        }
        Icon::Minus => line(at(-0.28, 0.0), at(0.28, 0.0)),
        Icon::Search => {
            let r = 0.22 * s;
            let o = at(-0.07, -0.07);
            scene.push(Quad::ring(o, r, stroke, Fill::Solid(color)));
            let d = (r - stroke * 0.5) / 2f32.sqrt();
            scene.push(Quad::segment([o[0] + d, o[1] + d], at(0.3, 0.3), stroke, Fill::Solid(color)));
        }
        Icon::Menu => {
            for y in [-0.22, 0.0, 0.22] {
                line(at(-0.28, y), at(0.28, y));
            }
        }
        Icon::More => {
            for x in [-0.25, 0.0, 0.25] {
                let p = at(x, 0.0);
                let r = stroke * 0.85;
                scene.push(Quad::new(Rect::new(p[0] - r, p[1] - r, 2.0 * r, 2.0 * r), Fill::Solid(color)).radius(r));
            }
        }
        Icon::Info => {
            scene.push(Quad::arc(c, 0.4 * s, stroke, -PI / 2.0, 2.0 * PI, Fill::Solid(color)));
            line(at(0.0, -0.02), at(0.0, 0.2));
            let p = at(0.0, -0.18);
            let r = stroke * 0.7;
            scene.push(Quad::new(Rect::new(p[0] - r, p[1] - r, 2.0 * r, 2.0 * r), Fill::Solid(color)).radius(r));
        }
    }
    for (a, b) in segments {
        scene.push(Quad::segment(a, b, stroke, Fill::Solid(color)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chaque_icone_trace_quelque_chose_dans_son_carre() {
        for icon in [Icon::Close, Icon::Back, Icon::ChevronLeft, Icon::ChevronRight, Icon::ChevronUp, Icon::ChevronDown, Icon::Check, Icon::Plus, Icon::Minus, Icon::Search, Icon::Menu, Icon::More, Icon::Info] {
            let mut scene = Scene::new([100.0, 100.0]);
            let rect = Rect::new(10.0, 10.0, 20.0, 20.0);
            draw(&mut scene, icon, rect, Color::argb(0xFFFFFFFF), 1.5);
            assert!(!scene.is_empty(), "{icon:?}");
            for item in scene.items() {
                if let yuyu_graphics::scene::Primitive::Quad(q) = item {
                    assert!(q.rect.x >= 8.0 && q.rect.y >= 8.0 && q.rect.x + q.rect.w <= 32.0 && q.rect.y + q.rect.h <= 32.0, "{icon:?} déborde : {:?}", q.rect);
                }
            }
        }
    }
}
