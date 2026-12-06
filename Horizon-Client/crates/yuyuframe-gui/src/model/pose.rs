//! La pose d'un modèle pour une image (`UiModelPose` du client Java, le `setupAnim` du jeu) : les
//! angles et décalages de certaines parties, désignées par leur nom. Une partie non citée garde sa
//! pose au repos.

/// Les angles et décalages posés sur des parties. Réutilisable : on le vide ([`Pose::clear`]) et on
/// le remplit à chaque image ; rien n'est alloué tant que les mêmes parties bougent.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pose {
    rotations: Vec<(String, [f32; 3])>,
    offsets: Vec<(String, [f32; 3])>,
}

impl Pose {
    pub fn new() -> Self {
        Self::default()
    }

    /// Les angles de `part`, en radians autour de x, y, z (appliqués z puis y puis x, comme le
    /// jeu). Ils **remplacent** ceux du repos, comme le jeu écrit `lid.xRot`.
    pub fn rotate(&mut self, part: &str, angles: [f32; 3]) -> &mut Self {
        set(&mut self.rotations, part, angles);
        self
    }

    /// Décale le pivot de `part` (et donc la partie et ses enfants), en unités du modèle.
    pub fn offset(&mut self, part: &str, by: [f32; 3]) -> &mut Self {
        set(&mut self.offsets, part, by);
        self
    }

    /// Remet toutes les parties au repos.
    pub fn clear(&mut self) -> &mut Self {
        self.rotations.clear();
        self.offsets.clear();
        self
    }

    /// Les angles posés pour `part`, ou `None` : la partie garde ceux du repos.
    pub fn rotation_of(&self, part: &str) -> Option<[f32; 3]> {
        self.rotations.iter().find(|(name, _)| name == part).map(|(_, v)| *v)
    }

    /// Le décalage posé pour `part`.
    pub fn offset_of(&self, part: &str) -> Option<[f32; 3]> {
        self.offsets.iter().find(|(name, _)| name == part).map(|(_, v)| *v)
    }
}

fn set(list: &mut Vec<(String, [f32; 3])>, part: &str, value: [f32; 3]) {
    match list.iter_mut().find(|(name, _)| name == part) {
        Some(entry) => entry.1 = value,
        None => list.push((part.to_string(), value)),
    }
}
