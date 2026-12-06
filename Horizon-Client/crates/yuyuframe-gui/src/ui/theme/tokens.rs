//! Ce qu'un thème règle en plus des couleurs, chacun dans sa structure, avec les valeurs du client
//! Java pour défaut :
//!
//! - [`Metrics`] : les rayons ([`Radius`]), les tailles de texte par rôle ([`Text`]), la densité
//!   (ce qui multiplie les espacements) ;
//! - [`Motion`] : vitesses des valeurs qui suivent ([`crate::ui::anim::Follow`]) et durées ;
//! - [`Effects`] : l'aspect des surfaces et des survols — verre ou aplat, liseré de lumière,
//!   ombres, halo, onde du clic, enfoncement. [`Effects::FLAT`] (le défaut) et [`Effects::GLASS`].
//!
//! Les modules [`space`], [`radius`], [`text`] et [`motion`] gardent les valeurs du Java : ce sont
//! les défauts de ces structures, et [`space`] est l'échelle des espacements (que la densité du
//! thème multiplie, [`crate::ui::Theme::space`]).

/// La sorte d'une surface : elle choisit sa couleur et la force de son voile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlassLevel {
    Sidebar,
    Card,
    Field,
    Panel,
    Modal,
}

/// Les espacements (`UiTheme.Space`), en pixels du client Java.
pub mod space {
    pub const S1: f32 = 1.0;
    pub const S2: f32 = 2.0;
    pub const S3: f32 = 3.0;
    pub const S4: f32 = 4.0;
    pub const S5: f32 = 5.0;
    pub const S6: f32 = 6.0;
    pub const S8: f32 = 8.0;
    pub const S10: f32 = 10.0;
    pub const S12: f32 = 12.0;
    pub const S14: f32 = 14.0;
    pub const S16: f32 = 16.0;
    pub const S18: f32 = 18.0;
    pub const S20: f32 = 20.0;
    pub const S24: f32 = 24.0;
    pub const S28: f32 = 28.0;
    pub const S32: f32 = 32.0;
    pub const S36: f32 = 36.0;
    pub const S40: f32 = 40.0;
    pub const S48: f32 = 48.0;
    pub const S64: f32 = 64.0;
}

/// Les rayons du client Java (`UiTheme.Radius`) : les défauts de [`Radii`].
pub mod radius {
    pub const XS: f32 = 1.5;
    pub const SM: f32 = 6.0;
    pub const MD: f32 = 10.0;
    pub const LG: f32 = 16.0;
}

/// Les tailles de texte du client Java (`UiTheme.Text`), un facteur de la taille de référence de
/// la police (32 pixels) : les défauts de [`TextSizes`].
pub mod text {
    pub const XS: f32 = 0.36;
    pub const SM: f32 = 0.40;
    pub const MD: f32 = 0.42;
    pub const LG: f32 = 0.48;
    pub const XL: f32 = 0.56;
    pub const XXL: f32 = 0.68;
    /// La taille de référence de la police du client Java, en pixels.
    pub const REFERENCE_PX: f32 = 32.0;
}

/// Le mouvement du client Java (`UiTheme.Motion`) : les défauts de [`Motion`].
pub mod motion {
    pub const HOVER: f32 = 16.0;
    pub const PRESS: f32 = 36.0;
    pub const RELEASE: f32 = 20.0;
    pub const UNFOLD: f32 = 18.0;
    pub const OVERLAY: f32 = 18.0;
    pub const CLICK_PULSE_S: f32 = 0.18;
    pub const RIPPLE_S: f32 = 0.38;
    pub const MOVE_S: f32 = 0.28;
    pub const ENTER_S: f32 = 0.22;
    pub const STAGGER_S: f32 = 0.03;
    pub const STAGGER_MAX_S: f32 = 0.15;
    pub const SCREEN_OPEN_S: f32 = 0.18;
    pub const SCREEN_NAV_S: f32 = 0.24;
    pub const SCREEN_CLOSE_S: f32 = 0.16;
    pub const MODAL_IN_S: f32 = 0.22;
    pub const MODAL_OUT_S: f32 = 0.15;
    pub const BUBBLE_GRACE_S: f32 = 0.16;
}

/// Un rayon, par sa taille ([`crate::ui::Theme::radius`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Radius {
    Xs,
    Sm,
    Md,
    Lg,
}

/// Un texte, par son rôle ([`crate::ui::Theme::text`]).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Text {
    Caption,
    Small,
    Body,
    Button,
    Label,
    Value,
    Item,
    Name,
    Heading,
    CardTitle,
    Subtitle,
    Title,
}

/// Les rayons, en pixels du client Java.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Radii {
    pub xs: f32,
    pub sm: f32,
    pub md: f32,
    pub lg: f32,
}

impl Default for Radii {
    fn default() -> Self {
        Self { xs: radius::XS, sm: radius::SM, md: radius::MD, lg: radius::LG }
    }
}

impl Radii {
    pub fn get(&self, r: Radius) -> f32 {
        match r {
            Radius::Xs => self.xs,
            Radius::Sm => self.sm,
            Radius::Md => self.md,
            Radius::Lg => self.lg,
        }
    }
}

/// La taille de chaque rôle de texte (facteur de `reference_px`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextSizes {
    pub caption: f32,
    pub small: f32,
    pub body: f32,
    pub button: f32,
    pub label: f32,
    pub value: f32,
    pub item: f32,
    pub name: f32,
    pub heading: f32,
    pub card_title: f32,
    pub subtitle: f32,
    pub title: f32,
    /// La taille de référence, en pixels du client Java.
    pub reference_px: f32,
}

impl Default for TextSizes {
    fn default() -> Self {
        Self {
            caption: text::XS,
            small: text::SM,
            body: text::MD,
            button: text::LG,
            label: text::LG,
            value: text::LG,
            item: text::LG,
            name: text::LG,
            heading: text::XL,
            card_title: text::XL,
            subtitle: text::XL,
            title: text::XXL,
            reference_px: text::REFERENCE_PX,
        }
    }
}

impl TextSizes {
    pub fn get(&self, t: Text) -> f32 {
        match t {
            Text::Caption => self.caption,
            Text::Small => self.small,
            Text::Body => self.body,
            Text::Button => self.button,
            Text::Label => self.label,
            Text::Value => self.value,
            Text::Item => self.item,
            Text::Name => self.name,
            Text::Heading => self.heading,
            Text::CardTitle => self.card_title,
            Text::Subtitle => self.subtitle,
            Text::Title => self.title,
        }
    }
}

/// Les mesures d'un thème.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    pub radius: Radii,
    pub text: TextSizes,
    /// Multiplie tous les espacements (1 : ceux du Java ; moins : plus serré).
    pub density: f32,
}

impl Default for Metrics {
    fn default() -> Self {
        Self { radius: Radii::default(), text: TextSizes::default(), density: 1.0 }
    }
}

/// Le mouvement d'un thème : vitesses (plus grand = plus vif) et durées en secondes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    pub hover: f32,
    pub press: f32,
    pub release: f32,
    pub unfold: f32,
    pub overlay: f32,
    pub click_pulse_s: f32,
    pub ripple_s: f32,
    pub move_s: f32,
    pub enter_s: f32,
    pub stagger_s: f32,
    pub stagger_max_s: f32,
    pub screen_open_s: f32,
    pub screen_nav_s: f32,
    pub screen_close_s: f32,
    pub modal_in_s: f32,
    pub modal_out_s: f32,
    pub bubble_grace_s: f32,
}

impl Default for Motion {
    fn default() -> Self {
        Self {
            hover: motion::HOVER,
            press: motion::PRESS,
            release: motion::RELEASE,
            unfold: motion::UNFOLD,
            overlay: motion::OVERLAY,
            click_pulse_s: motion::CLICK_PULSE_S,
            ripple_s: motion::RIPPLE_S,
            move_s: motion::MOVE_S,
            enter_s: motion::ENTER_S,
            stagger_s: motion::STAGGER_S,
            stagger_max_s: motion::STAGGER_MAX_S,
            screen_open_s: motion::SCREEN_OPEN_S,
            screen_nav_s: motion::SCREEN_NAV_S,
            screen_close_s: motion::SCREEN_CLOSE_S,
            modal_in_s: motion::MODAL_IN_S,
            modal_out_s: motion::MODAL_OUT_S,
            bubble_grace_s: motion::BUBBLE_GRACE_S,
        }
    }
}

/// Combien le voile de chaque sorte de surface couvre le flou (0 : flou pur, 1 : aplat).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlassStrengths {
    pub sidebar: f32,
    pub card: f32,
    pub field: f32,
    pub panel: f32,
    pub modal: f32,
}

impl GlassStrengths {
    /// Les niveaux du client Java.
    pub const JAVA: GlassStrengths = GlassStrengths { sidebar: 0.78, card: 0.72, field: 0.66, panel: 0.80, modal: 0.88 };

    pub fn get(&self, level: GlassLevel) -> f32 {
        match level {
            GlassLevel::Sidebar => self.sidebar,
            GlassLevel::Card => self.card,
            GlassLevel::Field => self.field,
            GlassLevel::Panel => self.panel,
            GlassLevel::Modal => self.modal,
        }
    }
}

/// L'aspect des surfaces et des survols.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Effects {
    /// Les surfaces sont du verre (le jeu flouté dessous) ; sinon des aplats opaques.
    pub glass: bool,
    /// Le flou du verre, en pixels de l'écran.
    pub blur_px: f32,
    /// La force du voile de chaque sorte de surface (verre seulement).
    pub strength: GlassStrengths,
    /// Un liseré de lumière en haut des cartes et des panneaux, et le relief du verre.
    pub light_edge: bool,
    /// Les ombres portées (surfaces, boutons ronds, indicateur d'onglet).
    pub shadows: bool,
    /// Un halo d'accent autour de ce qu'on survole (boutons, interrupteur, curseur, onglet).
    pub hover_glow: bool,
    /// Une onde part du centre d'un bouton cliqué.
    pub ripple: bool,
    /// Ce qu'un bouton rentre dans ses bornes à l'appui (part de son petit côté).
    pub press_inset: f32,
    /// Ce qu'un bouton à icône grandit au survol (part de son petit côté).
    pub hover_grow: f32,
}

impl Effects {
    /// Aplats, ombres et contours : sobre, sans rien derrière (le défaut).
    pub const FLAT: Effects = Effects {
        glass: false,
        blur_px: 0.0,
        strength: GlassStrengths::JAVA,
        light_edge: false,
        shadows: true,
        hover_glow: false,
        ripple: false,
        press_inset: 0.03,
        hover_grow: 0.0,
    };

    /// Le verre du client Java : flou de 4 passes de Kawase (environ 24 pixels de l'écran),
    /// liseré de lumière, halo d'accent, onde du clic.
    pub const GLASS: Effects = Effects {
        glass: true,
        blur_px: 24.0,
        strength: GlassStrengths::JAVA,
        light_edge: true,
        shadows: true,
        hover_glow: true,
        ripple: true,
        press_inset: 0.05,
        hover_grow: 0.08,
    };
}

impl Default for Effects {
    fn default() -> Self {
        Self::FLAT
    }
}
