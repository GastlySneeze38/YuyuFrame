//! Le temps passé par la carte graphique sur nos passes : deux horodatages par image (début de la
//! première passe, fin de la dernière), quand le `device` sait en faire (`TIMESTAMP_QUERY` ; le jeu
//! ne l'allume peut-être pas, et rien n'est alors mesuré).
//!
//! La lecture ne bloque jamais : les horodatages d'une image sont recopiés dans un tampon lisible,
//! demandé au GPU à l'image suivante (la précédente est alors partie), lu quand il est prêt. Trois
//! tampons tournent ; s'ils sont tous en route, l'image n'est pas mesurée.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;

use super::wgpu;

const FREE: u8 = 0;
const WRITTEN: u8 = 1;
const MAPPING: u8 = 2;
const READY: u8 = 3;

struct Readback {
    buffer: wgpu::Buffer,
    state: Arc<AtomicU8>,
    written: u64,
}

pub(super) struct Timer {
    set: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    readbacks: Vec<Readback>,
    frame: u64,
    /// Nanosecondes par graduation.
    period: f32,
    /// La dernière mesure lue, en millisecondes.
    pub last_ms: Option<f32>,
}

impl Timer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Self> {
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        let set = device.create_query_set(&wgpu::QuerySetDescriptor { label: Some("yuyu-graphics temps"), ty: wgpu::QueryType::Timestamp, count: 2 });
        let resolve = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("yuyu-graphics temps"),
            size: wgpu::QUERY_RESOLVE_BUFFER_ALIGNMENT,
            usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
            mapped_at_creation: false,
        });
        let readbacks = (0..3)
            .map(|_| Readback {
                buffer: device.create_buffer(&wgpu::BufferDescriptor {
                    label: Some("yuyu-graphics temps (lecture)"),
                    size: 16,
                    usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }),
                state: Arc::new(AtomicU8::new(FREE)),
                written: 0,
            })
            .collect();
        Some(Self { set, resolve, readbacks, frame: 0, period: queue.get_timestamp_period(), last_ms: None })
    }

    /// Début d'image : lit ce qui est prêt, demande ce qui a été écrit avant. Rend vrai si cette
    /// image peut être mesurée (un tampon est libre).
    pub fn begin(&mut self) -> bool {
        self.frame += 1;
        for readback in &mut self.readbacks {
            match readback.state.load(Ordering::Acquire) {
                READY => {
                    let mapped = readback.buffer.slice(..).get_mapped_range();
                    if let Ok(bytes) = mapped {
                        let start = u64::from_le_bytes(bytes[0..8].try_into().unwrap_or([0; 8]));
                        let end = u64::from_le_bytes(bytes[8..16].try_into().unwrap_or([0; 8]));
                        drop(bytes);
                        if end > start {
                            self.last_ms = Some((end - start) as f32 * self.period / 1_000_000.0);
                        }
                    }
                    readback.buffer.unmap();
                    readback.state.store(FREE, Ordering::Release);
                }
                WRITTEN if readback.written < self.frame => {
                    readback.state.store(MAPPING, Ordering::Release);
                    let state = readback.state.clone();
                    readback.buffer.slice(..).map_async(wgpu::MapMode::Read, move |result| {
                        state.store(if result.is_ok() { READY } else { FREE }, Ordering::Release);
                    });
                }
                _ => {}
            }
        }
        self.readbacks.iter().any(|r| r.state.load(Ordering::Acquire) == FREE)
    }

    /// Les horodatages d'une passe : début (`first`) et/ou fin (`last`).
    pub fn writes(&self, first: bool, last: bool) -> Option<wgpu::RenderPassTimestampWrites<'_>> {
        if !first && !last {
            return None;
        }
        Some(wgpu::RenderPassTimestampWrites {
            query_set: &self.set,
            beginning_of_pass_write_index: first.then_some(0),
            end_of_pass_write_index: last.then_some(1),
        })
    }

    /// Fin d'image : recopie les deux horodatages vers un tampon libre.
    pub fn finish(&mut self, encoder: &mut wgpu::CommandEncoder) {
        let Some(readback) = self.readbacks.iter_mut().find(|r| r.state.load(Ordering::Acquire) == FREE) else { return };
        encoder.resolve_query_set(&self.set, 0..2, &self.resolve, 0);
        encoder.copy_buffer_to_buffer(&self.resolve, 0, &readback.buffer, 0, 16);
        readback.written = self.frame;
        readback.state.store(WRITTEN, Ordering::Release);
    }
}
