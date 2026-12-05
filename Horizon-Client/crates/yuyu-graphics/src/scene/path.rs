//! Les chemins : des droites et des courbes, remplis ou tracés (bouts, jointures, tirets). Pour ce
//! que les formes du quad ne couvrent pas : un graphique, une icône faite de traits, le contour
//! d'un titre ([`crate::text::outline`]).
//!
//! Le moteur GPU les rend en masque par `zeno` (déjà compilé pour les lettres), à la taille exacte
//! de la cible, et les garde tant qu'ils servent : ils sont dessinés comme une image teintée.
//! Le moteur de repli les approche en traits droits.

use std::f32::consts::FRAC_PI_2;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use crate::geometry::Rect;
use crate::paint::Color;

/// Un pas d'un chemin, en pixels d'interface.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PathCmd {
    Move([f32; 2]),
    Line([f32; 2]),
    /// Courbe quadratique : point de contrôle, arrivée.
    Quad([f32; 2], [f32; 2]),
    /// Courbe cubique : deux points de contrôle, arrivée.
    Cubic([f32; 2], [f32; 2], [f32; 2]),
    Close,
}

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// Un chemin. Gardé dans un `Arc` par l'écran tant qu'il ne change pas : le moteur ne le rend
/// qu'une fois par taille.
#[derive(Clone, Debug, PartialEq)]
pub struct Path {
    id: u64,
    commands: Vec<PathCmd>,
}

impl Default for Path {
    fn default() -> Self {
        Self { id: NEXT_ID.fetch_add(1, Ordering::Relaxed), commands: Vec::new() }
    }
}

impl Path {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn id(&self) -> u64 {
        self.id
    }

    pub fn commands(&self) -> &[PathCmd] {
        &self.commands
    }

    pub fn move_to(mut self, p: [f32; 2]) -> Self {
        self.commands.push(PathCmd::Move(p));
        self
    }

    pub fn line_to(mut self, p: [f32; 2]) -> Self {
        self.commands.push(PathCmd::Line(p));
        self
    }

    pub fn quad_to(mut self, c: [f32; 2], p: [f32; 2]) -> Self {
        self.commands.push(PathCmd::Quad(c, p));
        self
    }

    pub fn cubic_to(mut self, c1: [f32; 2], c2: [f32; 2], p: [f32; 2]) -> Self {
        self.commands.push(PathCmd::Cubic(c1, c2, p));
        self
    }

    pub fn close(mut self) -> Self {
        self.commands.push(PathCmd::Close);
        self
    }

    /// Un arc de cercle (centre, rayon, angle de départ, balayage ; radians, 0 vers la droite,
    /// sens des aiguilles d'une montre), en courbes cubiques d'au plus un quart de tour. Commence
    /// par un déplacement si le chemin est vide, sinon par une droite jusqu'au départ.
    pub fn arc(mut self, center: [f32; 2], radius: f32, start: f32, sweep: f32) -> Self {
        let at = |a: f32| [center[0] + radius * a.cos(), center[1] + radius * a.sin()];
        let first = at(start);
        self.commands.push(if self.commands.is_empty() { PathCmd::Move(first) } else { PathCmd::Line(first) });
        let parts = (sweep.abs() / FRAC_PI_2).ceil().max(1.0) as usize;
        let step = sweep / parts as f32;
        // La longueur des poignées d'un arc de `step` radians.
        let k = 4.0 / 3.0 * (step / 4.0).tan() * radius;
        for i in 0..parts {
            let (a0, a1) = (start + step * i as f32, start + step * (i + 1) as f32);
            let (p0, p1) = (at(a0), at(a1));
            let c1 = [p0[0] - k * a0.sin(), p0[1] + k * a0.cos()];
            let c2 = [p1[0] + k * a1.sin(), p1[1] - k * a1.cos()];
            self.commands.push(PathCmd::Cubic(c1, c2, p1));
        }
        self
    }

    /// Un polygone fermé.
    pub fn polygon(points: &[[f32; 2]]) -> Self {
        let mut path = Self::new();
        for (i, p) in points.iter().enumerate() {
            path.commands.push(if i == 0 { PathCmd::Move(*p) } else { PathCmd::Line(*p) });
        }
        path.close()
    }

    /// Le chemin en lignes brisées (une par sous-chemin), chaque courbe coupée en `steps`
    /// morceaux ; le booléen dit si le sous-chemin est fermé.
    pub fn flatten(&self, steps: usize) -> Vec<(Vec<[f32; 2]>, bool)> {
        let steps = steps.max(1);
        let mut out: Vec<(Vec<[f32; 2]>, bool)> = Vec::new();
        let mut last = [0.0, 0.0];
        for cmd in &self.commands {
            match *cmd {
                PathCmd::Move(p) => {
                    out.push((vec![p], false));
                    last = p;
                }
                PathCmd::Line(p) => {
                    if out.is_empty() {
                        out.push((vec![last], false));
                    }
                    out.last_mut().unwrap().0.push(p);
                    last = p;
                }
                PathCmd::Quad(c, p) => {
                    if out.is_empty() {
                        out.push((vec![last], false));
                    }
                    let p0 = last;
                    let line = &mut out.last_mut().unwrap().0;
                    for i in 1..=steps {
                        let t = i as f32 / steps as f32;
                        let u = 1.0 - t;
                        line.push([u * u * p0[0] + 2.0 * u * t * c[0] + t * t * p[0], u * u * p0[1] + 2.0 * u * t * c[1] + t * t * p[1]]);
                    }
                    last = p;
                }
                PathCmd::Cubic(c1, c2, p) => {
                    if out.is_empty() {
                        out.push((vec![last], false));
                    }
                    let p0 = last;
                    let line = &mut out.last_mut().unwrap().0;
                    for i in 1..=steps {
                        let t = i as f32 / steps as f32;
                        let u = 1.0 - t;
                        let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
                        line.push([a * p0[0] + b * c1[0] + c * c2[0] + d * p[0], a * p0[1] + b * c1[1] + c * c2[1] + d * p[1]]);
                    }
                    last = p;
                }
                PathCmd::Close => {
                    if let Some((line, closed)) = out.last_mut() {
                        *closed = true;
                        last = line[0];
                    }
                }
            }
        }
        out
    }

    /// Le rectangle qui contient tous les points (contrôles compris).
    pub fn bounds(&self) -> Rect {
        let (mut x0, mut y0, mut x1, mut y1) = (f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY);
        let mut add = |p: [f32; 2]| {
            x0 = x0.min(p[0]);
            y0 = y0.min(p[1]);
            x1 = x1.max(p[0]);
            y1 = y1.max(p[1]);
        };
        for cmd in &self.commands {
            match *cmd {
                PathCmd::Move(p) | PathCmd::Line(p) => add(p),
                PathCmd::Quad(c, p) => {
                    add(c);
                    add(p);
                }
                PathCmd::Cubic(a, b, p) => {
                    add(a);
                    add(b);
                    add(p);
                }
                PathCmd::Close => {}
            }
        }
        if x0 > x1 { Rect::new(0.0, 0.0, 0.0, 0.0) } else { Rect::new(x0, y0, x1 - x0, y1 - y0) }
    }
}

/// Le bout d'un trait.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Cap {
    #[default]
    Butt,
    Square,
    Round,
}

/// La jointure de deux segments d'un trait.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Join {
    #[default]
    Miter,
    Bevel,
    Round,
}

/// Remplir ou tracer.
#[derive(Clone, Debug, PartialEq)]
pub enum PathStyle {
    /// Rempli, règle « non nul » (`even_odd` : pair-impair, pour les trous).
    Fill { even_odd: bool },
    /// Tracé de `width` pixels d'interface ; `dash` = longueurs alternées trait, vide, … et leur
    /// décalage.
    Stroke { width: f32, cap: Cap, join: Join, dash: Option<(Vec<f32>, f32)> },
}

impl PathStyle {
    pub fn fill() -> Self {
        PathStyle::Fill { even_odd: false }
    }

    pub fn stroke(width: f32) -> Self {
        PathStyle::Stroke { width, cap: Cap::Butt, join: Join::Miter, dash: None }
    }

    pub fn round(self) -> Self {
        match self {
            PathStyle::Stroke { width, dash, .. } => PathStyle::Stroke { width, cap: Cap::Round, join: Join::Round, dash },
            other => other,
        }
    }

    pub fn dashed(self, dashes: &[f32], offset: f32) -> Self {
        match self {
            PathStyle::Stroke { width, cap, join, .. } => PathStyle::Stroke { width, cap, join, dash: Some((dashes.to_vec(), offset)) },
            other => other,
        }
    }

    /// Ce que le tracé déborde du chemin (pour la découpe et le regroupement).
    pub fn reach(&self) -> f32 {
        match self {
            PathStyle::Fill { .. } => 1.0,
            // Une jointure en pointe peut déborder de plusieurs largeurs (limite de zeno : 4).
            PathStyle::Stroke { width, join, .. } => width * if *join == Join::Miter { 2.0 } else { 0.5 } + 1.0,
        }
    }
}

/// Un chemin dans la scène : décalé de `at`, avec son style et sa couleur.
#[derive(Clone, Debug)]
pub struct PathRun {
    pub path: Arc<Path>,
    pub at: [f32; 2],
    pub style: PathStyle,
    pub color: Color,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_quart_de_cercle_reste_sur_le_cercle() {
        let path = Path::new().arc([0.0, 0.0], 10.0, 0.0, FRAC_PI_2);
        let lines = path.flatten(16);
        assert_eq!(lines.len(), 1);
        for p in &lines[0].0 {
            let r = (p[0] * p[0] + p[1] * p[1]).sqrt();
            assert!((r - 10.0).abs() < 0.01, "{p:?} à {r}");
        }
        let end = lines[0].0.last().unwrap();
        assert!(end[0].abs() < 1e-4 && (end[1] - 10.0).abs() < 1e-4, "un quart de tour vers le bas : {end:?}");
    }

    #[test]
    fn un_polygone_est_ferme_et_a_ses_bornes() {
        let path = Path::polygon(&[[0.0, 0.0], [10.0, 0.0], [5.0, 8.0]]);
        let lines = path.flatten(1);
        assert!(lines[0].1);
        assert_eq!(path.bounds(), Rect::new(0.0, 0.0, 10.0, 8.0));
        assert_ne!(Path::new().id(), Path::new().id());
    }
}
