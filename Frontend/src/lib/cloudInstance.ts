import type { Instance, SyncInstance } from '@/types'

/**
 * Une instance qui n'est que dans le cloud, montrée par l'écran d'une instance
 * ordinaire (`ModsContent`) — mêmes onglets, mêmes listes, mêmes gestes.
 *
 * Elle porte l'identifiant `cloud:<id de l'entrée du serveur>`. Le client
 * (`api/client.ts`) le reconnaît : ce que l'écran demande au disque (lister,
 * activer, retirer, installer un mod ou un pack, lire et écrire les options)
 * part vers le cloud (`sync_referenced_mods`, `sync_remote_toggle`,
 * `sync_remote_remove_mod`, `sync_remote_add_mod`, `sync_remote_settings*`).
 * Rien n'est téléchargé sur cet appareil : celui qui a l'instance applique
 * tout à sa prochaine synchronisation. Ce qui n'a pas de sens à distance
 * (icône lue dans le jar, fichier importé depuis le disque — le cloud ne garde
 * pas les fichiers —, CurseForge, pack de données) est refusé avec
 * `sync.mobile.cloudUnsupported`, et l'écran n'en montre pas le bouton.
 */

export const CLOUD_PREFIX = 'cloud:'

export function cloudInstanceId(syncId: number): string {
  return `${CLOUD_PREFIX}${syncId}`
}

/** L'entrée du serveur derrière un identifiant `cloud:<id>`, `null` sinon. */
export function cloudSyncId(instanceId: string): number | null {
  if (!instanceId.startsWith(CLOUD_PREFIX)) return null
  const id = Number(instanceId.slice(CLOUD_PREFIX.length))
  return Number.isFinite(id) ? id : null
}

/** L'instance que l'écran des mods affiche pour une entrée du cloud. */
export function cloudInstance(entry: SyncInstance): Instance {
  return {
    id: cloudInstanceId(entry.id),
    name: entry.instance_name,
    mc_version: entry.mc_version,
    loader: entry.loader as Instance['loader'],
    ram_mb: entry.ram_mb,
    favorite: false,
    description: '',
    jvm_vendor: 'auto',
    jvm_custom_path: null,
    gc_policy: 'auto',
    jvm_extra_args: '',
    jvm_args_mode: 'append',
    jvm_profile_id: null,
    icon: '',
    loader_version: '',
    window_custom: false,
    window_fullscreen: false,
    window_width: 854,
    window_height: 480,
  }
}

/** Le dossier de l'instance pour une sorte de pack. */
export function packFolder(kind: 'resourcepack' | 'shader'): string {
  return kind === 'shader' ? 'shaderpacks' : 'resourcepacks'
}

/** La version Modrinth d'une adresse du CDN :
 *  `https://cdn.modrinth.com/data/<projet>/versions/<version>/<fichier>`. */
export function modrinthVersionOf(url: string): string | null {
  const m = /^https:\/\/cdn\.modrinth\.com\/data\/[A-Za-z0-9]+\/versions\/([A-Za-z0-9]+)\//.exec(url)
  return m ? m[1] : null
}
