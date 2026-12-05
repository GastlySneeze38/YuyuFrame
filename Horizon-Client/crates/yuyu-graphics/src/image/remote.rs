//! Les images distantes : demandées par adresse à chaque image, téléchargées et décodées sur des
//! fils à part, gardées en mémoire. Par HTTPS (l'`ureq` du jeu, ou de `own-io`) ; un client peut
//! fournir son propre chargeur ([`RemoteImages::with_fetch`]).

use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard};

use super::Image;

/// Taille maximale d'un fichier téléchargé.
const MAX_DOWNLOAD: u64 = 8 << 20;
/// Téléchargements menés de front, au plus.
const WORKERS: usize = 4;
/// Images distantes gardées en mémoire, au plus : au-delà, les moins récemment demandées partent.
const KEEP: usize = 256;

/// Où en est une image distante.
#[derive(Clone, Debug, PartialEq)]
pub enum Remote {
    Loading,
    Ready(Image),
    /// La raison, pour le journal ou l'écran.
    Failed(String),
}

/// Ce qui va chercher les octets d'une adresse (rend le fichier, ou la raison de l'échec). Par
/// défaut HTTPS ; un client peut passer par autre chose (le launcher, un cache disque).
pub type Fetch = Arc<dyn Fn(&str) -> Result<Vec<u8>, String> + Send + Sync>;

/// Les images distantes. Un objet léger à copier ; les copies partagent tout.
#[derive(Clone)]
pub struct RemoteImages {
    shared: Arc<Shared>,
}

struct Shared {
    state: Mutex<State>,
    fetch: Fetch,
}

#[derive(Default)]
struct State {
    entries: HashMap<String, Slot>,
    queue: VecDeque<String>,
    workers: usize,
    clock: u64,
}

struct Slot {
    value: Remote,
    used: u64,
}

impl Default for RemoteImages {
    fn default() -> Self {
        Self::new()
    }
}

impl RemoteImages {
    /// Par HTTPS (le client du jeu sur PC), seulement des adresses `https://`.
    pub fn new() -> Self {
        Self::with_fetch(Arc::new(https_fetch))
    }

    pub fn with_fetch(fetch: Fetch) -> Self {
        Self { shared: Arc::new(Shared { state: Mutex::new(State::default()), fetch }) }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.shared.state.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// L'image à cette adresse : prête, en cours (le téléchargement part à la première demande), ou
    /// en échec (pas redemandée avant d'être sortie de la mémoire).
    pub fn get(&self, url: &str) -> Remote {
        let mut state = self.state();
        state.clock += 1;
        let clock = state.clock;
        if let Some(slot) = state.entries.get_mut(url) {
            slot.used = clock;
            return slot.value.clone();
        }
        if !url.starts_with("https://") {
            let value = Remote::Failed("adresse refusée (https seulement)".into());
            state.entries.insert(url.to_string(), Slot { value: value.clone(), used: clock });
            return value;
        }
        state.entries.insert(url.to_string(), Slot { value: Remote::Loading, used: clock });
        state.queue.push_back(url.to_string());
        if state.workers < WORKERS {
            let shared = self.shared.clone();
            let spawned = std::thread::Builder::new().name("yuyu-images".into()).spawn(move || worker(&shared));
            if spawned.is_ok() {
                state.workers += 1;
            } else if let Some(slot) = state.entries.get_mut(url) {
                slot.value = Remote::Failed("fil de téléchargement impossible".into());
                state.queue.retain(|u| u != url);
            }
        }
        if state.entries.len() > KEEP {
            let oldest = state.entries.iter().filter(|(_, s)| s.value != Remote::Loading).min_by_key(|(_, s)| s.used).map(|(u, _)| u.clone());
            if let Some(oldest) = oldest {
                state.entries.remove(&oldest);
            }
        }
        Remote::Loading
    }
}

fn worker(shared: &Shared) {
    loop {
        let url = {
            let mut state = shared.state.lock().unwrap_or_else(|p| p.into_inner());
            match state.queue.pop_front() {
                Some(url) => url,
                None => {
                    state.workers -= 1;
                    return;
                }
            }
        };
        let value = match (shared.fetch)(&url) {
            Ok(bytes) => match Image::decode(&bytes) {
                Ok(image) => Remote::Ready(image),
                Err(error) => Remote::Failed(error.to_string()),
            },
            Err(error) => Remote::Failed(error),
        };
        let mut state = shared.state.lock().unwrap_or_else(|p| p.into_inner());
        if let Some(slot) = state.entries.get_mut(&url) {
            slot.value = value;
        }
    }
}

#[cfg(any(feature = "own-io", game_crate = "ureq"))]
fn https_fetch(url: &str) -> Result<Vec<u8>, String> {
    use std::io::Read;
    if !url.starts_with("https://") {
        return Err("adresse refusée (https seulement)".into());
    }
    let agent = ureq::AgentBuilder::new().timeout(std::time::Duration::from_secs(15)).user_agent("YuyuFrame").build();
    let response = agent.get(url).call().map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    response.into_reader().take(MAX_DOWNLOAD + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_DOWNLOAD {
        return Err("fichier trop lourd".into());
    }
    Ok(bytes)
}

#[cfg(not(any(feature = "own-io", game_crate = "ureq")))]
fn https_fetch(_: &str) -> Result<Vec<u8>, String> {
    let _ = MAX_DOWNLOAD;
    Err("pas de réseau dans ce build".into())
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicU64, Ordering};

    use super::*;

    const ICON: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24"><circle cx="12" cy="12" r="10" fill="#8B5CF6"/></svg>"##;

    #[test]
    fn une_adresse_non_https_echoue_sans_reseau() {
        let calls = Arc::new(AtomicU64::new(0));
        let seen = calls.clone();
        let remote = RemoteImages::with_fetch(Arc::new(move |_| {
            seen.fetch_add(1, Ordering::Relaxed);
            Err("non".into())
        }));
        assert!(matches!(remote.get("http://exemple.invalid/a.png"), Remote::Failed(_)));
        assert_eq!(calls.load(Ordering::Relaxed), 0);
    }

    #[test]
    fn une_image_distante_arrive() {
        let remote = RemoteImages::with_fetch(Arc::new(|_| Ok(ICON.as_bytes().to_vec())));
        assert_eq!(remote.get("https://exemple.invalid/icone.svg"), Remote::Loading);
        for _ in 0..200 {
            if let Remote::Ready(image) = remote.get("https://exemple.invalid/icone.svg") {
                assert!(image.is_vector());
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
        panic!("jamais arrivée");
    }
}
