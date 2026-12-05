//! Les séries : des instances consécutives d'une même sorte, sous une même découpe, dessinées par
//! un seul appel instancié. C'est ici que viendra l'ordre calculé par chevauchement (GPUI).

use crate::geometry::Rect;

/// Les sortes que le moteur dessine, une par pipeline.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Quads,
    Glyphs,
    Images,
    Glass,
}

/// Une série : des instances consécutives d'une sorte, sous une même découpe (en pixels).
#[derive(Clone, Copy, Debug)]
pub struct Batch {
    pub kind: Kind,
    pub start: u32,
    pub end: u32,
    pub scissor: [u32; 4],
}

/// Ajoute l'instance `index` à la dernière série si elle la prolonge, sinon ouvre une série.
pub fn extend(batches: &mut Vec<Batch>, kind: Kind, index: u32, scissor: [u32; 4]) {
    if let Some(last) = batches.last_mut()
        && last.kind == kind
        && last.scissor == scissor
        && last.end == index
    {
        last.end = index + 1;
        return;
    }
    batches.push(Batch { kind, start: index, end: index + 1, scissor });
}

/// Une découpe en pixels d'interface → un rectangle de découpe du GPU, dans la cible.
pub fn to_scissor(rect: Rect, scale: f32, size: [u32; 2]) -> [u32; 4] {
    let clamp_x = |v: f32| (v.max(0.0) as u32).min(size[0]);
    let clamp_y = |v: f32| (v.max(0.0) as u32).min(size[1]);
    let x0 = clamp_x((rect.x * scale).floor());
    let y0 = clamp_y((rect.y * scale).floor());
    let x1 = clamp_x(((rect.x + rect.w) * scale).ceil());
    let y1 = clamp_y(((rect.y + rect.h) * scale).ceil());
    [x0, y0, x1.saturating_sub(x0), y1.saturating_sub(y0)]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_series_suivent_l_ordre_des_calques() {
        let full = [0, 0, 100, 100];
        let mut batches = Vec::new();
        // panneau, son texte, une liste par-dessus, le texte de la liste
        extend(&mut batches, Kind::Quads, 0, full);
        extend(&mut batches, Kind::Glyphs, 0, full);
        extend(&mut batches, Kind::Glyphs, 1, full);
        extend(&mut batches, Kind::Quads, 1, full);
        extend(&mut batches, Kind::Quads, 2, full);
        extend(&mut batches, Kind::Glyphs, 2, full);
        let kinds: Vec<(Kind, u32, u32)> = batches.iter().map(|b| (b.kind, b.start, b.end)).collect();
        assert_eq!(kinds, [(Kind::Quads, 0, 1), (Kind::Glyphs, 0, 2), (Kind::Quads, 1, 3), (Kind::Glyphs, 2, 3)]);
    }

    #[test]
    fn une_decoupe_coupe_la_serie() {
        let mut batches = Vec::new();
        extend(&mut batches, Kind::Quads, 0, [0, 0, 100, 100]);
        extend(&mut batches, Kind::Quads, 1, [10, 10, 20, 20]);
        assert_eq!(batches.len(), 2);
    }

    #[test]
    fn la_decoupe_reste_dans_la_cible() {
        assert_eq!(to_scissor(Rect::new(-10.0, 5.0, 50.0, 500.0), 2.0, [80, 60]), [0, 10, 80, 50]);
        assert_eq!(to_scissor(Rect::new(100.0, 100.0, 10.0, 10.0), 1.0, [80, 60]), [80, 60, 0, 0]);
    }
}
