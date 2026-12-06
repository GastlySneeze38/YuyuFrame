//! La 3D de l'interface (`UiModel`, `UiModelPose`, `UiLighting`, `UiShapes3D`, `UiView3D` et
//! `drawModel` du client Java) : des parties texturées — le personnage d'un skin, un coffre, une
//! tuile de rang — posées, éclairées, vues sous un angle, rendues **sur le CPU** en une image que
//! la scène dessine comme les autres.
//!
//! - [`Mesh`] : des [`Part`]s emboîtées (pivot, angles au repos, faces, enfants), comme les
//!   `ModelPart` du jeu ; [`Mesh::player`] (six parties à poser), [`rounded_tile`] ;
//! - [`Pose`] : les angles et décalages de certaines parties pour une image ;
//! - [`Lighting`] : ambiante, directionnelles fixes à l'écran, ponctuelles attachées au modèle ;
//! - [`View3D`] et [`render_posed`] (ou [`render`], au repos et sous la lumière par défaut).
//!
//! Pourquoi pas sur le GPU : l'interface n'en montre jamais plus d'une ou deux, de quelques
//! centaines de pixels, et des volumes convexes se trient de l'arrière vers l'avant sans tampon de
//! profondeur (algorithme du peintre, faces cachées écartées). **À refaire seulement quand la pose
//! change** : 0,3 ms en 64 × 128, 1,9 ms en 160 × 320 pour le joueur à deux couches. Une grande
//! animation à chaque image demanderait une sorte « maillage » au moteur GPU.
//!
//! Repère du modèle : x vers la droite, y vers le bas, z vers celui qui regarde, en pixels de la
//! texture (un pixel du skin = une unité) — celui des modèles du jeu.

mod light;
mod mesh;
mod pose;
mod render;
mod shapes;

pub use light::{Light, Lighting};
pub use mesh::{Face, Mesh, Part};
pub use pose::Pose;
pub use render::{render, render_posed, View3D};
pub use shapes::{rounded_tile, TileUv};

#[cfg(test)]
mod tests {
    use std::f32::consts::{FRAC_PI_2, PI};

    use super::mesh::{dot, sub};
    use super::*;
    use crate::image::Image;

    /// Un skin dont chaque zone a sa couleur : la face de la tête en rouge (8..16, 8..16), le
    /// reste en gris.
    fn skin() -> Image {
        texture(64, 64, |x, y| if (8..16).contains(&x) && (8..16).contains(&y) { [255, 0, 0, 255] } else { [120, 120, 120, 255] })
    }

    fn texture(w: u32, h: u32, f: impl Fn(u32, u32) -> [u8; 4]) -> Image {
        let mut px = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            for x in 0..w {
                px.extend_from_slice(&f(x, y));
            }
        }
        Image::from_rgba(w, h, px).unwrap()
    }

    /// (r, g, a) d'un pixel d'une image rendue.
    fn at(image: &Image, size: [u32; 2], x: u32, y: u32) -> [u8; 3] {
        let px = image.pixels(size).unwrap();
        let i = ((y * size[0] + x) * 4) as usize;
        [px[i], px[i + 1], px[i + 3]]
    }

    /// Chaque face d'un volume convexe a sa normale qui s'éloigne de son centre.
    fn outward(mesh: &Mesh, center: impl Fn(&Part) -> [f32; 3]) {
        for part in mesh.all_parts() {
            let c = center(part);
            for face in &part.faces {
                let n = face.normal();
                assert!(dot(n, sub(face.centroid(), c)) > 0.0, "{} : {face:?}", part.name);
            }
        }
    }

    #[test]
    fn de_face_on_voit_le_visage_de_dos_non() {
        let mesh = Mesh::player(false, false);
        assert_eq!(mesh.face_count(), 36);
        assert_eq!(mesh.parts.len(), 6);
        let mut view = View3D::fit([64, 128], 32.0, [0.0, 16.0, 0.0]);
        let front = render(&mesh, &skin(), &view, [64, 128]).unwrap();
        // Le centre de la tête : rouge (la face, ombrée à peine).
        let head = at(&front, [64, 128], 32, 24);
        assert!(head[0] > 200 && head[1] < 20 && head[2] == 255, "{head:?}");
        assert_eq!(at(&front, [64, 128], 2, 2)[2], 0, "le coin est vide");
        view.yaw = PI;
        let back = render(&mesh, &skin(), &view, [64, 128]).unwrap();
        let head = at(&back, [64, 128], 32, 24);
        assert!(head[0] < 200 && head[2] == 255, "de dos, l'arrière de la tête : {head:?}");
    }

    #[test]
    fn les_faces_regardent_dehors() {
        let box_center = |part: &Part| {
            let (mut min, mut max) = ([f32::MAX; 3], [f32::MIN; 3]);
            for f in &part.faces {
                for c in f.corners {
                    for k in 0..3 {
                        min[k] = min[k].min(c[k]);
                        max[k] = max[k].max(c[k]);
                    }
                }
            }
            [0, 1, 2].map(|k| (min[k] + max[k]) / 2.0)
        };
        outward(&Mesh::player(true, false), box_center);
        let uv = TileUv { face: [0.0, 0.0, 16.0, 16.0], side: [20.0, 2.0], bevel: Some([24.0, 2.0]) };
        let tile = rounded_tile(32.0, 8.0, 8.0, 2.0, 4, uv);
        outward(&tile, |_| [0.0; 3]);
        assert!(tile.face_count() > 40);
    }

    #[test]
    fn une_pose_tourne_une_partie_et_pas_les_autres() {
        let mesh = Mesh::player(false, false);
        let view = View3D::fit([64, 128], 32.0, [0.0, 16.0, 0.0]);
        let mut pose = Pose::new();
        pose.rotate("head", [0.0, PI, 0.0]);
        let image = render_posed(&mesh, &skin(), &view, [64, 128], &pose, &Lighting::default()).unwrap();
        let head = at(&image, [64, 128], 32, 24);
        assert!(head[0] < 200 && head[2] == 255, "la tête tournée montre sa nuque : {head:?}");
        let body = at(&image, [64, 128], 32, 60);
        assert_eq!(body[2], 255, "le corps reste en place");
        // Un bras levé devant (rotation autour de x) sort de son emplacement au repos.
        pose.clear().rotate("right_arm", [-FRAC_PI_2, 0.0, 0.0]);
        let raised = render_posed(&mesh, &skin(), &view, [64, 128], &pose, &Lighting::default()).unwrap();
        let rest = render(&mesh, &skin(), &view, [64, 128]).unwrap();
        // Le bas du bras droit au repos (à gauche de l'écran, vers y = 18 unités).
        let low_arm = |img: &Image| at(img, [64, 128], 12, 70)[2];
        assert_eq!(low_arm(&rest), 255);
        assert_eq!(low_arm(&raised), 0, "le bras levé a quitté le bas");
        assert_eq!(pose.offset_of("right_arm"), None);
    }

    #[test]
    fn la_lumiere_assombrit_eclaire_et_brille() {
        let mesh = Mesh::new(vec![Part::new("cube", [0.0; 3]).with_cuboid([-8.0; 3], [8.0; 3], [0.0, 0.0], 0.0)]);
        let tex = texture(64, 64, |_, _| [100, 100, 100, 255]);
        let view = View3D::fit_mesh([64, 64], &mesh);
        let pose = Pose::new();
        let lit = |l: &Lighting| at(&render_posed(&mesh, &tex, &view, [64, 64], &pose, l).unwrap(), [64, 64], 32, 32)[0];
        assert_eq!(lit(&Lighting::flat()), 100);
        assert_eq!(lit(&Lighting::flat().ambient([0.5; 3])), 50);
        // Une lumière de face au-delà de 1 : la face brille au-dessus de sa texture.
        let bright = lit(&Lighting::flat().directional([0.0, 0.0, 1.0], [1.0; 3], 1.0));
        assert!(bright > 200, "{bright}");
        // Une lumière de dos n'éclaire pas la face avant.
        assert_eq!(lit(&Lighting::flat().ambient([0.5; 3]).directional([0.0, 0.0, -1.0], [1.0; 3], 1.0)), 50);
        // Ponctuelle : plus forte près d'elle (au centre de la face avant) que loin (au coin).
        let point = Lighting::flat().ambient([0.3; 3]).point([0.0, 0.0, 10.0], [1.0; 3], 1.0, 14.0);
        let image = render_posed(&mesh, &tex, &view, [64, 64], &pose, &point).unwrap();
        let near = at(&image, [64, 64], 32, 32)[0];
        let far = at(&image, [64, 64], 22, 22)[0];
        assert!(near > far + 20, "{near} {far}");
    }

    #[test]
    fn la_tuile_montre_sa_face_et_sa_tranche() {
        // Face rouge à gauche de la texture, tranche verte, liseré bleu.
        let tex = texture(32, 16, |x, _| match x {
            0..=15 => [255, 0, 0, 255],
            16..=23 => [0, 255, 0, 255],
            _ => [0, 0, 255, 255],
        });
        let uv = TileUv { face: [0.0, 0.0, 16.0, 16.0], side: [20.0, 8.0], bevel: Some([28.0, 8.0]) };
        let tile = rounded_tile(32.0, 12.0, 6.0, 2.0, 4, uv);
        let mut view = View3D::fit_mesh([64, 64], &tile);
        let flat = Lighting::flat();
        let show = |view: &View3D| render_posed(&tile, &tex, view, [64, 64], &Pose::new(), &flat).unwrap();
        let front = at(&show(&view), [64, 64], 32, 32);
        assert!(front[0] > 240 && front[1] < 10, "face : {front:?}");
        view.yaw = PI;
        let back = at(&show(&view), [64, 64], 32, 32);
        assert!(back[0] > 240, "l'arrière porte aussi la face : {back:?}");
        view.yaw = FRAC_PI_2;
        let side = at(&show(&view), [64, 64], 32, 32);
        assert!(side[1] > 240 && side[0] < 10, "de côté, la tranche : {side:?}");
    }

    #[test]
    #[ignore = "mesure"]
    fn mesure_du_rendu_3d() {
        let mesh = Mesh::player(false, true);
        let texture = skin();
        for size in [[64u32, 128u32], [160, 320], [320, 640]] {
            let mut view = View3D::fit(size, 32.0, [0.0, 16.0, 0.0]);
            let started = std::time::Instant::now();
            for i in 0..20 {
                view.yaw = i as f32 * 0.1;
                render(&mesh, &texture, &view, size).unwrap();
            }
            let ms = started.elapsed().as_secs_f64() * 1000.0 / 20.0;
            eprintln!("joueur à deux couches en {}×{} : {ms:.2} ms par image", size[0], size[1]);
        }
    }
}
