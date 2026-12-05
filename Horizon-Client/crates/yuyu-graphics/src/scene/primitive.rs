//! Les sortes de primitives. Une primitive nouvelle (forme libre) s'ajoute ici, avec son fichier
//! dans `scene/`, son dessin dans `engine/gpu/kinds/` et son pendant dans le repli.

use super::{Clip, Glass, ImageQuad, LayerStyle, Quad, TextRun};

/// Une primitive de la scène.
#[derive(Clone, Debug)]
pub enum Primitive {
    Quad(Quad),
    Text(TextRun),
    Image(ImageQuad),
    Glass(Glass),
    /// Ce qui suit, jusqu'au [`Primitive::ClipPop`] correspondant, est découpé à cette découpe
    /// (posée dans la découpe en cours, [`Clip::within`]).
    ClipPush(Clip),
    ClipPop,
    /// Ce qui suit, jusqu'au [`Primitive::LayerPop`] correspondant, forme un calque
    /// ([`super::Scene::push_layer`]), avec son opacité et sa transformation.
    LayerPush(LayerStyle),
    LayerPop,
}
