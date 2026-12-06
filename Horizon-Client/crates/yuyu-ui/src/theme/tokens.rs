//! Les mesures du thème, en pixels du client Java : niveaux de verre, espacements, rayons,
//! tailles de texte, mouvement.

/// Les niveaux de verre : combien le voile couvre le flou.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GlassLevel {
    Sidebar,
    Card,
    Field,
    Panel,
    Modal,
}

impl GlassLevel {
    pub fn strength(self) -> f32 {
        match self {
            GlassLevel::Sidebar => 0.78,
            GlassLevel::Card => 0.72,
            GlassLevel::Field => 0.66,
            GlassLevel::Panel => 0.80,
            GlassLevel::Modal => 0.88,
        }
    }
}

/// Le flou du verre du client Java : 4 passes de Kawase, soit environ 24 pixels de l'écran.
pub const GLASS_BLUR_PX: f32 = 24.0;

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

/// Les rayons (`UiTheme.Radius`).
pub mod radius {
    pub const XS: f32 = 1.5;
    pub const SM: f32 = 6.0;
    pub const MD: f32 = 10.0;
    pub const LG: f32 = 16.0;
}

/// Les tailles de texte (`UiTheme.Text`) : un facteur de la taille de référence de la police du
/// client Java (32 pixels).
pub mod text {
    pub const XS: f32 = 0.36;
    pub const SM: f32 = 0.40;
    pub const MD: f32 = 0.42;
    pub const LG: f32 = 0.48;
    pub const XL: f32 = 0.56;
    pub const XXL: f32 = 0.68;
    pub const CAPTION: f32 = XS;
    pub const SMALL: f32 = SM;
    pub const BODY: f32 = MD;
    pub const BUTTON: f32 = LG;
    pub const LABEL: f32 = LG;
    pub const VALUE: f32 = LG;
    pub const ITEM: f32 = LG;
    pub const NAME: f32 = LG;
    pub const HEADING: f32 = XL;
    pub const CARD_TITLE: f32 = XL;
    pub const SUBTITLE: f32 = XL;
    pub const TITLE: f32 = XXL;
    /// La taille de référence de la police du client Java, en pixels.
    pub const REFERENCE_PX: f32 = 32.0;
}

/// Le mouvement (`UiTheme.Motion`) : vitesses des valeurs qui suivent ([`crate::anim::Follow`]),
/// durées en secondes.
pub mod motion {
    pub const HOVER: f32 = 16.0;
    pub const PRESS: f32 = 36.0;
    pub const RELEASE: f32 = 20.0;
    pub const UNFOLD: f32 = 18.0;
    pub const OVERLAY: f32 = 18.0;
    pub const CLICK_PULSE_S: f32 = 0.18;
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
