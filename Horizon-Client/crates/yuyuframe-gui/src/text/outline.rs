//! Le contour des lettres d'un texte, en chemin : de quoi tracer un titre « doublé »
//! ([`crate::Scene::push_text_outlined`]) ou le remplir autrement.

use cosmic_text::Font;
use swash::scale::ScaleContext;
use swash::zeno::{Command, PathData};

use super::fonts::fonts;
use super::TextLayout;
use crate::scene::Path;

/// Le contour de toutes les lettres de `layout`, en pixels d'interface depuis le coin du texte.
/// Vide pour une police en image, qui n'a pas de contour.
pub fn outline(layout: &TextLayout) -> Path {
    let mut path = Path::new();
    if layout.bitmap.is_some() {
        return path;
    }
    let mut context = ScaleContext::new();
    let mut fonts = fonts();
    for placed in &layout.glyphs {
        let g = &placed.glyph;
        let Some(font) = fonts.system.get_font(g.font_id, g.font_weight) else { continue };
        let Some(glyph) = glyph_outline(&font, &mut context, g.glyph_id, g.font_size, g.font_weight.0) else { continue };
        // Le contour est en pixels, y vers le haut depuis la ligne de base.
        let (ox, oy) = (g.x + g.x_offset, placed.baseline - g.y_offset);
        let at = |p: swash::zeno::Point| [ox + p.x, oy - p.y];
        for cmd in glyph.path().commands() {
            path = match cmd {
                Command::MoveTo(p) => path.move_to(at(p)),
                Command::LineTo(p) => path.line_to(at(p)),
                Command::QuadTo(c, p) => path.quad_to(at(c), at(p)),
                Command::CurveTo(c1, c2, p) => path.cubic_to(at(c1), at(c2), at(p)),
                Command::Close => path.close(),
            };
        }
    }
    path
}

fn glyph_outline(font: &Font, context: &mut ScaleContext, id: u16, size: f32, weight: u16) -> Option<swash::scale::outline::Outline> {
    let swash_font = font.as_swash();
    let wght = swash::Tag::from_be_bytes(*b"wght");
    let axis = swash_font.variations().find_by_tag(wght);
    let mut builder = context.builder(swash_font).size(size).hint(false);
    if let Some(axis) = axis {
        builder = builder.normalized_coords(swash_font.variations().normalized_coords([(wght, f32::from(weight).clamp(axis.min_value(), axis.max_value()))]));
    }
    builder.build().scale_outline(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::{layout, Face, TextStyle};

    #[test]
    fn le_contour_d_un_titre_couvre_ses_lettres() {
        let laid = layout("YUYU", &TextStyle::new(20.0, Face::Display), None);
        let path = outline(&laid);
        assert!(path.commands().len() > 8);
        let b = path.bounds();
        assert!(b.x >= -1.0 && b.w > laid.size[0] * 0.8 && b.w <= laid.size[0] + 1.0, "{b:?} pour {:?}", laid.size);
        assert!(b.y > 0.0 && b.y + b.h <= laid.size[1], "{b:?}");
    }
}
