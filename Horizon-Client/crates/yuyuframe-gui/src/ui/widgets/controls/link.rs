//! Un lien seul (`TextLink` du client Java) : un texte de l'accent, souligné au survol, qui se clique
//! et se prend au clavier (Tab, Entrée). Les liens dans un paragraphe sont du texte riche
//! ([`crate::Span::link`], [`crate::TextLayout::link_at`]).

use crate::text::Decoration;
use crate::ui::context::{Id, Response, Ui};
use crate::ui::input::Key;
use crate::ui::widgets::surface::focus_ring;
use crate::{Rect, TextStyle};

/// Un lien, coin haut-gauche en `at`, dans le style `style` (sa couleur vient du thème). La zone
/// cliquable est celle du texte ; sa réponse dit s'il a été cliqué.
pub fn link(ui: &mut Ui<'_>, id: Id, at: [f32; 2], text: &str, style: TextStyle) -> Response {
    let theme = ui.theme;
    let p = theme.palette;
    // Mesuré sans trait : la zone ne change pas au survol.
    let size = ui.text(text, &style, None).size;
    let rect = Rect::new(at[0], at[1], size[0], size[1]);
    ui.focusable(id);
    let mut r = ui.interact(id, rect);
    if r.focused && ui.input.take_key(Key::Enter) {
        r.clicked = true;
    }
    let style = if r.hovered || r.focused { style.decoration(Decoration::Underline) } else { style };
    let laid = ui.text(text, &style, None);
    let color = p.accent_light().mix(p.text_primary, r.hover * 0.35 + r.press * 0.3);
    ui.scene.push_text(at, &laid, color);
    if r.focused {
        focus_ring(ui, rect, theme.space(3.0));
    }
    r
}
