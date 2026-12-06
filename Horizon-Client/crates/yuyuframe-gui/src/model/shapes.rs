//! Des formes fabriquées, au format [`Mesh`] (`UiShapes3D` du client Java) : le pendant des
//! modèles du jeu quand il n'a pas la forme voulue.

use std::f32::consts::FRAC_PI_2;

use super::mesh::{Face, Mesh, Part};

/// Où une tuile ([`rounded_tile`]) lit sa texture, en pixels de l'image.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TileUv {
    /// La zone étalée sur les faces avant et arrière, et sur les biseaux si `bevel` est `None` :
    /// la texture continue jusqu'au bord, comme un bloc aux arêtes arrondies. `[u0, v0, u1, v1]`.
    pub face: [f32; 4],
    /// Un point de couleur unie pour la tranche.
    pub side: [f32; 2],
    /// Un point de couleur unie pour les biseaux (un liseré), ou `None` pour y continuer la face.
    pub bevel: Option<[f32; 2]>,
}

/// Une tuile : un carré aux coins arrondis, épais, aux arêtes avant et arrière biseautées. Centrée
/// sur l'origine, face avant vers +z ; une partie, `tile`. L'éclairage fait le reste : chaque
/// facette du biseau a sa propre orientation, donc sa propre lumière.
///
/// `size` : le côté ; `depth` : l'épaisseur totale ; `radius` : le rayon des coins de la face
/// extérieure ; `bevel` : la largeur du biseau (prise sur la face et sur la tranche) ;
/// `segments` : les facettes par quart de cercle.
pub fn rounded_tile(size: f32, depth: f32, radius: f32, bevel: f32, segments: usize, uv: TileUv) -> Mesh {
    let half = size / 2.0;
    let radius = radius.clamp(0.0, half);
    let bevel = bevel.clamp(0.0, half);
    let z_face = depth / 2.0;
    let z_edge = (z_face - bevel).max(0.0);
    let outer = outline(half, radius, segments);
    let inner = outline(half - bevel, (radius - bevel).max(0.0), segments);
    let n = outer.len();
    let mut tile = Part::new("tile", [0.0; 3]);
    let solid = |p: [f32; 2]| [p; 4];
    let face_uv = |mirror: bool, points: [[f32; 2]; 4]| {
        points.map(|[x, y]| {
            let mut s = x / size + 0.5;
            let t = y / size + 0.5;
            if mirror {
                s = 1.0 - s;
            }
            [uv.face[0] + (uv.face[2] - uv.face[0]) * s, uv.face[1] + (uv.face[3] - uv.face[1]) * t]
        })
    };
    let at = |p: [f32; 2], z: f32| [p[0], p[1], z];
    for i in 0..n {
        let j = (i + 1) % n;
        let (oi, oj, ii, ij) = (outer[i], outer[j], inner[i], inner[j]);
        // Face avant : un éventail depuis le centre ; face arrière, son miroir.
        tile.faces.push(Face {
            corners: [at([0.0, 0.0], z_face), at(ii, z_face), at(ij, z_face), at(ij, z_face)],
            uv: face_uv(false, [[0.0, 0.0], ii, ij, ij]),
        });
        tile.faces.push(Face {
            corners: [at([0.0, 0.0], -z_face), at(ij, -z_face), at(ii, -z_face), at(ii, -z_face)],
            uv: face_uv(true, [[0.0, 0.0], ij, ii, ii]),
        });
        // Biseaux avant et arrière.
        if bevel > 0.0 {
            let front = [at(oi, z_edge), at(oj, z_edge), at(ij, z_face), at(ii, z_face)];
            let back = [at(ii, -z_face), at(ij, -z_face), at(oj, -z_edge), at(oi, -z_edge)];
            match uv.bevel {
                Some(p) => {
                    tile.faces.push(Face { corners: front, uv: solid(p) });
                    tile.faces.push(Face { corners: back, uv: solid(p) });
                }
                None => {
                    tile.faces.push(Face { corners: front, uv: face_uv(false, [oi, oj, ij, ii]) });
                    tile.faces.push(Face { corners: back, uv: face_uv(true, [ii, ij, oj, oi]) });
                }
            }
        }
        // La tranche.
        if z_edge > 0.0 {
            tile.faces.push(Face { corners: [at(oj, z_edge), at(oi, z_edge), at(oi, -z_edge), at(oj, -z_edge)], uv: solid(uv.side) });
        }
    }
    Mesh::new(vec![tile])
}

/// Le contour d'un carré arrondi, dans le sens des aiguilles d'une montre à l'écran (y vers le bas),
/// en partant du coin bas droit.
fn outline(half: f32, radius: f32, segments: usize) -> Vec<[f32; 2]> {
    let per_corner = segments.max(1) + 1;
    let inset = half - radius;
    let centers = [[inset, inset], [-inset, inset], [-inset, -inset], [inset, -inset]];
    let mut points = Vec::with_capacity(4 * per_corner);
    for (corner, c) in centers.iter().enumerate() {
        for s in 0..per_corner {
            let angle = FRAC_PI_2 * corner as f32 + FRAC_PI_2 * s as f32 / (per_corner - 1) as f32;
            points.push([c[0] + radius * angle.cos(), c[1] + radius * angle.sin()]);
        }
    }
    points
}
