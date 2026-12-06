//! Le point `gpu` : les **portes** par lesquelles le GPU du jeu arrive à la bibliothèque
//! graphique (docs/client-horizon/bibliotheque-graphique.md § Les portes).
//!
//! Une porte ne fait que remplir un `yuyuframe_gui::engine::gpu::GpuFrame` et appeler `crate::gpu::draw` :
//! la changer ne touche rien d'autre. Une porte qui modifie le jeu apporte ses lignes
//! `[[native.mixin]]` dans `<porte>.mixins.toml`, que le launcher ajoute au manifeste seulement
//! quand il la retient ; ses helpers vivent dans `<porte>/`. Sans porte (`none`), l'interface passe
//! par le moteur de repli.
//!
//! - `menu_blur` : le flou des menus détourné (PC, depuis le build `f037744`). L'accroche
//!   `menu_background` fait demander un « flou » quand une scène attend, et l'appel du flou
//!   (`MenuBlur::apply`, seule fonction de rendu remplaçable placée entre le HUD et les écrans,
//!   deux mixins) dessine la scène.

#[cfg(yuyu_gpu = "menu_blur")]
pub mod menu_blur;

/// Accroche `menu_background` : la porte peut demander un flou pour être appelée. Sans porte qui
/// en a besoin, rien.
pub fn menu_background(radius: &mut Option<f32>) {
    #[cfg(yuyu_gpu = "menu_blur")]
    menu_blur::menu_background(radius);
    #[cfg(not(yuyu_gpu = "menu_blur"))]
    let _ = radius;
}
