//! Ce qu'un composant apprend de son interaction pendant l'image ([`crate::Ui::interact`]).

use yuyu_graphics::Rect;

use super::id::Id;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Response {
    pub id: Id,
    pub rect: Rect,
    /// Le pointeur est dessus, et rien d'autre n'est au-dessus.
    pub hovered: bool,
    /// Le bouton principal a été enfoncé dessus et l'est encore (même si le pointeur en sort :
    /// un curseur qu'on tire).
    pub held: bool,
    /// Le bouton principal a été enfoncé dessus pendant cette image.
    pub pressed: bool,
    /// Enfoncé dessus puis relâché dessus : le clic.
    pub clicked: bool,
    pub right_clicked: bool,
    pub double_clicked: bool,
    /// Le survol animé, de 0 à 1.
    pub hover: f32,
    /// L'enfoncement animé, de 0 à 1.
    pub press: f32,
    /// L'éclat du clic en cours (0 à 1), s'il y en a un.
    pub pulse: Option<f32>,
    /// Le composant a le focus au clavier.
    pub focused: bool,
    pub enabled: bool,
    /// La valeur du composant a changé pendant cette image (interrupteur, curseur, champ…).
    pub changed: bool,
    /// Validé par Entrée (un champ de texte).
    pub submitted: bool,
}
