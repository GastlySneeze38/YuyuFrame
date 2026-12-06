//! Ce qu'un composant apprend de son interaction pendant l'image ([`crate::ui::Ui::interact`]).

use crate::Rect;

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
    /// Enfoncé dessus puis tiré à plus de quelques pixels : un glisser, qui n'est plus un clic.
    pub dragged: bool,
    /// Le premier image du glisser, et celle où il se termine (bouton relâché).
    pub drag_started: bool,
    pub drag_stopped: bool,
    /// Le déplacement du pointeur pendant cette image, quand il glisse.
    pub drag_delta: [f32; 2],
    /// Où le bouton a été enfoncé, quand il glisse (le déplacement total est `pointeur − origine`).
    pub drag_origin: Option<[f32; 2]>,
}
