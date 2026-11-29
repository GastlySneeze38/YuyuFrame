import { create } from 'zustand'
import { listen } from '@tauri-apps/api/event'
import { api } from '@/api/client'
import type { SyncInstance, SyncOverview } from '@/types'

/**
 * L'état de la sync pour tout le launcher (2026-11-29) : ce que chaque
 * instance de cet appareil en est (`sync_overview`) et ce qu'il y a dans le
 * cloud (`/sync/instances`). Les petits logos de sync de la liste des
 * instances, de l'accueil et des serveurs lisent ici ; rien n'est demandé tant
 * qu'aucun de ces écrans ne l'a voulu (`ensure`), et seulement pour un abonné
 * (`useSyncAccess`).
 *
 * Tenu à jour par l'événement `sync_status` du Rust : l'état local est relu
 * aussitôt, le cloud une fois la rafale passée.
 */
interface SyncState {
  overview: SyncOverview | null
  cloud: SyncInstance[] | null
  /** Premier chargement et abonnement aux événements, une fois. */
  ensure: () => void
  refresh: () => void
  /** Déconnexion ou plan perdu : on oublie tout. */
  clear: () => void
}

let started = false
/** L'écouteur n'est posé qu'une fois pour la session, même après `clear`. */
let listening = false
let cloudTimer: number | undefined

export const useSyncState = create<SyncState>((set, get) => ({
  overview: null,
  cloud: null,

  refresh: () => {
    api.sync.overview().then((overview) => set({ overview })).catch(() => {})
    api.sync.list().then((cloud) => set({ cloud })).catch(() => {})
  },

  ensure: () => {
    if (started) return
    started = true
    get().refresh()
    if (listening) return
    listening = true
    listen('sync_status', () => {
      if (!started) return
      api.sync.overview().then((overview) => set({ overview })).catch(() => {})
      window.clearTimeout(cloudTimer)
      cloudTimer = window.setTimeout(() => {
        api.sync.list().then((cloud) => set({ cloud })).catch(() => {})
      }, 600)
    }).catch(() => {
      // Hors de Tauri : pas d'événements, l'état chargé suffit.
    })
  },

  clear: () => {
    started = false
    set({ overview: null, cloud: null })
  },
}))
