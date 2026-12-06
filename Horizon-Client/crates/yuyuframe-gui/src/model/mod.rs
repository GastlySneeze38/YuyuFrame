//! La 3D de l'interface (`UiView3D` et `drawModel` du client Java) : des boîtes texturées — le
//! personnage d'un skin, un bloc — vues sous un angle, rendues **sur le CPU** en une image que la
//! scène dessine comme les autres.
//!
//! Pourquoi pas sur le GPU : l'interface n'en montre jamais plus d'une ou deux, de quelques
//! centaines de pixels, et des boîtes se trient de l'arrière vers l'avant sans tampon de profondeur
//! (algorithme du peintre, faces cachées écartées). Le rendu coûte quelques dixièmes de
//! milliseconde ; un tampon de profondeur et un pipeline de plus coûteraient bien plus à tenir.
//!
//! Repère du modèle : x vers la droite, y vers le bas, z vers celui qui regarde, en pixels de la
//! texture (un pixel du skin = une unité).

use crate::image::Image;

/// Une face : quatre coins (haut-gauche, haut-droite, bas-droite, bas-gauche, vus de dehors) et
/// leur place dans la texture, en pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    pub corners: [[f32; 3]; 4],
    pub uv: [[f32; 2]; 4],
}

/// Une partie du joueur : de, à, uv, uv de la seconde couche.
type Part = ([f32; 3], [f32; 3], [f32; 2], [f32; 2]);

/// Un modèle : des faces.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub faces: Vec<Face>,
}

impl Mesh {
    /// Ajoute une boîte de `from` à `to` (agrandie de `inflate` de chaque côté), dépliée dans la
    /// texture comme les boîtes de Minecraft : à partir de `uv`, le dessus et le dessous en haut,
    /// puis droite, devant, gauche, derrière.
    pub fn cuboid(&mut self, from: [f32; 3], to: [f32; 3], uv: [f32; 2], inflate: f32) {
        let (w, h, d) = (to[0] - from[0], to[1] - from[1], to[2] - from[2]);
        let [x0, y0, z0] = from.map(|v| v - inflate);
        let [x1, y1, z1] = to.map(|v| v + inflate);
        let [u, v] = uv;
        let rect = |u0: f32, v0: f32, uw: f32, vh: f32| [[u0, v0], [u0 + uw, v0], [u0 + uw, v0 + vh], [u0, v0 + vh]];
        let faces = [
            // devant (z1), vu de face
            ([[x0, y0, z1], [x1, y0, z1], [x1, y1, z1], [x0, y1, z1]], rect(u + d, v + d, w, h)),
            // derrière (z0)
            ([[x1, y0, z0], [x0, y0, z0], [x0, y1, z0], [x1, y1, z0]], rect(u + 2.0 * d + w, v + d, w, h)),
            // côté x0 (la droite du personnage, à gauche de l'écran)
            ([[x0, y0, z0], [x0, y0, z1], [x0, y1, z1], [x0, y1, z0]], rect(u, v + d, d, h)),
            // côté x1
            ([[x1, y0, z1], [x1, y0, z0], [x1, y1, z0], [x1, y1, z1]], rect(u + d + w, v + d, d, h)),
            // dessus (y0)
            ([[x0, y0, z0], [x1, y0, z0], [x1, y0, z1], [x0, y0, z1]], rect(u + d, v, w, d)),
            // dessous (y1)
            ([[x0, y1, z1], [x1, y1, z1], [x1, y1, z0], [x0, y1, z0]], rect(u + d + w, v, w, d)),
        ];
        self.faces.extend(faces.into_iter().map(|(corners, uv)| Face { corners, uv }));
    }

    /// Le personnage d'un skin 64 × 64 (bras fins si `slim`), avec sa seconde couche si
    /// `overlay`. Debout, les pieds à y = 32, la tête de y = 0 à 8, centré en x et z.
    pub fn player(slim: bool, overlay: bool) -> Mesh {
        let mut m = Mesh::default();
        let arm = if slim { 3.0 } else { 4.0 };
        // (de, à, uv, uv de la seconde couche)
        let parts: [Part; 6] = [
            ([-4.0, 0.0, -4.0], [4.0, 8.0, 4.0], [0.0, 0.0], [32.0, 0.0]),
            ([-4.0, 8.0, -2.0], [4.0, 20.0, 2.0], [16.0, 16.0], [16.0, 32.0]),
            ([-4.0 - arm, 8.0, -2.0], [-4.0, 20.0, 2.0], [40.0, 16.0], [40.0, 32.0]),
            ([4.0, 8.0, -2.0], [4.0 + arm, 20.0, 2.0], [32.0, 48.0], [48.0, 48.0]),
            ([-4.0, 20.0, -2.0], [0.0, 32.0, 2.0], [0.0, 16.0], [0.0, 32.0]),
            ([0.0, 20.0, -2.0], [4.0, 32.0, 2.0], [16.0, 48.0], [0.0, 48.0]),
        ];
        for (from, to, uv, _) in parts {
            m.cuboid(from, to, uv, 0.0);
        }
        if overlay {
            for (i, (from, to, _, uv)) in parts.into_iter().enumerate() {
                m.cuboid(from, to, uv, if i == 0 { 0.5 } else { 0.25 });
            }
        }
        m
    }
}

/// Où et comment un modèle est montré (`UiView3D`) : il tourne autour de `origin` (roulis, puis
/// lacet, puis tangage), est décalé de `translate` (après rotation), puis projeté, l'œil à
/// `eye_distance` unités devant lui ; `scale` pixels de l'image par unité, centre de l'image en
/// `center`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View3D {
    pub center: [f32; 2],
    pub scale: f32,
    pub origin: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    pub translate: [f32; 3],
    pub eye_distance: f32,
}

impl View3D {
    /// Une vue de face, au centre d'une image `size`, le modèle de hauteur `height` unités tenant
    /// dans 90 % de la hauteur.
    pub fn fit(size: [u32; 2], height: f32, origin: [f32; 3]) -> Self {
        Self {
            center: [size[0] as f32 / 2.0, size[1] as f32 / 2.0],
            scale: size[1] as f32 * 0.9 / height.max(1.0),
            origin,
            yaw: 0.0,
            pitch: 0.0,
            roll: 0.0,
            translate: [0.0; 3],
            eye_distance: 120.0,
        }
    }

    /// Un point du modèle → (x, y en pixels de l'image, profondeur vers l'œil).
    fn project(&self, p: [f32; 3]) -> [f32; 3] {
        let [mut x, mut y, mut z] = [p[0] - self.origin[0], p[1] - self.origin[1], p[2] - self.origin[2]];
        let (s, c) = self.roll.sin_cos();
        (x, y) = (x * c - y * s, x * s + y * c);
        let (s, c) = self.yaw.sin_cos();
        (x, z) = (x * c + z * s, -x * s + z * c);
        let (s, c) = self.pitch.sin_cos();
        (y, z) = (y * c - z * s, y * s + z * c);
        x += self.translate[0];
        y += self.translate[1];
        z += self.translate[2];
        let f = self.eye_distance / (self.eye_distance - z).max(1.0);
        [self.center[0] + x * f * self.scale, self.center[1] + y * f * self.scale, z]
    }
}

/// Le rendu de `mesh`, peint avec `texture` (au plus proche, comme le jeu), vu par `view`, dans une
/// image `size`. Les faces vues de dos sont écartées, les autres peintes de la plus lointaine à la
/// plus proche, un peu plus sombres quand elles ne font pas face (comme l'éclairage du jeu).
pub fn render(mesh: &Mesh, texture: &Image, view: &View3D, size: [u32; 2]) -> Option<Image> {
    let [w, h] = size;
    if w == 0 || h == 0 || w > crate::image::MAX_SIDE || h > crate::image::MAX_SIDE {
        return None;
    }
    let [tw, th] = texture.size();
    let texels = texture.pixels([tw, th])?;
    let mut out = vec![0u8; (w * h * 4) as usize];
    let mut faces: Vec<([[f32; 3]; 4], &Face)> = mesh.faces.iter().map(|f| (f.corners.map(|p| view.project(p)), f)).collect();
    faces.sort_by(|a, b| {
        let za: f32 = a.0.iter().map(|p| p[2]).sum();
        let zb: f32 = b.0.iter().map(|p| p[2]).sum();
        za.total_cmp(&zb)
    });
    for (p, face) in faces {
        // Vue de dos : sens des coins inversé à l'écran (y vers le bas).
        let area = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
        if area <= 0.0 {
            continue;
        }
        // L'éclairage : la face tournée vers l'œil est pleine, une face de biais plus sombre.
        let (e1, e2) = (sub(p[1], p[0]), sub(p[3], p[0]));
        let n = cross(e1, e2);
        let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-6);
        let shade = 0.6 + 0.4 * (n[2] / len).abs();
        for tri in [[0usize, 1, 2], [0, 2, 3]] {
            let (a, b, c) = (p[tri[0]], p[tri[1]], p[tri[2]]);
            let (ua, ub, uc) = (face.uv[tri[0]], face.uv[tri[1]], face.uv[tri[2]]);
            let x0 = a[0].min(b[0]).min(c[0]).floor().max(0.0) as u32;
            let y0 = a[1].min(b[1]).min(c[1]).floor().max(0.0) as u32;
            let x1 = (a[0].max(b[0]).max(c[0]).ceil() as u32).min(w);
            let y1 = (a[1].max(b[1]).max(c[1]).ceil() as u32).min(h);
            let d = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
            if d.abs() < 1e-6 {
                continue;
            }
            for y in y0..y1 {
                for x in x0..x1 {
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    let wb = ((px - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (py - a[1])) / d;
                    let wc = ((b[0] - a[0]) * (py - a[1]) - (px - a[0]) * (b[1] - a[1])) / d;
                    let wa = 1.0 - wb - wc;
                    if wa < -1e-4 || wb < -1e-4 || wc < -1e-4 {
                        continue;
                    }
                    let u = (wa * ua[0] + wb * ub[0] + wc * uc[0]).clamp(0.0, tw as f32 - 0.001) as u32;
                    let v = (wa * ua[1] + wb * ub[1] + wc * uc[1]).clamp(0.0, th as f32 - 0.001) as u32;
                    let src = &texels[((v * tw + u) * 4) as usize..][..4];
                    if src[3] == 0 {
                        continue;
                    }
                    let dst = &mut out[((y * w + x) * 4) as usize..][..4];
                    // Prémultiplié, posé par-dessus ce qui est déjà peint.
                    let a = src[3] as f32 / 255.0;
                    for k in 0..3 {
                        dst[k] = (src[k] as f32 * shade + dst[k] as f32 * (1.0 - a)).round().min(255.0) as u8;
                    }
                    dst[3] = (src[3] as f32 + dst[3] as f32 * (1.0 - a)).round().min(255.0) as u8;
                }
            }
        }
    }
    Image::from_premultiplied_rgba(w, h, out).ok()
}

fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Un skin dont chaque zone a sa couleur : la face de la tête en rouge (8..16, 8..16), le
    /// reste en gris.
    fn skin() -> Image {
        let mut px = vec![0u8; 64 * 64 * 4];
        for y in 0..64 {
            for x in 0..64 {
                let at = (y * 64 + x) * 4;
                let face = (8..16).contains(&x) && (8..16).contains(&y);
                let c = if face { [255, 0, 0, 255] } else { [120, 120, 120, 255] };
                px[at..at + 4].copy_from_slice(&c);
            }
        }
        Image::from_rgba(64, 64, px).unwrap()
    }

    #[test]
    fn de_face_on_voit_le_visage_de_dos_non() {
        let mesh = Mesh::player(false, false);
        assert_eq!(mesh.faces.len(), 36);
        let mut view = View3D::fit([64, 128], 32.0, [0.0, 16.0, 0.0]);
        let front = render(&mesh, &skin(), &view, [64, 128]).unwrap();
        let px = front.pixels([64, 128]).unwrap();
        let at = |p: &[u8], x: usize, y: usize| [p[(y * 64 + x) * 4], p[(y * 64 + x) * 4 + 1], p[(y * 64 + x) * 4 + 3]];
        // Le centre de la tête : rouge (la face, ombrée à peine).
        let head = at(&px, 32, 24);
        assert!(head[0] > 200 && head[1] < 20 && head[2] == 255, "{head:?}");
        assert_eq!(at(&px, 2, 2)[2], 0, "le coin est vide");
        view.yaw = std::f32::consts::PI;
        let back = render(&mesh, &skin(), &view, [64, 128]).unwrap();
        let px = back.pixels([64, 128]).unwrap();
        let head = at(&px, 32, 24);
        assert!(head[0] < 200 && head[2] == 255, "de dos, l'arrière de la tête : {head:?}");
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
