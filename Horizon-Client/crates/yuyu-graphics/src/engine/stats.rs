//! Ce qu'une image a coûté au moteur GPU : ce que montre le compteur de l'écran de tests, et ce
//! qu'un client peut journaliser. Sans wgpu : le client le garde même là où le moteur GPU n'est
//! pas compilé.

/// Le bilan d'une image dessinée par le moteur GPU.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DrawStats {
    pub quads: usize,
    pub glyphs: usize,
    pub images: usize,
    /// Panneaux de verre (dessinés en verre, ou en panneau opaque faute de fond lisible).
    pub glass: usize,
    /// Appels de dessin de la passe de l'interface.
    pub draw_calls: usize,
    /// Passes du flou partagé du verre (0 sans verre ou sans fond lisible).
    pub blur_passes: usize,
    /// Temps passé par le processeur à préparer l'image (scène → tampons), en millisecondes.
    pub cpu_ms: f32,
    /// Temps passé par la carte graphique sur nos passes, en millisecondes : la mesure d'une image
    /// récente (lue avec deux ou trois images de retard), `None` si le GPU ne sait pas horodater.
    pub gpu_ms: Option<f32>,
    /// Le fond (l'image du jeu derrière l'interface) a pu être lu pour le verre.
    pub backdrop: bool,
    /// Pages des atlas : lettres (1024 texels de côté), images (1026).
    pub glyph_pages: u32,
    pub image_pages: u32,
    /// Images sorties de l'atlas pour faire de la place, depuis le début.
    pub image_evictions: u64,
    /// Taille de la cible en pixels, et pixels par pixel d'interface.
    pub target: [u32; 2],
    pub scale: f32,
}
