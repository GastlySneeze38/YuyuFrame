//! Le champ de texte d'une ligne (`UiTextField`) : un clic y met le curseur (Maj étend la
//! sélection, tirer sélectionne, double clic sélectionne tout), on tape, ←/→ (avec Maj),
//! Début/Fin, Retour arrière, Suppr, Ctrl+A, Ctrl+C / Ctrl+X / Ctrl+V par l'hôte, Entrée valide,
//! Échap rend le focus. Le texte défile quand il dépasse, pour que le curseur reste visible.

use std::sync::Arc;

use crate::{Face, Fill, Quad, Rect, TextLayout};

use crate::ui::context::{Id, Response, Ui};
use crate::ui::input::Key;
use crate::ui::theme::{space, Radius, Text};
use crate::ui::widgets::surface::Surface;
use crate::ui::widgets::{fade, grow};

/// Ce que le champ garde d'une image à l'autre.
#[derive(Clone, Debug, Default)]
pub struct FieldState {
    /// Le curseur et l'autre bout de la sélection, en octets du texte.
    caret: usize,
    anchor: usize,
    /// Le décalage du texte (pixels), quand il dépasse.
    scroll: f32,
    /// Le temps depuis la dernière modification (le curseur ne clignote pas pendant qu'on tape).
    since_edit: f32,
    dragging: bool,
}

/// Les réglages d'un champ.
#[derive(Clone, Copy, Debug, Default)]
pub struct FieldOptions<'p> {
    pub placeholder: &'p str,
    /// Le nombre de caractères au plus (0 = sans limite).
    pub max_chars: usize,
}


/// Un champ dans `rect` ; `changed` dit si le texte a changé, `submitted` si Entrée a été pressée.
pub fn text_field(ui: &mut Ui<'_>, id: Id, rect: Rect, value: &mut String, options: FieldOptions<'_>) -> Response {
    let theme = ui.theme;
    let p = theme.palette;
    ui.focusable(id);
    let mut r = ui.interact(id, rect);
    if r.pressed {
        ui.set_focus(Some(id));
        r.focused = true;
    }
    let pad = theme.space(space::S8);
    let inner = Rect::new(rect.x + pad, rect.y, (rect.w - 2.0 * pad).max(1.0), rect.h);
    let style = theme.text(Text::Body, Face::Body);
    let mut state = std::mem::take(ui.memory::<FieldState>(id));
    state.caret = clamp_boundary(value, state.caret);
    state.anchor = clamp_boundary(value, state.anchor);
    state.since_edit += ui.dt();
    let before = value.clone();
    let laid = ui.text(value, &style, None);
    let stops = stops(&laid, value.len());

    // La souris : placer le curseur, tirer, double clic.
    if let Some(at) = ui.input.pointer {
        let local = at[0] - inner.x + state.scroll;
        if r.pressed {
            let i = index_at(&stops, local);
            state.caret = i;
            if !ui.input.shift {
                state.anchor = i;
            }
            state.dragging = true;
            if r.double_clicked {
                state.anchor = 0;
                state.caret = value.len();
                state.dragging = false;
            }
        } else if state.dragging && r.held {
            state.caret = index_at(&stops, local);
        }
    }
    if !r.held {
        state.dragging = false;
    }

    // Le clavier, seulement avec le focus.
    if r.focused {
        let shift = ui.input.shift;
        let keys = std::mem::take(&mut ui.input.keys);
        let mut rest = Vec::new();
        for key in keys {
            match key {
                Key::Left => {
                    if !shift && state.caret != state.anchor {
                        state.caret = state.caret.min(state.anchor);
                    } else {
                        state.caret = prev_boundary(value, state.caret);
                    }
                    if !shift {
                        state.anchor = state.caret;
                    }
                }
                Key::Right => {
                    if !shift && state.caret != state.anchor {
                        state.caret = state.caret.max(state.anchor);
                    } else {
                        state.caret = next_boundary(value, state.caret);
                    }
                    if !shift {
                        state.anchor = state.caret;
                    }
                }
                Key::Home | Key::Up => {
                    state.caret = 0;
                    if !shift {
                        state.anchor = 0;
                    }
                }
                Key::End | Key::Down => {
                    state.caret = value.len();
                    if !shift {
                        state.anchor = state.caret;
                    }
                }
                Key::SelectAll => {
                    state.anchor = 0;
                    state.caret = value.len();
                }
                Key::Backspace => {
                    if !delete_selection(value, &mut state) && state.caret > 0 {
                        let from = prev_boundary(value, state.caret);
                        value.replace_range(from..state.caret, "");
                        state.caret = from;
                        state.anchor = from;
                    }
                }
                Key::Delete => {
                    if !delete_selection(value, &mut state) && state.caret < value.len() {
                        let to = next_boundary(value, state.caret);
                        value.replace_range(state.caret..to, "");
                    }
                }
                // La copie, l'hôte l'a faite pendant l'événement de la touche ([`Ui::set_selection`]).
                Key::Cut => {
                    delete_selection(value, &mut state);
                }
                Key::Copy => {}
                Key::Enter => r.submitted = true,
                other => rest.push(other),
            }
        }
        ui.input.keys = rest;
        let mut insert: String = ui.input.typed.chars().filter(|c| !c.is_control()).collect();
        ui.input.typed.clear();
        if let Some(paste) = ui.input.paste.take() {
            insert.extend(paste.chars().filter(|c| !c.is_control()));
        }
        if !insert.is_empty() {
            delete_selection(value, &mut state);
            if options.max_chars > 0 {
                let room = options.max_chars.saturating_sub(value.chars().count());
                insert = insert.chars().take(room).collect();
            }
            value.insert_str(state.caret, &insert);
            state.caret += insert.len();
            state.anchor = state.caret;
        }
        let (a, b) = (state.caret.min(state.anchor), state.caret.max(state.anchor));
        ui.set_selection((a < b).then(|| value[a..b].to_string()));
    }
    r.changed = *value != before;
    if r.changed {
        state.since_edit = 0.0;
    }

    // Le dessin.
    let laid = if r.changed { ui.text(value, &style, None) } else { laid };
    let stops = if r.changed { self::stops(&laid, value.len()) } else { stops };
    let caret_x = x_of(&stops, state.caret);
    // Le curseur reste visible : le texte défile.
    let margin = theme.space(space::S4);
    if caret_x - state.scroll > inner.w - margin {
        state.scroll = caret_x - inner.w + margin;
    } else if caret_x - state.scroll < 0.0 {
        state.scroll = (caret_x - margin).max(0.0);
    }
    state.scroll = state.scroll.clamp(0.0, (laid.size[0] - inner.w + margin).max(0.0));
    let focus = ui.animate(crate::ui::context::id_with(id, 1), if r.focused { 1.0 } else { 0.0 }, theme.motion.hover);
    let fill = p.panel_bg_alt.mix(p.card_hover, r.hover * 0.6);
    let border = p.glass_border.mix(p.glass_border_hover, r.hover).mix(p.accent, focus);
    Surface::field(fill).border(border).draw(ui, rect);
    ui.scene.push_clip(grow(inner, theme.hairline()));
    let ty = inner.y + (inner.h - laid.size[1].max(style.size * 1.2)) / 2.0;
    let line_h = laid.size[1].max(style.size * 1.2);
    if r.focused && state.caret != state.anchor {
        let (a, b) = (x_of(&stops, state.caret.min(state.anchor)), x_of(&stops, state.caret.max(state.anchor)));
        ui.scene.push(Quad::new(Rect::new(inner.x + a - state.scroll, ty, b - a, line_h), Fill::Solid(p.accent.with_alpha(0.45))).radius(theme.radius(Radius::Xs)));
    }
    if value.is_empty() {
        if !options.placeholder.is_empty() {
            let ph = ui.text(options.placeholder, &style, None);
            ui.scene.push_text([inner.x, ty], &ph, p.text_muted);
        }
    } else {
        ui.scene.push_text([inner.x - state.scroll, ty], &laid, p.text_primary);
    }
    if r.focused && (state.since_edit < 0.5 || (state.since_edit * 1.0).fract() < 0.55) {
        let w = theme.px(1.5).max(theme.hairline());
        ui.scene.push(Quad::new(Rect::new(inner.x + caret_x - state.scroll - w / 2.0, ty, w, line_h), Fill::Solid(fade(p.accent_light(), 0.95))));
    }
    ui.scene.pop_clip();
    *ui.memory::<FieldState>(id) = state;
    r
}

/// Les positions possibles du curseur : (octet, x), triées.
fn stops(laid: &Arc<TextLayout>, len: usize) -> Vec<(usize, f32)> {
    let mut out = vec![(0usize, 0.0f32)];
    for g in &laid.glyphs {
        out.push((g.glyph.start, g.glyph.x));
        out.push((g.glyph.end, g.glyph.x + g.glyph.w));
    }
    out.push((len, laid.glyphs.last().map_or(0.0, |g| g.glyph.x + g.glyph.w)));
    out.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
    out.dedup_by_key(|s| s.0);
    out
}

fn x_of(stops: &[(usize, f32)], index: usize) -> f32 {
    stops.iter().rev().find(|s| s.0 <= index).map_or(0.0, |s| s.1)
}

fn index_at(stops: &[(usize, f32)], x: f32) -> usize {
    stops.iter().min_by(|a, b| (a.1 - x).abs().total_cmp(&(b.1 - x).abs())).map_or(0, |s| s.0)
}

fn clamp_boundary(s: &str, i: usize) -> usize {
    let mut i = i.min(s.len());
    while !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

fn prev_boundary(s: &str, i: usize) -> usize {
    s[..i].char_indices().next_back().map_or(0, |(at, _)| at)
}

fn next_boundary(s: &str, i: usize) -> usize {
    s[i..].chars().next().map_or(i, |c| i + c.len_utf8())
}

/// Efface la sélection s'il y en a une.
fn delete_selection(value: &mut String, state: &mut FieldState) -> bool {
    let (a, b) = (state.caret.min(state.anchor), state.caret.max(state.anchor));
    if a == b {
        return false;
    }
    value.replace_range(a..b, "");
    state.caret = a;
    state.anchor = a;
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ui::context::{id, UiState};
    use crate::ui::input::{Button, Event, InputQueue};
    use crate::ui::theme::Theme;
    use crate::Scene;

    fn frame(state: &mut UiState, q: &mut InputQueue, value: &mut String) -> Response {
        let theme = Theme::default();
        let mut scene = Scene::new([400.0, 200.0]);
        let mut ui = Ui::begin(&mut scene, &theme, q.frame(None, 1.0 / 60.0), state);
        let r = text_field(&mut ui, id("champ"), Rect::new(10.0, 10.0, 200.0, 24.0), value, FieldOptions::default());
        ui.finish();
        r
    }

    #[test]
    fn on_tape_on_efface_on_selectionne() {
        let mut state = UiState::default();
        let mut q = InputQueue::default();
        let mut value = String::from("Yuyu");
        frame(&mut state, &mut q, &mut value);
        q.push(Event::Pointer([205.0, 20.0]));
        q.push(Event::Press(Button::Primary));
        q.push(Event::Release(Button::Primary));
        let r = frame(&mut state, &mut q, &mut value);
        assert!(r.focused, "le clic donne le focus");
        q.push(Event::Text("Frame é".into()));
        assert!(frame(&mut state, &mut q, &mut value).changed);
        assert_eq!(value, "YuyuFrame é");
        q.push(Event::Key("key.keyboard.backspace".into()));
        frame(&mut state, &mut q, &mut value);
        assert_eq!(value, "YuyuFrame ", "un caractère entier, pas un octet");
        q.push_glfw_modifiers(2);
        q.push(Event::Key("key.keyboard.a".into()));
        q.push_glfw_modifiers(0);
        frame(&mut state, &mut q, &mut value);
        assert_eq!(state.selection(), Some("YuyuFrame "));
        q.push(Event::Paste("Salut\n".into()));
        frame(&mut state, &mut q, &mut value);
        assert_eq!(value, "Salut", "le collage remplace la sélection, sans retour à la ligne");
        q.push(Event::Key("key.keyboard.enter".into()));
        assert!(frame(&mut state, &mut q, &mut value).submitted);
        q.push(Event::Key("key.keyboard.escape".into()));
        assert!(!frame(&mut state, &mut q, &mut value).focused, "Échap rend le focus");
    }

    #[test]
    fn les_bornes_de_caracteres() {
        let s = "aé€b";
        assert_eq!(next_boundary(s, 1), 3);
        assert_eq!(prev_boundary(s, 6), 3);
        assert_eq!(clamp_boundary(s, 2), 1);
    }
}
