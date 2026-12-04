import { api } from '@/api/client'
import type { Instance, InstanceSyncStatus, SyncInstance, SyncOutcome } from '@/types'

/**
 * Ce que l'écran Sync et le reste du launcher partagent sur la sync
 * (2026-11-29) : l'état d'une instance, les plateformes, les réglages qu'on
 * change à distance, et l'installation d'une instance du cloud. Écrit une
 * fois ici : l'écran Sync, la liste des instances, l'accueil et le téléphone
 * disent la même chose.
 */

// ── État d'une instance ──────────────────────────────────────────────────────

export type RowState = 'syncing' | 'ok' | 'pending' | 'off' | 'quota' | 'too_big' | 'offline' | 'other'

export function rowState(status: InstanceSyncStatus | undefined, auto: boolean): RowState {
  if (!auto) return status?.syncing ? 'syncing' : 'off'
  if (!status) return 'pending'
  if (status.syncing) return 'syncing'
  if (status.issue) return status.issue.kind
  if (status.synced_at > 0) return 'ok'
  return 'pending'
}

/** Les états qui demandent un regard. */
export const WARN = new Set<RowState>(['quota', 'too_big', 'other'])

// ── Quelle instance d'ici pour quelle entrée du cloud ───────────────────────

/**
 * L'instance d'ici qui tient cette entrée du cloud (2026-12-04). D'abord par
 * le lien de la synchro (`sync_id`, posé par la passe) : une instance
 * renommée d'un côté (« PVP » ici, « PVP 1.8.9 » dans le cloud) reste la
 * même. Le nom ne sert plus que pour une instance pas encore reliée — c'est
 * par lui que la première passe la retrouve.
 */
export function localForEntry(
  entry: SyncInstance,
  instances: Instance[],
  statuses: InstanceSyncStatus[] | undefined,
): Instance | undefined {
  const linked = statuses?.find((s) => s.sync_id === entry.id)
  if (linked) {
    const byLink = instances.find((i) => i.id === linked.instance_id)
    if (byLink) return byLink
  }
  return instances.find((i) => i.name === entry.instance_name && !statuses?.some((s) => s.instance_id === i.id && s.sync_id !== null))
}

/** L'entrée du cloud que tient cette instance d'ici (même règle). */
export function entryForLocal(
  instance: Pick<Instance, 'id' | 'name'>,
  cloud: SyncInstance[] | null | undefined,
  statuses: InstanceSyncStatus[] | undefined,
): SyncInstance | undefined {
  const syncId = statuses?.find((s) => s.instance_id === instance.id)?.sync_id
  if (syncId != null) return cloud?.find((c) => c.id === syncId)
  return cloud?.find((c) => c.instance_name === instance.name)
}

/** Les entrées du cloud qu'aucune instance d'ici ne tient : elles sont sur
 *  un autre appareil. */
export function elsewhereEntries(
  cloud: SyncInstance[] | null | undefined,
  instances: Instance[],
  statuses: InstanceSyncStatus[] | undefined,
): SyncInstance[] {
  return (cloud ?? []).filter((c) => !localForEntry(c, instances, statuses))
}

// ── Plateformes ──────────────────────────────────────────────────────────────

/** `os` d'une session (`std::env::consts::OS`) : un téléphone ? */
export function isPhonePlatform(os: string | null | undefined): boolean {
  const o = (os ?? '').toLowerCase()
  return o.includes('android') || o === 'ios' || o.includes('iphone')
}

/**
 * Une instance du cloud que seuls des téléphones synchronisent : sur PC on
 * peut changer ses réglages, pas la lancer. Sans plateforme connue (API
 * d'avant le champ), elle ne l'est pas.
 */
export function isPhoneOnly(entry: SyncInstance): boolean {
  const p = (entry.platforms ?? []).filter(Boolean)
  return p.length > 0 && p.every(isPhonePlatform)
}

/** L'inverse, vu du téléphone : une instance que seuls des PC synchronisent. */
export function isDesktopOnly(entry: SyncInstance): boolean {
  const p = (entry.platforms ?? []).filter(Boolean)
  return p.length > 0 && p.every((os) => !isPhonePlatform(os))
}

/**
 * Peut-on l'installer sur ce PC ? Jamais une instance de téléphone. Ses
 * réglages, eux, se modifient toujours à distance, installée ou non.
 */
export function installableOnPc(entry: SyncInstance): boolean {
  return !isPhoneOnly(entry)
}

/**
 * Peut-on l'installer sur ce téléphone ? Seul Horizon y tourne, et jamais une
 * instance que seuls des PC synchronisent. Une instance Java du PC se règle à
 * distance, sans rien installer.
 */
export function installableOnPhone(entry: SyncInstance): boolean {
  return entry.loader === 'horizon' && !isDesktopOnly(entry)
}

const PLATFORM_NAMES: Record<string, string> = {
  windows: 'Windows',
  android: 'Android',
  ios: 'iOS',
  macos: 'macOS',
  linux: 'Linux',
}

export function platformLabel(os: string | null | undefined): string {
  if (!os) return ''
  return PLATFORM_NAMES[os.toLowerCase()] ?? os
}

// ── Installer une instance du cloud ici ──────────────────────────────────────

/**
 * Crée l'instance sur cet appareil puis y récupère sa config (les mods,
 * packs et shaders se retéléchargent depuis leur source).
 */
export async function installCloudInstance(
  entry: SyncInstance,
  addInstance: (i: Instance) => void,
): Promise<{ instance: Instance; outcome: SyncOutcome }> {
  const instance = await api.instances.create(entry.instance_name, entry.mc_version, entry.loader, entry.ram_mb)
  addInstance(instance)
  const outcome = await api.sync.pull(entry.id, instance.id)
  return { instance, outcome }
}

// ── Réglages changés à distance ──────────────────────────────────────────────

/** Les réglages qu'on règle au curseur, avec leur conversion depuis `options.txt`. */
export const REMOTE_SLIDERS: {
  key: string
  label: 'fov' | 'renderDistance' | 'simulationDistance' | 'sensitivity' | 'brightness' | 'volume' | 'guiScale' | 'maxFps'
  min: number
  max: number
  /** Valeur du fichier → valeur affichée. */
  read: (v: string) => number
  /** Valeur affichée → valeur du fichier. */
  write: (n: number) => string
  unit?: string
}[] = [
  { key: 'fov', label: 'fov', min: 30, max: 110, read: (v) => Math.round(70 + 40 * Number(v)), write: (n) => String((n - 70) / 40), unit: '°' },
  { key: 'renderDistance', label: 'renderDistance', min: 2, max: 32, read: Number, write: String },
  { key: 'simulationDistance', label: 'simulationDistance', min: 5, max: 32, read: Number, write: String },
  { key: 'mouseSensitivity', label: 'sensitivity', min: 0, max: 200, read: (v) => Math.round(Number(v) * 200), write: (n) => String(n / 200), unit: '%' },
  { key: 'gamma', label: 'brightness', min: 0, max: 100, read: (v) => Math.round(Number(v) * 100), write: (n) => String(n / 100), unit: '%' },
  { key: 'soundCategory_master', label: 'volume', min: 0, max: 100, read: (v) => Math.round(Number(v) * 100), write: (n) => String(n / 100), unit: '%' },
  { key: 'guiScale', label: 'guiScale', min: 0, max: 6, read: Number, write: String },
  { key: 'maxFps', label: 'maxFps', min: 10, max: 260, read: Number, write: String },
]
