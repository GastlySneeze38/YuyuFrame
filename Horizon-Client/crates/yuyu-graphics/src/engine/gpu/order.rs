//! L'ordre de dessin calculé par chevauchement (le modèle de la `Scene` de GPUI).
//!
//! Chaque élément reçoit un **numéro d'ordre** : le plus grand numéro parmi les éléments déjà
//! placés qu'il recouvre, plus un. Deux éléments de même numéro ne se touchent donc pas : on peut
//! les dessiner dans n'importe quel ordre, et en particulier dans le même appel de dessin que les
//! autres éléments de leur sorte. Ce qui se chevauche garde l'ordre où il a été poussé : le résultat
//! est exactement celui du dessin dans l'ordre de la scène.
//!
//! Les rectangles sont en **pixels de la cible**, et couvrent tous les pixels que l'élément peut
//! toucher (anticrénelage et ombre compris) : deux éléments qui ne partagent aucun pixel peuvent
//! changer d'ordre sans que rien ne change à l'écran.
//!
//! La recherche passe par une grille : chaque case retient les éléments qui la touchent et le plus
//! grand numéro qu'elle a vu, ce qui permet de sauter les cases qui ne peuvent rien changer.

/// Un rectangle en pixels de la cible : `x0, y0, x1, y1`, le bord droit et le bas exclus.
pub type PxRect = [u32; 4];

/// Le rectangle vide.
pub const EMPTY: PxRect = [0, 0, 0, 0];

pub fn is_empty(r: PxRect) -> bool {
    r[0] >= r[2] || r[1] >= r[3]
}

pub fn intersect(a: PxRect, b: PxRect) -> PxRect {
    let r = [a[0].max(b[0]), a[1].max(b[1]), a[2].min(b[2]), a[3].min(b[3])];
    if is_empty(r) { EMPTY } else { r }
}

pub fn union(a: PxRect, b: PxRect) -> PxRect {
    if is_empty(a) {
        return b;
    }
    if is_empty(b) {
        return a;
    }
    [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]
}

fn overlaps(a: PxRect, b: PxRect) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

/// Un rectangle en pixels d'interface, agrandi de `grow` pixels d'interface, en pixels de la cible
/// (arrondi vers l'extérieur, borné à la cible).
pub fn to_pixels(x: f32, y: f32, w: f32, h: f32, grow: f32, scale: f32, size: [u32; 2]) -> PxRect {
    let clamp = |v: f32, max: u32| if v.is_nan() { 0 } else { (v.max(0.0) as u32).min(max) };
    let r = [
        clamp(((x - grow) * scale).floor(), size[0]),
        clamp(((y - grow) * scale).floor(), size[1]),
        clamp(((x + w + grow) * scale).ceil(), size[0]),
        clamp(((y + h + grow) * scale).ceil(), size[1]),
    ];
    if is_empty(r) { EMPTY } else { r }
}

#[derive(Clone, Default)]
struct Cell {
    /// Le plus grand numéro des éléments qui touchent la case.
    max: u32,
    /// Les éléments qui la touchent, recopiés ici (rectangle et numéro) : la recherche lit une
    /// seule liste contiguë.
    items: Vec<(PxRect, u32)>,
}

/// Les éléments déjà placés dans l'image, et leurs numéros.
#[derive(Default)]
pub struct Orders {
    cell: u32,
    cols: u32,
    rows: u32,
    cells: Vec<Cell>,
}

impl Orders {
    /// Une image nouvelle, de `size` pixels. La mémoire est gardée d'une image à l'autre.
    pub fn reset(&mut self, size: [u32; 2]) {
        // Au plus une centaine de cases de côté : un grand panneau n'en touche pas des milliers.
        let cell = (size[0].max(size[1]) / 96).max(16);
        let cols = size[0].div_ceil(cell).max(1);
        let rows = size[1].div_ceil(cell).max(1);
        if (cell, cols, rows) != (self.cell, self.cols, self.rows) {
            self.cell = cell;
            self.cols = cols;
            self.rows = rows;
            self.cells = vec![Cell::default(); (cols * rows) as usize];
        } else {
            for cell in &mut self.cells {
                cell.max = 0;
                cell.items.clear();
            }
        }
    }

    fn span(&self, r: PxRect) -> (std::ops::Range<u32>, std::ops::Range<u32>) {
        let x = (r[0] / self.cell).min(self.cols - 1)..((r[2] - 1) / self.cell).min(self.cols - 1) + 1;
        let y = (r[1] / self.cell).min(self.rows - 1)..((r[3] - 1) / self.cell).min(self.rows - 1) + 1;
        (x, y)
    }

    /// Le numéro qu'aurait un élément couvrant `r` : un de plus que tout ce qu'il recouvre.
    pub fn next(&self, r: PxRect) -> u32 {
        if is_empty(r) || self.cells.is_empty() {
            return 1;
        }
        let mut best = 0;
        let (xs, ys) = self.span(r);
        for cy in ys {
            for cx in xs.clone() {
                let cell = &self.cells[(cy * self.cols + cx) as usize];
                if cell.max <= best {
                    continue;
                }
                for &(other, order) in &cell.items {
                    if order > best && overlaps(other, r) {
                        best = order;
                    }
                }
            }
        }
        best + 1
    }

    /// Retient un élément de numéro `order` couvrant `r`.
    pub fn insert(&mut self, r: PxRect, order: u32) {
        if is_empty(r) || self.cells.is_empty() {
            return;
        }
        let (xs, ys) = self.span(r);
        for cy in ys {
            for cx in xs.clone() {
                let cell = &mut self.cells[(cy * self.cols + cx) as usize];
                cell.items.push((r, order));
                cell.max = cell.max.max(order);
            }
        }
    }

    /// Place un élément : son numéro, retenu pour les suivants.
    pub fn place(&mut self, r: PxRect) -> u32 {
        let order = self.next(r);
        self.insert(r, order);
        order
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ce_qui_ne_se_touche_pas_partage_un_numero() {
        let mut orders = Orders::default();
        orders.reset([640, 360]);
        let panel = orders.place([0, 0, 300, 300]);
        let label = orders.place([10, 10, 100, 30]);
        let other_label = orders.place([10, 50, 100, 70]);
        let far = orders.place([400, 10, 500, 30]);
        let over = orders.place([50, 20, 200, 60]);
        assert_eq!((panel, label, other_label, far), (1, 2, 2, 1));
        assert_eq!(over, 3, "par-dessus les deux libellés");
    }

    #[test]
    fn des_bords_qui_se_touchent_ne_se_chevauchent_pas() {
        let mut orders = Orders::default();
        orders.reset([100, 100]);
        assert_eq!(orders.place([0, 0, 10, 10]), 1);
        assert_eq!(orders.place([10, 0, 20, 10]), 1);
        assert_eq!(orders.place([9, 9, 11, 11]), 2);
    }

    #[test]
    fn beaucoup_de_petits_elements() {
        let mut orders = Orders::default();
        orders.reset([1280, 720]);
        let background = orders.place([0, 0, 1280, 720]);
        // Un damier au pixel : aucune case ne touche l'autre.
        for y in 0..64u32 {
            for x in 0..64u32 {
                if (x + y) % 2 == 0 {
                    assert_eq!(orders.place([100 + x, 100 + y, 101 + x, 101 + y]), background + 1);
                }
            }
        }
    }

    #[test]
    fn rectangles_en_pixels() {
        assert_eq!(to_pixels(1.2, 2.0, 3.0, 1.0, 0.0, 2.0, [100, 100]), [2, 4, 9, 6]);
        assert_eq!(to_pixels(-5.0, 0.0, 10.0, 10.0, 1.0, 1.0, [8, 8]), [0, 0, 6, 8]);
        assert_eq!(to_pixels(200.0, 0.0, 10.0, 10.0, 0.0, 1.0, [100, 100]), EMPTY);
        assert_eq!(union(EMPTY, [1, 1, 2, 2]), [1, 1, 2, 2]);
        assert_eq!(intersect([0, 0, 5, 5], [5, 0, 9, 9]), EMPTY);
    }
}
