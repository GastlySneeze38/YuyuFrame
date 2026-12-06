//! La surface (`UiSurface`) : ombre portée, verre teinté ou aplat, contour et liseré de lumière,
//! **selon les effets du thème** ([`crate::ui::theme::Effects`]). Toutes les cartes, panneaux, barres
//! et champs passent par ici : changer le rendu des surfaces, c'est changer le thème.
//!
//! ```text
//! Surface::card(theme, r.hover).alpha(fondu).draw(ui, rect);
//! ```

use crate::{Color, Fill, Quad, Rect, Shadow};

use crate::ui::context::Ui;
use crate::ui::theme::{GlassLevel, Radius, Theme};
use crate::ui::widgets::fade;

/// Une surface à régler puis dessiner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    level: GlassLevel,
    radius: Option<Radius>,
    /// La force du voile, si l'écran la choisit (sinon celle du thème pour la sorte).
    strength: Option<f32>,
    /// Ce que le survol retire au voile (une carte s'éclaircit).
    strength_shift: f32,
    fill: Option<Color>,
    border: Option<Option<Color>>,
    hairline_top: bool,
    shadow: Option<(Color, f32, f32)>,
    alpha: f32,
}

impl Surface {
    /// Une surface d'une sorte donnée.
    pub fn of(level: GlassLevel) -> Self {
        Self { level, radius: None, strength: None, strength_shift: 0.0, fill: None, border: None, hairline_top: false, shadow: None, alpha: 1.0 }
    }

    /// Carte : ombre qui s'étoffe au survol, verre qui se détend, contour qui s'éclaire.
    pub fn card(theme: &Theme, hover: f32) -> Self {
        let p = &theme.palette;
        let mut s = Self::of(GlassLevel::Card).fill(p.card_bg.mix(p.card_hover, hover));
        s.strength_shift = hover * 0.1;
        s.border = Some(Some(p.glass_border.mix(p.glass_border_hover, hover)));
        s.shadow = Some((p.shadow_card, theme.px(18.0) + hover * theme.px(6.0), theme.px(6.0)));
        s.hairline_top = true;
        s
    }

    /// Panneau de section des écrans de réglages.
    pub fn panel(theme: &Theme) -> Self {
        let mut s = Self::of(GlassLevel::Panel);
        s.shadow = Some((theme.palette.shadow_soft, theme.px(8.0), 0.0));
        s.hairline_top = true;
        s
    }

    /// Petite surface (bouton, champ) : verre léger.
    pub fn field(fill: Color) -> Self {
        Self::of(GlassLevel::Field).radius(Radius::Sm).fill(fill)
    }

    /// Le rayon du thème (moyen par défaut).
    pub fn radius(mut self, r: Radius) -> Self {
        self.radius = Some(r);
        self
    }

    /// Force de la teinte : 0 = flou pur, 1 = aplat (sans effet si le thème n'a pas de verre).
    pub fn strength(mut self, s: f32) -> Self {
        self.strength = Some(s.clamp(0.0, 1.0));
        self
    }

    /// La couleur du verre (et son aplat quand le flou manque).
    pub fn fill(mut self, c: Color) -> Self {
        self.fill = Some(c);
        self
    }

    pub fn border(mut self, c: Color) -> Self {
        self.border = Some(Some(c));
        self
    }

    pub fn no_border(mut self) -> Self {
        self.border = Some(None);
        self
    }

    /// Le liseré de lumière en haut (si le thème en a).
    pub fn hairline_top(mut self) -> Self {
        self.hairline_top = true;
        self
    }

    /// Ombre portée : couleur, flou et décalage vers le bas en pixels d'interface (si le thème a
    /// des ombres).
    pub fn shadow(mut self, color: Color, blur: f32, drop: f32) -> Self {
        self.shadow = Some((color, blur, drop));
        self
    }

    /// Opacité de toute la surface (fondu d'entrée).
    pub fn alpha(mut self, a: f32) -> Self {
        self.alpha = a.clamp(0.0, 1.0);
        self
    }

    /// Dessine dans `rect` (pixels d'interface).
    pub fn draw(&self, ui: &mut Ui<'_>, rect: Rect) {
        if rect.w <= 0.0 || rect.h <= 0.0 || self.alpha <= 0.0 {
            return;
        }
        let theme = ui.theme;
        let p = &theme.palette;
        let e = &theme.effects;
        let r = theme.radius(self.radius.unwrap_or(Radius::Md));
        let a = self.alpha;
        if e.shadows
            && let Some((color, blur, drop)) = self.shadow
        {
            let shadow = Shadow { offset: [0.0, drop], blur, spread: 0.0, color: fade(color, a) };
            ui.scene.push(Quad::new(rect, Fill::Solid(Color::TRANSPARENT)).radius(r).shadow(shadow));
        }
        let base = self.fill.unwrap_or(match self.level {
            GlassLevel::Sidebar => p.sidebar_bg,
            GlassLevel::Card => p.card_bg,
            GlassLevel::Field => p.panel_bg_alt,
            GlassLevel::Panel => p.panel_bg,
            GlassLevel::Modal => p.panel_bg,
        });
        let line = theme.hairline();
        let border = self.border.unwrap_or(Some(p.glass_border));
        if e.glass {
            let strength = (self.strength.unwrap_or(theme.strength(self.level)) - self.strength_shift).clamp(0.0, 1.0);
            let mut glass = theme.glass(self.level, rect).radius(r).tint(fade(base.with_alpha(1.0), strength * base.a));
            glass.opacity = a;
            if let Some(b) = border {
                glass = glass.border(line, fade(b, a));
            }
            ui.scene.push_glass(glass);
        } else {
            // Un aplat : la couleur de la surface, opaque, et son contour.
            let mut quad = Quad::new(rect, Fill::Solid(fade(base, a))).radius(r);
            if let Some(b) = border {
                quad = quad.border(line, fade(b, a));
            }
            ui.scene.push(quad);
        }
        if self.hairline_top && e.light_edge && rect.w > 2.0 * r {
            // Retiré aux extrémités : il ne doit pas déborder des coins arrondis.
            ui.scene.push(Quad::new(Rect::new(rect.x + r, rect.y, rect.w - 2.0 * r, line), Fill::Solid(fade(p.glass_hairline, a))));
        }
    }
}

/// Le survol d'une surface cliquable : un voile d'accent par-dessus, et un reflet en bas si le
/// thème a le halo. Le même partout, pour qu'un survol se reconnaisse d'un composant à l'autre.
pub fn hover_wash(ui: &mut Ui<'_>, rect: Rect, radius: f32, hover: f32) {
    if hover <= 0.01 {
        return;
    }
    let p = ui.theme.palette;
    ui.scene.push(Quad::new(rect, Fill::Solid(p.accent.with_alpha(0.16 * hover))).radius(radius));
    let line = ui.theme.hairline();
    if ui.theme.effects.hover_glow && rect.w > 2.0 * radius {
        ui.scene.push(Quad::new(Rect::new(rect.x + radius, rect.y + rect.h - line, rect.w - 2.0 * radius, line), Fill::Solid(p.accent_light().with_alpha(0.55 * hover))));
    }
}

/// Le contour d'accent d'un composant qui a le focus au clavier.
pub fn focus_ring(ui: &mut Ui<'_>, rect: Rect, radius: f32) {
    let w = ui.theme.px(2.0).max(ui.theme.hairline());
    let ring = Rect::new(rect.x - w * 1.5, rect.y - w * 1.5, rect.w + w * 3.0, rect.h + w * 3.0);
    ui.scene.push(Quad::new(ring, Fill::Solid(Color::TRANSPARENT)).radius(radius + w * 1.5).border(w, ui.theme.palette.accent_light().with_alpha(0.85)));
}
