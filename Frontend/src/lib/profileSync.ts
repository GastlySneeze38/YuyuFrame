import { useEffect } from 'react'
import { api } from '@/api/client'
import { useStore } from '@/stores/useStore'
import { applySettingChanges, currentSettingsText, settingsChanges } from '@/lib/launcherSettingsShare'
import { PROFILE_SYNC_EVENT } from '@/lib/profileSyncBus'
import { useSyncAccess } from '@/components/sync/SyncMark'

/**
 * La sync du compte côté interface (2026-11-29) : les réglages du launcher,
 * les comptes hors ligne et leurs skins publiés (`Backend/src/sync/profile.rs`).
 *
 * Les réglages vivent dans le magasin du frontend : on les donne au Rust en
 * texte `clé=valeur` (la liste de `launcherSettingsShare`, la même que le
 * partage par lien), il fusionne avec le serveur et rend la version à
 * appliquer — chaque valeur repasse par la validation du réglage.
 *
 * Quand : au démarrage (prendre ce qui a changé ailleurs), après un réglage
 * changé ici (regroupé sur 1,5 s), après un compte ou un skin changé
 * (`requestProfileSync`), et au retour sur la fenêtre (au plus toutes les
 * 30 s). Une requête sans changement est un 304 sans corps : léger.
 */

/** Émis après chaque sync du profil réussie. */
export const PROFILE_SYNCED_EVENT = 'yf-profile-synced'

let running: Promise<void> | null = null
let again: boolean | null = null
/** Vrai pendant que la sync applique ce qui vient d'ailleurs : pas un changement d'ici. */
let applying = false

async function runOnce(fromHere: boolean): Promise<void> {
  const text = await currentSettingsText()
  const res = await api.sync.profile(text, fromHere)
  if (res.settings === null) return
  const changes = await settingsChanges(res.settings)
  if (changes.length > 0) {
    applying = true
    // Le magasin notifie ses abonnés en synchrone : `applying` couvre bien
    // les changements que l'on pose ici.
    try { await applySettingChanges(changes) } finally { applying = false }
  }
  if (res.accounts_changed) window.dispatchEvent(new Event('yf-accounts-changed'))
  // Ce qui vient d'arriver d'un autre appareil : la petite carte « mis à jour
  // depuis un autre appareil » (`SyncNotice`). Rien si rien n'a changé ici.
  if (changes.length + res.accounts + res.skins > 0) {
    window.dispatchEvent(new CustomEvent('yf-sync-applied', { detail: { settings: changes.length, accounts: res.accounts, skins: res.skins } }))
  }
  // L'écran Sync relit le profil (onglet Profil, chiffres de la vue d'ensemble).
  window.dispatchEvent(new Event(PROFILE_SYNCED_EVENT))
}

/** Une sync à la fois ; une demande pendant qu'elle tourne est rejouée après. */
function sync(fromHere: boolean) {
  if (running) {
    again = again || fromHere
    return
  }
  running = runOnce(fromHere)
    .catch(() => {
      // Hors ligne ou serveur muet : la prochaine occasion réessaiera.
    })
    .finally(() => {
      running = null
      if (again !== null) {
        const next = again
        again = null
        sync(next)
      }
    })
}

/// Les champs du magasin que suit la sync (ceux de `SHARED_SETTINGS`, sauf
/// les statistiques, rangées côté Rust et reprises au prochain passage).
const STORE_FIELDS = [
  'defaultRam', 'customRamMb', 'defaultJvmVendor', 'defaultGcPolicy', 'instanceSyncMode',
  'appearanceTheme', 'accentColor', 'uiScale', 'reduceMotion', 'glassBlur', 'soundVolume',
  'showConsole', 'avoidBetaDependencies', 'syncGameSettings', 'closeOnLaunch', 'allowBackground',
  'osNotifications', 'showHomeServers', 'confirmServerLaunch',
] as const

function settingsKey(): string {
  const s = useStore.getState() as unknown as Record<string, unknown>
  return STORE_FIELDS.map((f) => String(s[f])).join('|')
}

/** Monté une fois, à la racine de l'application. */
export function useProfileSync() {
  const access = useSyncAccess()

  useEffect(() => {
    if (access !== 'on') return
    sync(false)

    let timer: number | undefined
    const soon = () => {
      window.clearTimeout(timer)
      timer = window.setTimeout(() => sync(true), 1500)
    }
    // Un réglage changé ici. Le magasin change pour bien d'autres raisons
    // (progression d'un lancement…) : on ne compare que les champs des
    // réglages, sans appel au Rust, et on ignore ce que la sync elle-même
    // vient d'appliquer.
    let key = settingsKey()
    const unsubscribe = useStore.subscribe(() => {
      const next = settingsKey()
      if (next === key) return
      key = next
      if (!applying) soon()
    })
    window.addEventListener(PROFILE_SYNC_EVENT, soon)

    let lastFocus = Date.now()
    const onFocus = () => {
      if (Date.now() - lastFocus < 30_000) return
      lastFocus = Date.now()
      sync(false)
    }
    window.addEventListener('focus', onFocus)

    return () => {
      window.clearTimeout(timer)
      unsubscribe()
      window.removeEventListener(PROFILE_SYNC_EVENT, soon)
      window.removeEventListener('focus', onFocus)
    }
  }, [access])
}
