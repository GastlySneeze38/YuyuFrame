//! Le modèle : des parties emboîtées, chacune avec son pivot, ses angles au repos et ses faces
//! (`UiModel` du client Java, même structure que les `ModelPart` du jeu).

/// Une face : quatre coins dans l'ordre du tour (un triangle répète son dernier coin) et leur
/// place dans la texture, en pixels. Vue de dehors, les coins tournent dans le sens des aiguilles
/// d'une montre (y vers le bas) : c'est ce qui donne sa normale ([`Face::normal`]) et dit si elle
/// est vue.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    pub corners: [[f32; 3]; 4],
    pub uv: [[f32; 2]; 4],
}

impl Face {
    /// La normale vers l'extérieur, de longueur 1.
    pub fn normal(&self) -> [f32; 3] {
        normal_of(&self.corners)
    }

    /// Le centre des quatre coins.
    pub fn centroid(&self) -> [f32; 3] {
        let c = self.corners;
        [0, 1, 2].map(|k| (c[0][k] + c[1][k] + c[2][k] + c[3][k]) / 4.0)
    }
}

/// Une partie : son nom (pour la poser, [`super::Pose`]), son pivot, ses angles au repos (radians,
/// autour de x, y, z, appliqués comme le jeu : z puis y puis x), ses faces et ses enfants. Les
/// faces sont dans le repère du **modèle au repos** : une partie tourne autour de son pivot, et
/// ses enfants avec elle.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Part {
    pub name: String,
    pub pivot: [f32; 3],
    pub rotation: [f32; 3],
    pub faces: Vec<Face>,
    pub children: Vec<Part>,
}

impl Part {
    pub fn new(name: impl Into<String>, pivot: [f32; 3]) -> Self {
        Self { name: name.into(), pivot, ..Self::default() }
    }

    /// Les angles au repos.
    pub fn rotation(mut self, rotation: [f32; 3]) -> Self {
        self.rotation = rotation;
        self
    }

    /// Ajoute un enfant.
    pub fn child(mut self, child: Part) -> Self {
        self.children.push(child);
        self
    }

    /// La même partie avec une boîte de plus ([`Part::cuboid`]).
    pub fn with_cuboid(mut self, from: [f32; 3], to: [f32; 3], uv: [f32; 2], inflate: f32) -> Self {
        self.cuboid(from, to, uv, inflate);
        self
    }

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

    /// Cette partie et ses descendants, la partie d'abord.
    pub fn walk<'a>(&'a self, out: &mut Vec<&'a Part>) {
        out.push(self);
        for child in &self.children {
            child.walk(out);
        }
    }
}

/// Un modèle : des parties. Repère : x vers la droite, **y vers le bas**, z vers celui qui regarde,
/// en pixels de la texture (un pixel du skin = une unité) — celui des modèles du jeu, donc les
/// angles de leur `setupAnim` s'y recopient tels quels.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Mesh {
    pub parts: Vec<Part>,
}

/// Une partie du joueur : nom, pivot, de, à, uv, uv de la seconde couche.
type PlayerPart = (&'static str, [f32; 3], [f32; 3], [f32; 3], [f32; 2], [f32; 2]);

impl Mesh {
    pub fn new(parts: Vec<Part>) -> Self {
        Self { parts }
    }

    /// Toutes les parties, enfants compris.
    pub fn all_parts(&self) -> Vec<&Part> {
        let mut out = Vec::new();
        for part in &self.parts {
            part.walk(&mut out);
        }
        out
    }

    /// La partie de ce nom, où qu'elle soit.
    pub fn find(&self, name: &str) -> Option<&Part> {
        self.all_parts().into_iter().find(|p| p.name == name)
    }

    /// Le nombre de faces, toutes parties confondues.
    pub fn face_count(&self) -> usize {
        self.all_parts().iter().map(|p| p.faces.len()).sum()
    }

    /// La boîte qui entoure le modèle au repos (sans les angles), `(min, max)` ; pour le centrer
    /// ou caler sa taille sans connaître sa forme.
    pub fn bounds(&self) -> ([f32; 3], [f32; 3]) {
        let mut min = [f32::MAX; 3];
        let mut max = [f32::MIN; 3];
        for part in self.all_parts() {
            for face in &part.faces {
                for c in face.corners {
                    for k in 0..3 {
                        min[k] = min[k].min(c[k]);
                        max[k] = max[k].max(c[k]);
                    }
                }
            }
        }
        if min[0] > max[0] {
            return ([0.0; 3], [0.0; 3]);
        }
        (min, max)
    }

    /// Le personnage d'un skin 64 × 64 (bras fins si `slim`), avec sa seconde couche si
    /// `overlay`. Debout, les pieds à y = 32, la tête de y = 0 à 8, centré en x et z. Six parties
    /// aux pivots du jeu, à poser par leur nom : `head` (le cou), `body`, `right_arm` et
    /// `left_arm` (les épaules ; le bras droit est à gauche de l'écran), `right_leg` et `left_leg`
    /// (les hanches).
    pub fn player(slim: bool, overlay: bool) -> Mesh {
        let arm = if slim { 3.0 } else { 4.0 };
        let shoulder = if slim { 10.5 } else { 10.0 };
        let parts: [PlayerPart; 6] = [
            ("head", [0.0, 8.0, 0.0], [-4.0, 0.0, -4.0], [4.0, 8.0, 4.0], [0.0, 0.0], [32.0, 0.0]),
            ("body", [0.0, 8.0, 0.0], [-4.0, 8.0, -2.0], [4.0, 20.0, 2.0], [16.0, 16.0], [16.0, 32.0]),
            ("right_arm", [-5.0, shoulder, 0.0], [-4.0 - arm, 8.0, -2.0], [-4.0, 20.0, 2.0], [40.0, 16.0], [40.0, 32.0]),
            ("left_arm", [5.0, shoulder, 0.0], [4.0, 8.0, -2.0], [4.0 + arm, 20.0, 2.0], [32.0, 48.0], [48.0, 48.0]),
            ("right_leg", [-1.9, 20.0, 0.0], [-4.0, 20.0, -2.0], [0.0, 32.0, 2.0], [0.0, 16.0], [0.0, 32.0]),
            ("left_leg", [1.9, 20.0, 0.0], [0.0, 20.0, -2.0], [4.0, 32.0, 2.0], [16.0, 48.0], [0.0, 48.0]),
        ];
        let parts = parts
            .into_iter()
            .map(|(name, pivot, from, to, uv, overlay_uv)| {
                let mut part = Part::new(name, pivot).with_cuboid(from, to, uv, 0.0);
                if overlay {
                    part.cuboid(from, to, overlay_uv, if name == "head" { 0.5 } else { 0.25 });
                }
                part
            })
            .collect();
        Mesh { parts }
    }
}

pub(crate) fn sub(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(crate) fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

pub(crate) fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(crate) fn normalize(v: [f32; 3]) -> [f32; 3] {
    let len = dot(v, v).sqrt();
    if len < 1e-9 {
        return [0.0, 0.0, 1.0];
    }
    v.map(|c| c / len)
}

/// La normale de quatre coins tournant dans le sens des aiguilles d'une montre vus de dehors (y vers
/// le bas) : les deux premières arêtes, ou les deux dernières si le début est dégénéré.
pub(crate) fn normal_of(c: &[[f32; 3]; 4]) -> [f32; 3] {
    let n = cross(sub(c[1], c[0]), sub(c[2], c[0]));
    if dot(n, n) > 1e-12 {
        return normalize(n);
    }
    normalize(cross(sub(c[2], c[0]), sub(c[3], c[0])))
}
