/**
 * Demander une sync du profil (comptes hors ligne, skins, réglages) après un
 * changement fait ici (2026-11-29). Un simple événement de la fenêtre, sans
 * dépendance : `api/client.ts` l'appelle après avoir ajouté un compte ou
 * changé un skin, sans importer la sync (qui importe l'API). Écouté par
 * `useProfileSync`, qui regroupe les demandes rapprochées.
 */
export const PROFILE_SYNC_EVENT = 'yf-profile-sync'

export function requestProfileSync() {
  window.dispatchEvent(new Event(PROFILE_SYNC_EVENT))
}

/** Après un appel qui change le profil : la sync suit, sans rien bloquer. */
export function thenProfileSync<T>(p: Promise<T>): Promise<T> {
  return p.then((v) => {
    requestProfileSync()
    return v
  })
}
