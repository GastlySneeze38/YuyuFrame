//! Une grille où l'on dessine au pixel (`UiPixelGrid` du client Java, l'éditeur du réticule) : le
//! bouton principal tenu peint, le secondaire tenu efface. Elle modifie **en place** le tableau
//! qu'on lui donne (`size × size` couleurs ARGB, 0 = case vide, ligne 0 en haut) et ne garde
//! aucune copie. Un trait rapide ne saute pas de cases : elles sont reliées en ligne droite.

use crate::ui::context::{Id, Ui};
use crate::ui::input::Button;
use crate::ui::theme::Radius;
use crate::ui::widgets::fade;
use crate::{Color, Fill, Quad, Rect};

/// Ce qui est arrivé à la grille pendant l'image.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PixelGridResponse {
    /// Une case au moins a changé (pour redessiner un aperçu).
    pub changed: bool,
    /// Un trait vient de finir (bouton relâché) après avoir changé quelque chose : le moment
    /// d'enregistrer, une fois par trait et pas une fois par case.
    pub committed: bool,
}

#[derive(Default)]
struct GridMemory {
    /// Le bouton du trait en cours : peindre (principal) ou effacer (secondaire).
    stroke: Option<Button>,
    last: Option<(i32, i32)>,
    dirty: bool,
}

/// La grille dans `rect` : un carré de cases entières, centré. `paint` : la couleur du pinceau
/// (ARGB) ; `enabled` faux : estompée et inerte.
pub fn pixel_grid(ui: &mut Ui<'_>, id: Id, rect: Rect, size: usize, pixels: &mut [u32], paint: u32, enabled: bool) -> PixelGridResponse {
    let theme = ui.theme;
    let p = theme.palette;
    let mut out = PixelGridResponse::default();
    if size == 0 || pixels.len() < size * size {
        return out;
    }
    let margin = theme.space(10.0);
    let cell = (((rect.w.min(rect.h) - 2.0 * margin) / size as f32).floor()).max(1.0);
    let side = cell * size as f32;
    let left = (rect.x + (rect.w - side) / 2.0).round();
    let top = (rect.y + (rect.h - side) / 2.0).round();
    let grid = Rect::new(left, top, side, side);
    let r = ui.interact_with(id, grid, enabled);
    let cell_at = |at: [f32; 2]| ((((at[0] - left) / cell).floor()) as i32, (((at[1] - top) / cell).floor()) as i32);
    let inside = |c: (i32, i32)| c.0 >= 0 && c.1 >= 0 && (c.0 as usize) < size && (c.1 as usize) < size;
    let pointer = ui.input.pointer;
    let hovered_cell = pointer.map(cell_at).filter(|c| r.hovered && inside(*c));

    // Le trait.
    if enabled {
        let pressed = |ui: &Ui<'_>, b: Button| ui.input.was_pressed(b);
        let memory_stroke = ui.memory::<GridMemory>(id).stroke;
        if memory_stroke.is_none() && hovered_cell.is_some() {
            let start = if pressed(ui, Button::Primary) {
                Some(Button::Primary)
            } else if pressed(ui, Button::Secondary) {
                Some(Button::Secondary)
            } else {
                None
            };
            if let Some(button) = start {
                let memory = ui.memory::<GridMemory>(id);
                *memory = GridMemory { stroke: Some(button), last: None, dirty: false };
            }
        }
        if let Some(button) = ui.memory::<GridMemory>(id).stroke {
            let held = ui.input.is_down(button) || ui.input.was_pressed(button);
            let current = pointer.map(cell_at).filter(|c| inside(*c));
            let value = if button == Button::Primary { paint } else { 0 };
            let memory = ui.memory::<GridMemory>(id);
            match current {
                Some(c) => {
                    for (x, y) in line(memory.last.unwrap_or(c), c) {
                        let at = &mut pixels[y as usize * size + x as usize];
                        if *at != value {
                            *at = value;
                            memory.dirty = true;
                            out.changed = true;
                        }
                    }
                    memory.last = Some(c);
                }
                // Sorti de la grille, bouton tenu : le trait reprend en y revenant, sans ligne qui
                // traverserait le vide.
                None => memory.last = None,
            }
            if !held {
                out.committed = memory.dirty;
                *memory = GridMemory::default();
            }
        }
    } else {
        *ui.memory::<GridMemory>(id) = GridMemory::default();
    }

    // Le dessin.
    let alpha = if enabled { 1.0 } else { 0.35 };
    let back = Rect::new(left - 2.0, top - 2.0, side + 4.0, side + 4.0);
    ui.scene.push(Quad::new(back, Fill::Solid(p.panel_bg_alt)).radius(theme.radius(Radius::Sm)));
    // La case du milieu en croix : le repère pour centrer son dessin.
    let mid = (size / 2) as f32;
    let center = Fill::Solid(fade(p.text_primary, 0.09 * alpha));
    ui.scene.push(Quad::new(Rect::new(left + mid * cell, top, cell, side), center.clone()));
    ui.scene.push(Quad::new(Rect::new(left, top + mid * cell, side, cell), center));
    // Le quadrillage, seulement si une case est assez grande pour qu'il ne mange pas le dessin.
    if cell >= 5.0 {
        let line_fill = Fill::Solid(fade(p.text_primary, 0.06 * alpha));
        let w = theme.hairline();
        for i in 1..size {
            let g = i as f32 * cell;
            ui.scene.push(Quad::new(Rect::new(left + g, top, w, side), line_fill.clone()));
            ui.scene.push(Quad::new(Rect::new(left, top + g, side, w), line_fill.clone()));
        }
    }
    // Les cases peintes : une bande par suite de cases de même couleur sur une ligne.
    for row in 0..size {
        let mut col = 0;
        while col < size {
            let argb = pixels[row * size + col];
            if argb == 0 {
                col += 1;
                continue;
            }
            let start = col;
            while col < size && pixels[row * size + col] == argb {
                col += 1;
            }
            let color = Color::argb(argb);
            let band = Rect::new(left + start as f32 * cell, top + row as f32 * cell, (col - start) as f32 * cell, cell);
            ui.scene.push(Quad::new(band, Fill::Solid(fade(color, alpha))));
        }
    }
    if enabled && let Some((x, y)) = hovered_cell {
        let hover = Rect::new(left + x as f32 * cell, top + y as f32 * cell, cell, cell);
        ui.scene.push(Quad::new(hover, Fill::Solid(fade(p.text_primary, 0.27))));
    }
    out
}

/// Les cases d'une ligne droite de `a` à `b`, les deux comprises (Bresenham).
fn line(a: (i32, i32), b: (i32, i32)) -> Vec<(i32, i32)> {
    let (mut x, mut y) = a;
    let (dx, dy) = ((b.0 - x).abs(), -(b.1 - y).abs());
    let (sx, sy) = (if x < b.0 { 1 } else { -1 }, if y < b.1 { 1 } else { -1 });
    let mut err = dx + dy;
    let mut out = Vec::new();
    loop {
        out.push((x, y));
        if (x, y) == b {
            return out;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::context::{id, UiState};
    use crate::ui::input::{Event, InputQueue};
    use crate::ui::theme::Theme;
    use crate::Scene;

    fn frame(state: &mut UiState, q: &mut InputQueue, pixels: &mut [u32]) -> PixelGridResponse {
        let theme = Theme::default();
        let mut scene = Scene::new([200.0, 200.0]);
        let mut ui = Ui::begin(&mut scene, &theme, q.frame(None, 1.0 / 60.0), state);
        // 8 × 8 cases dans 100 × 100, marge de 10 : des cases de 10, la grille de 10 à 90.
        let r = pixel_grid(&mut ui, id("grille"), Rect::new(0.0, 0.0, 100.0, 100.0), 8, pixels, 0xFFFF0000, true);
        ui.finish();
        r
    }

    #[test]
    fn un_trait_peint_relie_et_s_enregistre_une_fois() {
        let mut state = UiState::default();
        let mut q = InputQueue::default();
        let mut pixels = vec![0u32; 64];
        q.push(Event::Pointer([15.0, 15.0]));
        frame(&mut state, &mut q, &mut pixels);
        q.push(Event::Press(Button::Primary));
        let r = frame(&mut state, &mut q, &mut pixels);
        assert!(r.changed && !r.committed);
        assert_eq!(pixels[0], 0xFFFF0000);
        // Un saut de quatre cases vers la droite : celles du milieu sont peintes aussi.
        q.push(Event::Pointer([55.0, 15.0]));
        frame(&mut state, &mut q, &mut pixels);
        assert!(pixels[..5].iter().all(|p| *p == 0xFFFF0000), "{:?}", &pixels[..8]);
        q.push(Event::Release(Button::Primary));
        assert!(frame(&mut state, &mut q, &mut pixels).committed);
        // Le secondaire efface.
        q.push(Event::Press(Button::Secondary));
        frame(&mut state, &mut q, &mut pixels);
        assert_eq!(pixels[4], 0);
        q.push(Event::Release(Button::Secondary));
        assert!(frame(&mut state, &mut q, &mut pixels).committed);
        assert_eq!(pixels[3], 0xFFFF0000, "le reste du trait est là");
    }

    #[test]
    fn la_ligne_relie_ses_deux_bouts() {
        assert_eq!(line((0, 0), (3, 1)), [(0, 0), (1, 0), (2, 1), (3, 1)]);
        assert_eq!(line((2, 2), (2, 2)), [(2, 2)]);
    }
}
