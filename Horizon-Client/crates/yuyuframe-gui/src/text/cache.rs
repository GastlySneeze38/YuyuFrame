//! Les mises en forme gardées d'une image à l'autre.

use std::collections::HashMap;
use std::sync::Arc;

use super::{layout, layout_rich, Decoration, Face, Span, TextAlign, TextLayout, TextStyle};

/// Les mises en forme d'un écran, gardées d'une image à l'autre : un texte qui ne change pas n'est
/// mis en forme qu'une fois. Une entrée non demandée pendant [`TextCache::KEEP_FRAMES`] images est
/// oubliée ([`TextCache::end_frame`]).
#[derive(Default)]
pub struct TextCache {
    entries: HashMap<CacheEntryKey, (Arc<TextLayout>, u64)>,
    frame: u64,
    /// La génération des polices des entrées ([`super::fonts_generation`]) : une police changée
    /// vide le cache.
    generation: u64,
}

/// Un morceau de texte riche, comparable.
#[derive(Clone, PartialEq, Eq, Hash)]
struct SpanKey {
    text: String,
    face: Option<Face>,
    color: Option<[u32; 4]>,
    decoration: Option<Decoration>,
    link: Option<u32>,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct CacheEntryKey {
    text: String,
    /// Le texte riche (vide pour un texte simple).
    spans: Vec<SpanKey>,
    size: u32,
    line_height: u32,
    face: Face,
    align: TextAlign,
    max_lines: u16,
    tabular: bool,
    letter_spacing: u32,
    decoration: Decoration,
    width: Option<u32>,
}

impl CacheEntryKey {
    fn new(text: &str, spans: Vec<SpanKey>, style: &TextStyle, max_width: Option<f32>) -> Self {
        Self {
            text: text.to_string(),
            spans,
            size: style.size.to_bits(),
            line_height: style.line_height.to_bits(),
            face: style.face,
            align: style.align,
            max_lines: style.max_lines,
            tabular: style.tabular,
            letter_spacing: style.letter_spacing.to_bits(),
            decoration: style.decoration,
            // Au dixième de pixel : une largeur qui tremble d'un arrondi ne refait pas tout.
            width: max_width.map(|w| (w * 10.0).round() as u32),
        }
    }
}

impl TextCache {
    pub const KEEP_FRAMES: u64 = 120;

    pub fn get(&mut self, text: &str, style: &TextStyle, max_width: Option<f32>) -> Arc<TextLayout> {
        let key = CacheEntryKey::new(text, Vec::new(), style, max_width);
        self.fetch(key, || layout(text, style, max_width))
    }

    /// Un texte riche ([`layout_rich`]).
    pub fn get_rich(&mut self, spans: &[Span], style: &TextStyle, max_width: Option<f32>) -> Arc<TextLayout> {
        let keys = spans
            .iter()
            .map(|s| SpanKey {
                text: s.text.clone(),
                face: s.face,
                color: s.color.map(|c| [c.r, c.g, c.b, c.a].map(f32::to_bits)),
                decoration: s.decoration,
                link: s.link,
            })
            .collect();
        let key = CacheEntryKey::new("", keys, style, max_width);
        self.fetch(key, || layout_rich(spans, style, max_width))
    }

    fn fetch(&mut self, key: CacheEntryKey, make: impl FnOnce() -> TextLayout) -> Arc<TextLayout> {
        let generation = super::fonts_generation();
        if generation != self.generation {
            self.entries.clear();
            self.generation = generation;
        }
        let frame = self.frame;
        let entry = self.entries.entry(key).or_insert_with(|| (Arc::new(make()), frame));
        entry.1 = frame;
        entry.0.clone()
    }

    /// À la fin de chaque image : oublie ce qui ne sert plus.
    pub fn end_frame(&mut self) {
        self.frame += 1;
        let frame = self.frame;
        self.entries.retain(|_, (_, used)| frame - *used <= Self::KEEP_FRAMES);
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_style_different_est_une_autre_mise_en_forme() {
        let mut cache = TextCache::default();
        let a = cache.get("12:00", &TextStyle::new(12.0, Face::Body), None);
        let b = cache.get("12:00", &TextStyle::new(12.0, Face::Body).tabular(), None);
        let again = cache.get("12:00", &TextStyle::new(12.0, Face::Body), None);
        assert!(!Arc::ptr_eq(&a, &b));
        assert!(Arc::ptr_eq(&a, &again));
        let spans = [Span::new("a"), Span::new("b").link(1)];
        let r1 = cache.get_rich(&spans, &TextStyle::new(12.0, Face::Body), None);
        let r2 = cache.get_rich(&spans, &TextStyle::new(12.0, Face::Body), None);
        assert!(Arc::ptr_eq(&r1, &r2));
        assert_eq!(cache.len(), 3);
    }
}
