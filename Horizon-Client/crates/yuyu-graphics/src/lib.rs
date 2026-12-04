//! `yuyu-graphics` : la bibliothèque graphique du client YuyuFrame sur Horizon, celle qui
//! dessine toute son interface.
//!
//! Conception complète : docs/client-horizon/bibliotheque-graphique.md. En résumé :
//!
//! - le client pousse des **primitives** (rectangle arrondi, texte, image, forme libre, verre,
//!   découpe) dans une **scène**, dans l'ordre de ses calques ;
//! - la scène les trie et les regroupe en séries de même sorte, une série = un appel de dessin
//!   instancié (le modèle de la `Scene` de GPUI) ;
//! - un **moteur** dessine la scène : GPU (wgpu, par le mixin sur PC ou le fork sur mobile),
//!   repli (le `DrawContext` d'Horizon), ou aperçu hors jeu.
//!
//! Cette crate ne dépend jamais de l'API d'Horizon : le moteur de repli vit côté mod et implémente
//! le trait de moteur de la bibliothèque.
