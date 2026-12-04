import { useMemo, useState } from 'react'
import { useT } from '@/i18n'
import { useStorePick } from '@/stores/useStore'
import { useSyncState } from '@/stores/useSyncState'
import { showApiError, showNotice } from '@/stores/useErrorToast'
import { installCloudInstance, installableOnPhone } from '@/lib/syncShared'
import { cloudInstance } from '@/lib/cloudInstance'
import { CloudGlyph } from '@/components/sync/SyncMark'
import { ButtonSpinner } from '@/components/ui/ButtonSpinner'
import { ModsContent } from '@/pages/Mods'
import { InstanceSettingsModal } from '@/components/instances/InstanceSettingsModal'
import { api } from '@/api/client'
import { loaderName } from '@/mobile/home/InstanceSheet'
import type { Instance, SyncInstance } from '@/types'

/**
 * La page d'une instance qui n'est que dans le cloud (2026-12-03) : l'écran
 * d'une instance du téléphone, le même composant (`ModsContent`) et la même
 * barre, sur une instance `cloud:<id>` (`lib/cloudInstance.ts`) dont le client
 * envoie chaque geste au cloud au lieu du disque. Deux différences seulement :
 * l'accent passe à l'or de la sync (`.cloud-instance`), et un bandeau dit
 * qu'elle n'est pas sur ce téléphone — avec « Installer ici » quand il peut
 * la lancer. La roue ouvre ses réglages dans le cloud.
 */
export function CloudInstanceScreen({ entry, onClose, onInstalled }: {
  entry: SyncInstance
  onClose: () => void
  onInstalled: (instance: Instance) => void
}) {
  const t = useT()
  const { addInstance } = useStorePick('addInstance')
  const [editing, setEditing] = useState(false)
  const [installing, setInstalling] = useState(false)
  // Recalculée sur l'identifiant seulement : chaque geste fait monter la
  // révision de l'entrée, et l'écran ne doit pas repartir de zéro (onglet,
  // défilement) à chaque mod activé. Il tient sa liste à jour lui-même.
  const instance = useMemo(() => cloudInstance(entry), [entry.id]) // eslint-disable-line react-hooks/exhaustive-deps

  /** Retirée du cloud depuis ses paramètres : la page se referme. */
  const forget = async () => {
    try {
      await api.sync.delete(entry.id)
      setEditing(false)
      useSyncState.getState().refresh()
      onClose()
    } catch (e) {
      showApiError(e, t('common.serverUnreachable'))
    }
  }

  const install = async () => {
    setInstalling(true)
    try {
      const { instance: created, outcome } = await installCloudInstance(entry, addInstance)
      showNotice(outcome.missing.length > 0 ? t('sync.missingAfter', { count: outcome.missing.length }) : t('sync.dataRestored'))
      useSyncState.getState().refresh()
      onInstalled(created)
    } catch (e) {
      showApiError(e, t('common.serverUnreachable'))
    } finally {
      setInstalling(false)
    }
  }

  return (
    <div className="paid-scope cloud-instance flex min-h-0 flex-1 flex-col">
      {/* La barre d'une instance du téléphone (`MobileInstances`). */}
      <header className="grid shrink-0 grid-cols-[48px_1fr_48px] items-center border-b border-white/[0.06] px-1 pb-2 pt-[max(8px,env(safe-area-inset-top))]">
        <button
          onClick={onClose}
          aria-label={t('instancesPage.title')}
          className="press flex h-11 w-11 items-center justify-center rounded-full text-[rgb(var(--accent-text))]"
        >
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2.4} strokeLinecap="round" strokeLinejoin="round" className="h-6 w-6">
            <path d="M15 6l-6 6 6 6" />
          </svg>
        </button>
        <div className="flex min-w-0 flex-col items-center px-2 text-center">
          <span className="flex max-w-full items-center gap-1.5 truncate text-[16px] font-bold leading-tight text-white">
            <CloudGlyph state={null} size={14} />
            <span className="truncate">{entry.instance_name}</span>
          </span>
          <span className="max-w-full truncate text-[12px] leading-tight text-white/55">{entry.mc_version} · {loaderName(entry.loader)}</span>
        </div>
        <button
          onClick={() => setEditing(true)}
          aria-label={t('sync.remote.editSettings')}
          className="press flex h-11 w-11 shrink-0 items-center justify-center rounded-full text-white/70"
        >
          <svg viewBox="0 0 24 24" fill="currentColor" className="h-[22px] w-[22px]"><path d="M19.14 12.94a7.07 7.07 0 000-1.88l2.03-1.58a.5.5 0 00.12-.64l-1.92-3.32a.5.5 0 00-.6-.22l-2.39.96a7.03 7.03 0 00-1.63-.94l-.36-2.54a.5.5 0 00-.5-.42h-3.84a.5.5 0 00-.5.42l-.36 2.54c-.59.24-1.13.56-1.63.94l-2.39-.96a.5.5 0 00-.6.22L2.65 8.84a.5.5 0 00.12.64l2.03 1.58a7.07 7.07 0 000 1.88l-2.03 1.58a.5.5 0 00-.12.64l1.92 3.32c.13.22.39.3.6.22l2.39-.96c.5.38 1.04.7 1.63.94l.36 2.54c.04.24.25.42.5.42h3.84c.25 0 .46-.18.5-.42l.36-2.54c.59-.24 1.13-.56 1.63-.94l2.39.96c.21.08.47 0 .6-.22l1.92-3.32a.5.5 0 00-.12-.64l-2.03-1.58zM12 15.6A3.6 3.6 0 1112 8.4a3.6 3.6 0 010 7.2z" /></svg>
        </button>
      </header>

      {/* Ce qui la distingue : elle n'est pas ici. */}
      <div className="flex shrink-0 items-center gap-3 border-b border-[rgb(var(--paid)/0.18)] bg-[rgb(var(--paid)/0.07)] px-4 py-2.5">
        <span className="min-w-0 flex-1">
          <span className="block truncate text-[12.5px] font-bold text-[rgb(var(--paid))]">{t('sync.mobile.notOnPhone')}</span>
          <span className="block text-[11.5px] leading-snug text-white/55">{t('sync.mobile.cloudBanner')}</span>
        </span>
        {installableOnPhone(entry) && (
          <button
            onClick={install}
            disabled={installing}
            className="press flex h-9 shrink-0 items-center gap-1.5 rounded-xl bg-[rgb(var(--paid))] px-3 text-[12.5px] font-bold text-black disabled:opacity-60"
          >
            {installing && <ButtonSpinner size={12} color="black" trackColor="rgba(0,0,0,0.15)" />}
            {t('sync.remote.install')}
          </button>
        )}
      </div>

      {/* L'écran d'une instance, tel quel. */}
      <div className="flex min-h-0 flex-1 flex-col overflow-hidden">
        <ModsContent key={instance.id} instance={instance} />
      </div>

      {/* La vraie fenêtre de paramètres d'une instance, réduite à ce qui se
          règle à distance (`cloudEntry`). */}
      {editing && (
        <InstanceSettingsModal
          instance={instance}
          cloudEntry={entry}
          onCloudDownload={installableOnPhone(entry) ? install : undefined}
          versions={[]}
          onClose={() => setEditing(false)}
          onUpdate={() => {}}
          onToggleFavorite={() => {}}
          onDuplicate={() => {}}
          onDuplicateAs={() => {}}
          onDelete={() => void forget()}
        />
      )}
    </div>
  )
}
