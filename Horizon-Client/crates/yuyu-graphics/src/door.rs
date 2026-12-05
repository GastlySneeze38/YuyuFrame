//! Ce qu'une porte vers le GPU permet. Sans wgpu : le client lit ces informations pour décider
//! quoi dessiner par le GPU et quoi par le repli, même là où le moteur GPU n'est pas compilé.

/// Où une porte dessine dans l'image du jeu.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layer {
    /// Par-dessus le HUD du jeu, sous les écrans (le flou des menus détourné, sur PC) : ce qui doit
    /// passer par-dessus un écran du jeu reste au moteur de repli.
    AboveHudBelowScreens,
    /// Par-dessus tout, écrans compris (une accroche faite pour ça, le moteur mobile, l'aperçu).
    AboveAll,
}

/// Ce que permet la porte par laquelle le GPU arrive.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DoorCaps {
    pub layer: Layer,
    /// L'image déjà dessinée derrière peut être lue (pour le verre dépoli).
    pub backdrop: bool,
}
