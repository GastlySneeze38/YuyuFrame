//! Les mises en forme gardées d'une image à l'autre.

use std::collections::HashMap;
use std::sync::Arc;

use super::{layout, Face, TextAlign, TextLayout, TextStyle};

/// Les mises en forme d'un écran, gardées d'une image à l'autre : un texte qui ne change pas n'est
/// mis en forme qu'une fois. Une entrée non demandée pendant [`TextCache::KEEP_FRAMES`] images est
/// oubliée ([`TextCache::end_frame`]).
#[derive(Default)]
pub struct TextCache {
    entries: HashMap<CacheEntryKey, (Arc<TextLayout>, u64)>,
    frame: u64,
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct CacheEntryKey {
    text: String,
    size: u32,
    line_height: u32,
    face: Face,
    align: TextAlign,
    width: Option<u32>,
}

impl TextCache {
    pub const KEEP_FRAMES: u64 = 120;

    pub fn get(&mut self, text: &str, style: &TextStyle, max_width: Option<f32>) -> Arc<TextLayout> {
        let key = CacheEntryKey {
            text: text.to_string(),
            size: style.size.to_bits(),
            line_height: style.line_height.to_bits(),
            face: style.face,
            align: style.align,
            // Au dixième de pixel : une largeur qui tremble d'un arrondi ne refait pas tout.
            width: max_width.map(|w| (w * 10.0).round() as u32),
        };
        let frame = self.frame;
        let entry = self.entries.entry(key).or_insert_with(|| (Arc::new(layout(text, style, max_width)), frame));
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
