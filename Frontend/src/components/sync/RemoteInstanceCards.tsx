import { useState } from 'react'
import { useT } from '@/i18n'
import { useStorePick } from '@/stores/useStore'
import { useSyncState } from '@/stores/useSyncState'
import { showApiError, showNotice } from '@/stores/useErrorToast'
import { elsewhereEntries, installCloudInstance, installableOnPc, isPhoneOnly } from '@/lib/syncShared'
import { loaderColor } from '@/lib/loader'
import { ButtonSpinner } from '@/components/ui/ButtonSpinner'
import { useSyncAccess, CloudGlyph } from './SyncMark'
import { RemoteSettingsModal } from './RemoteSettingsModal'
import { CloudInstanceCard } from './CloudInstanceCard'
import { InstanceSettingsModal } from '@/components/instances/InstanceSettingsModal'
import { cloudInstance } from '@/lib/cloudInstance'
import { api } from '@/api/client'
import type { SyncInstance } from '@/types'

/**
 * Les instances qui ne sont que sur un autre appareil, à la suite des
 * instances de ce PC (2026-11-29). Grisées : elles ne sont pas là. Au survol,
 * ce qu'on peut en faire d'ici :
 *
 * - toujours, l'**ouvrir** (écran Instances : mods, packs, options et
 *   réglages, `CloudInstancePanel`) ou **modifier ses réglages** (accueil),
 *   sans rien installer : l'appareil qui l'a les prend aussitôt (flux temps
 *   réel) ou à sa prochaine synchro ;
 * - une instance d'un autre PC peut en plus s'**installer** ici (sa config
 *   arrive, les mods se retéléchargent) ; une instance de **téléphone** ne se
 *   lance pas sur PC, elle ne s'installe pas.
 */
export function RemoteInstanceCards({ onInstalled, onOpen, openedId = null, layout = 'list' }: {
  onInstalled?: (id: string) => void
  /** Écran Instances : ouvre l'instance dans le panneau de droite (mods,
   *  packs, options et réglages, dans le cloud — `CloudInstancePanel`).
   *  Sans lui (grille de l'accueil), on ne règle que ses réglages. */
  onOpen?: (entry: SyncInstance) => void
  /** L'entrée ouverte dans le panneau, mise en avant. */
  openedId?: number | null
  /** `list` : la colonne de l'écran Instances ; `grid` : la grille de choix de l'accueil. */
  layout?: 'list' | 'grid'
}) {
  const t = useT()
  const access = useSyncAccess()
  const cloud = useSyncState((s) => s.cloud)
  const statuses = useSyncState((s) => s.overview?.instances)
  const { instances, addInstance } = useStorePick('instances', 'addInstance')
  const [busy, setBusy] = useState<number | null>(null)
  const [editing, setEditing] = useState<SyncInstance | null>(null)
  const [settingsFor, setSettingsFor] = useState<SyncInstance | null>(null)

  if (access !== 'on' || !cloud) return null
  const remote = elsewhereEntries(cloud, instances, statuses)
  if (remote.length === 0) return null

  const install = async (entry: SyncInstance) => {
    setBusy(entry.id)
    try {
      const { instance, outcome } = await installCloudInstance(entry, addInstance)
      showNotice(outcome.missing.length > 0 ? t('sync.missingAfter', { count: outcome.missing.length }) : t('sync.dataRestored'))
      useSyncState.getState().refresh()
      setSettingsFor(null)
      onInstalled?.(instance.id)
    } catch (e) {
      showApiError(e, t('common.serverUnreachable'))
    } finally {
      setBusy(null)
    }
  }

  /** Retirée du cloud depuis ses paramètres. */
  const forget = async (entry: SyncInstance) => {
    try {
      await api.sync.delete(entry.id)
      setSettingsFor(null)
      useSyncState.getState().refresh()
    } catch (e) {
      showApiError(e, t('common.serverUnreachable'))
    }
  }

  return (
    <div className="mt-3">
      <p className="flex items-center gap-1.5 px-1 pb-1.5 text-xs font-semibold uppercase tracking-[0.08em] text-[rgba(255,255,255,0.3)]">
        <CloudGlyph state={null} size={12} />
        {t('sync.remote.title')}
      </p>
      <div className={layout === 'grid' ? 'grid grid-cols-3 gap-3' : 'flex flex-col gap-2'}>
        {remote.map((entry) => {
          const phone = isPhoneOnly(entry)
          // Écran Instances : une carte comme les autres (`CloudInstanceCard`).
          if (onOpen && layout === 'list') {
            return (
              <CloudInstanceCard
                key={entry.id}
                entry={entry}
                selected={openedId === entry.id}
                downloading={busy === entry.id}
                onOpen={() => onOpen(entry)}
                onSettings={() => setSettingsFor(entry)}
                onDownload={installableOnPc(entry) && busy === null ? () => void install(entry) : undefined}
              />
            )
          }
          return (
            <div
              key={entry.id}
              className={`group relative overflow-hidden rounded-2xl border border-dashed px-4 py-3.5 ${
                openedId === entry.id ? 'border-[rgb(245_200_115/0.55)] bg-[rgb(245_200_115/0.06)]' : 'border-white/[0.1] bg-white/[0.015]'
              }`}
            >
              {/* L'instance, grisée : elle n'est pas sur ce PC. */}
              <div className={`flex items-center gap-3 grayscale transition-opacity duration-150 group-hover:opacity-20 ${openedId === entry.id ? 'opacity-80' : 'opacity-45'}`}>
                <span className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl bg-white/[0.05] text-white/70">
                  {phone ? <PhoneGlyph /> : <CloudGlyph state={null} size={16} />}
                </span>
                <span className="min-w-0 flex-1">
                  <span className="block truncate text-[13px] font-bold text-white">{entry.instance_name}</span>
                  <span className="flex items-center gap-2 text-[11px]">
                    <span className="text-white/60">{entry.mc_version}</span>
                    <span className="font-semibold" style={{ color: loaderColor(entry.loader) }}>{entry.loader}</span>
                    <span className="text-white/50">· {phone ? t('sync.remote.onPhone') : t('sync.remote.onOtherPc')}</span>
                  </span>
                </span>
              </div>
              {/* Au survol, ce qu'on peut en faire d'ici. */}
              <div className="absolute inset-0 flex items-center justify-center gap-2 opacity-0 transition-opacity duration-150 group-hover:opacity-100 group-focus-within:opacity-100">
                {/* Les réglages se modifient toujours, sans rien installer ;
                    une instance de téléphone ne s'installe pas sur PC. */}
                <button
                  onClick={() => (onOpen ? onOpen(entry) : setEditing(entry))}
                  title={phone ? t('sync.remote.phoneHint') : undefined}
                  className="flex h-8 items-center gap-1.5 rounded-lg bg-white/[0.12] px-3 text-[12px] font-bold text-white transition-[transform,background-color] duration-150 hover:bg-white/[0.18] active:scale-[0.97]"
                >
                  {onOpen ? t('sync.remote.open') : t('sync.remote.editSettings')}
                </button>
                {installableOnPc(entry) && (
                  <button
                    onClick={() => install(entry)}
                    disabled={busy !== null}
                    className="flex h-8 items-center gap-1.5 rounded-lg bg-[rgb(245_200_115)] px-3 text-[12px] font-bold text-black transition-[transform,filter] duration-150 hover:brightness-110 active:scale-[0.97] disabled:opacity-60"
                  >
                    {busy === entry.id && <ButtonSpinner size={12} color="black" trackColor="rgba(0,0,0,0.15)" />}
                    {t('sync.remote.install')}
                  </button>
                )}
              </div>
            </div>
          )
        })}
      </div>
      {editing && <RemoteSettingsModal entry={editing} onClose={() => setEditing(null)} />}
      {/* Les paramètres ouverts depuis le menu « ⋯ » d'une carte : la vraie
          fenêtre, réduite à ce qui se règle à distance. */}
      {settingsFor && (
        <InstanceSettingsModal
          instance={cloudInstance(settingsFor)}
          cloudEntry={settingsFor}
          onCloudDownload={installableOnPc(settingsFor) ? () => install(settingsFor) : undefined}
          versions={[]}
          onClose={() => setSettingsFor(null)}
          onUpdate={() => {}}
          onToggleFavorite={() => {}}
          onDuplicate={() => {}}
          onDuplicateAs={() => {}}
          onDelete={() => void forget(settingsFor)}
        />
      )}
    </div>
  )
}

function PhoneGlyph() {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.8} strokeLinecap="round" className="h-4 w-4">
      <rect x="6.5" y="2.5" width="11" height="19" rx="2.5" />
      <path d="M11 18.5h2" />
    </svg>
  )
}
