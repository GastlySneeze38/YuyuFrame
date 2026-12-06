//! La vue et le rendu : les faces posées, tournées, projetées, triées de la plus lointaine à la
//! plus proche, et peintes pixel par pixel avec leur lumière.

use super::light::Lighting;
use super::mesh::{dot, normal_of, normalize, Face, Mesh, Part};
use super::pose::Pose;
use crate::image::Image;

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

    /// Une vue de face qui fait tenir tout `mesh` (au repos) dans 90 % de l'image, centré.
    pub fn fit_mesh(size: [u32; 2], mesh: &Mesh) -> Self {
        let (min, max) = mesh.bounds();
        let extent = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
        let origin = [0, 1, 2].map(|k| (min[k] + max[k]) / 2.0);
        // Ce qui tourne doit tenir sous tous les angles : la plus grande diagonale.
        let reach = (extent[0] * extent[0] + extent[1] * extent[1] + extent[2] * extent[2]).sqrt().max(1.0);
        let mut view = Self::fit(size, reach, origin);
        view.scale = (size[0].min(size[1]) as f32 * 0.9 / reach).max(0.0001);
        view
    }

    /// Un vecteur tourné comme la vue (sans décalage).
    fn turn(&self, v: [f32; 3]) -> [f32; 3] {
        let [mut x, mut y, mut z] = v;
        let (s, c) = self.roll.sin_cos();
        (x, y) = (x * c - y * s, x * s + y * c);
        let (s, c) = self.yaw.sin_cos();
        (x, z) = (x * c + z * s, -x * s + z * c);
        let (s, c) = self.pitch.sin_cos();
        (y, z) = (y * c - z * s, y * s + z * c);
        [x, y, z]
    }

    /// Un point du modèle → le repère de la vue (avant la perspective).
    fn view_point(&self, p: [f32; 3]) -> [f32; 3] {
        let [x, y, z] = self.turn([p[0] - self.origin[0], p[1] - self.origin[1], p[2] - self.origin[2]]);
        [x + self.translate[0], y + self.translate[1], z + self.translate[2]]
    }

    /// Un point de la vue → (x, y en pixels de l'image, facteur de perspective).
    fn screen_point(&self, v: [f32; 3]) -> [f32; 3] {
        let f = self.eye_distance / (self.eye_distance - v[2]).max(1.0);
        [self.center[0] + v[0] * f * self.scale, self.center[1] + v[1] * f * self.scale, f]
    }
}

/// Une transformation affine : `m · p + t`.
#[derive(Clone, Copy)]
struct Affine {
    m: [[f32; 3]; 3],
    t: [f32; 3],
}

impl Affine {
    const IDENTITY: Affine = Affine { m: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], t: [0.0; 3] };

    fn apply(&self, p: [f32; 3]) -> [f32; 3] {
        let m = &self.m;
        [0, 1, 2].map(|r| m[r][0] * p[0] + m[r][1] * p[1] + m[r][2] * p[2] + self.t[r])
    }

    /// `self` après `inner` : `self(inner(p))`.
    fn then_inner(&self, inner: &Affine) -> Affine {
        let (a, b) = (&self.m, &inner.m);
        let m = [0, 1, 2].map(|r| [0, 1, 2].map(|c| a[r][0] * b[0][c] + a[r][1] * b[1][c] + a[r][2] * b[2][c]));
        let t = self.apply(inner.t);
        Affine { m, t }
    }

    /// Tourner de `angles` (z puis y puis x, comme le jeu : `R = Rz · Ry · Rx`) autour de `pivot`,
    /// puis décaler de `offset`.
    fn around(pivot: [f32; 3], angles: [f32; 3], offset: [f32; 3]) -> Affine {
        let (sx, cx) = angles[0].sin_cos();
        let (sy, cy) = angles[1].sin_cos();
        let (sz, cz) = angles[2].sin_cos();
        let rx = [[1.0, 0.0, 0.0], [0.0, cx, -sx], [0.0, sx, cx]];
        let ry = [[cy, 0.0, sy], [0.0, 1.0, 0.0], [-sy, 0.0, cy]];
        let rz = [[cz, -sz, 0.0], [sz, cz, 0.0], [0.0, 0.0, 1.0]];
        let rot = |m| Affine { m, t: [0.0; 3] };
        let r = rot(rz).then_inner(&rot(ry)).then_inner(&rot(rx));
        let turned = r.apply(pivot);
        Affine { m: r.m, t: [0, 1, 2].map(|k| pivot[k] + offset[k] - turned[k]) }
    }
}

/// Une face prête à peindre.
struct Placed<'a> {
    screen: [[f32; 3]; 4],
    model: [[f32; 3]; 4],
    face: &'a Face,
    view_normal: [f32; 3],
    model_normal: [f32; 3],
    depth: f32,
}

/// Le rendu de `mesh` au repos, peint avec `texture` (au plus proche, comme le jeu), vu par `view`,
/// dans une image `size`, avec la lumière par défaut ([`Lighting::facing`]).
pub fn render(mesh: &Mesh, texture: &Image, view: &View3D, size: [u32; 2]) -> Option<Image> {
    render_posed(mesh, texture, view, size, &Pose::default(), &Lighting::default())
}

/// Le rendu de `mesh` posé par `pose` et éclairé par `lighting`. Les faces vues de dos sont
/// écartées, les autres peintes de la plus lointaine à la plus proche (le centre de la face
/// entière : exact pour des volumes convexes comme ceux du jeu), la texture en perspective juste.
pub fn render_posed(mesh: &Mesh, texture: &Image, view: &View3D, size: [u32; 2], pose: &Pose, lighting: &Lighting) -> Option<Image> {
    let [w, h] = size;
    if w == 0 || h == 0 || w > crate::image::MAX_SIDE || h > crate::image::MAX_SIDE {
        return None;
    }
    let [tw, th] = texture.size();
    let texels = texture.pixels([tw, th])?;
    let mut faces = Vec::with_capacity(mesh.face_count());
    for part in &mesh.parts {
        place(part, &Affine::IDENTITY, pose, view, &mut faces);
    }
    faces.sort_by(|a, b| a.depth.total_cmp(&b.depth));
    let points = lighting.has_points();
    let mut out = vec![0u8; (w * h * 4) as usize];
    for placed in faces {
        let p = placed.screen;
        let area = |a: usize, b: usize, c: usize| (p[b][0] - p[a][0]) * (p[c][1] - p[a][1]) - (p[c][0] - p[a][0]) * (p[b][1] - p[a][1]);
        // Vue de dos : sens des coins inversé à l'écran (y vers le bas).
        if area(0, 1, 2) + area(0, 2, 3) <= 0.0 {
            continue;
        }
        let face_light = lighting.at(placed.view_normal, placed.model_normal, placed.face.centroid(), false);
        for tri in [[0usize, 1, 2], [0, 2, 3]] {
            let (a, b, c) = (p[tri[0]], p[tri[1]], p[tri[2]]);
            let d = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
            if d.abs() < 1e-6 {
                continue;
            }
            let uv = tri.map(|k| placed.face.uv[k]);
            let model = tri.map(|k| placed.model[k]);
            let x0 = a[0].min(b[0]).min(c[0]).floor().max(0.0) as u32;
            let y0 = a[1].min(b[1]).min(c[1]).floor().max(0.0) as u32;
            let x1 = (a[0].max(b[0]).max(c[0]).ceil().max(0.0) as u32).min(w);
            let y1 = (a[1].max(b[1]).max(c[1]).ceil().max(0.0) as u32).min(h);
            for y in y0..y1 {
                for x in x0..x1 {
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    let wb = ((px - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (py - a[1])) / d;
                    let wc = ((b[0] - a[0]) * (py - a[1]) - (px - a[0]) * (b[1] - a[1])) / d;
                    let wa = 1.0 - wb - wc;
                    if wa < -1e-4 || wb < -1e-4 || wc < -1e-4 {
                        continue;
                    }
                    // Perspective juste : les poids divisés par la profondeur.
                    let (pa, pb, pc) = (wa * a[2], wb * b[2], wc * c[2]);
                    let sum = (pa + pb + pc).max(1e-9);
                    let mix2 = |k: usize, v: &[[f32; 2]; 3]| (pa * v[0][k] + pb * v[1][k] + pc * v[2][k]) / sum;
                    let u = mix2(0, &uv).clamp(0.0, tw as f32 - 0.001) as u32;
                    let v = mix2(1, &uv).clamp(0.0, th as f32 - 0.001) as u32;
                    let src = &texels[((v * tw + u) * 4) as usize..][..4];
                    if src[3] == 0 {
                        continue;
                    }
                    let light = if points {
                        let pos = [0, 1, 2].map(|k| (pa * model[0][k] + pb * model[1][k] + pc * model[2][k]) / sum);
                        lighting.at(placed.view_normal, placed.model_normal, pos, true)
                    } else {
                        face_light
                    };
                    let dst = &mut out[((y * w + x) * 4) as usize..][..4];
                    // Prémultiplié, posé par-dessus ce qui est déjà peint ; au-delà de 1, la lumière
                    // éclaircit dans sa couleur.
                    let alpha = src[3] as f32;
                    let a = alpha / 255.0;
                    for k in 0..3 {
                        let lit = src[k] as f32 * light[k].min(1.0) + (light[k] - 1.0).max(0.0) * alpha;
                        dst[k] = (lit + dst[k] as f32 * (1.0 - a)).round().clamp(0.0, 255.0) as u8;
                    }
                    dst[3] = (alpha + dst[3] as f32 * (1.0 - a)).round().min(255.0) as u8;
                }
            }
        }
    }
    Image::from_premultiplied_rgba(w, h, out).ok()
}

/// Les faces de `part` et de ses enfants, posées et projetées.
fn place<'a>(part: &'a Part, parent: &Affine, pose: &Pose, view: &View3D, out: &mut Vec<Placed<'a>>) {
    let angles = pose.rotation_of(&part.name).unwrap_or(part.rotation);
    let offset = pose.offset_of(&part.name).unwrap_or([0.0; 3]);
    let local = Affine::around(part.pivot, angles, offset);
    let transform = parent.then_inner(&local);
    for face in &part.faces {
        let model = face.corners.map(|c| transform.apply(c));
        let model_normal = normal_of(&model);
        let in_view = model.map(|c| view.view_point(c));
        let screen = in_view.map(|v| view.screen_point(v));
        let depth = in_view.iter().map(|v| v[2]).sum::<f32>();
        let view_normal = normalize(view.turn(model_normal));
        debug_assert!(dot(view_normal, view_normal) > 0.5);
        out.push(Placed { screen, model, face, view_normal, model_normal, depth });
    }
    for child in &part.children {
        place(child, &transform, pose, view, out);
    }
}
