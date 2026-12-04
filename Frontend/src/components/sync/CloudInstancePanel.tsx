import { useMemo, useState } from 'react'
import { useT } from '@/i18n'
import { api } from '@/api/client'
import { useStorePick } from '@/stores/useStore'
import { useSyncState } from '@/stores/useSyncState'
import { showApiError, showNotice } from '@/stores/useErrorToast'
import { installCloudInstance, installableOnPc, isPhoneOnly } from '@/lib/syncShared'
import { cloudInstance } from '@/lib/cloudInstance'
import { loaderColor } from '@/lib/loader'
import { ButtonSpinner } from '@/components/ui/ButtonSpinner'
import { InstanceSettingsModal } from '@/components/instances/InstanceSettingsModal'
import { ModsContent } from '@/pages/Mods'
import { CloudGlyph } from './SyncMark'
import type { SyncInstance } from '@/types'

/**
 * Une instance qui n'est que sur un autre appareil, ouverte dans le panneau
 * de droite de l'écran Instances (2026-12-04) — le pendant PC de
 * `mobile/instances/CloudInstanceScreen.tsx`. Le même écran des mods
 * (`ModsContent`) sur une instance `cloud:<id>` : mods, packs et options se
 * modifient dans le cloud, sans rien télécharger ici. L'accent passe à l'or
 * de la sync, un bandeau dit qu'elle n'est pas sur ce PC, et la roue ouvre
 * la vraie fenêtre de paramètres, réduite à ce qui se règle à distance.
 */
export function CloudInstancePanel({ entry, onClose, onInstalled }: {
  entry: SyncInstance
  onClose: () => void
  onInstalled: (id: string) => void
}) {
  const t = useT()
  const { addInstance } = useStorePick('addInstance')
  const [editing, setEditing] = useState(false)
  const [installing, setInstalling] = useState(false)
  // Sur l'identifiant seulement : chaque geste fait monter la révision, et
  // l'écran ne doit pas repartir de zéro (onglet, défilement) à chaque fois.
  const instance = useMemo(() => cloudInstance(entry), [entry.id]) // eslint-disable-line react-hooks/exhaustive-deps

  const install = async () => {
    setInstalling(true)
    try {
      const { instance: created, outcome } = await installCloudInstance(entry, addInstance)
      showNotice(outcome.missing.length > 0 ? t('sync.missingAfter', { count: outcome.missing.length }) : t('sync.dataRestored'))
      useSyncState.getState().refresh()
      onInstalled(created.id)
    } catch (e) {
      showApiError(e, t('common.serverUnreachable'))
    } finally {
      setInstalling(false)
    }
  }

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

  return (
    <div className="paid-scope cloud-instance flex min-h-0 flex-1 flex-col">
      {/* Ce qui la distingue : elle n'est pas ici. */}
      <div className="flex shrink-0 items-center gap-3 border-b border-[rgb(var(--paid)/0.18)] bg-[rgb(var(--paid)/0.07)] px-6 py-3">
        <span className="flex h-9 w-9 shrink-0 items-center justify-center rounded-xl bg-[rgb(var(--paid)/0.14)] text-[rgb(var(--paid))]">
          <CloudGlyph state={null} size={16} />
        </span>
        <span className="min-w-0 flex-1">
          <span className="flex items-center gap-2">
            <span className="truncate text-[14px] font-bold text-white">{entry.instance_name}</span>
            <span className="text-[11px] text-white/55">{entry.mc_version}</span>
            <span className="text-[11px] font-semibold" style={{ color: loaderColor(entry.loader) }}>{entry.loader}</span>
          </span>
          <span className="block truncate text-[11.5px] text-white/55">
            <span className="font-bold text-[rgb(var(--paid))]">{t('sync.remote.notOnPc')}</span>
            {' · '}
            {isPhoneOnly(entry) ? t('sync.remote.onPhone') : t('sync.mobile.cloudBanner')}
          </span>
        </span>
        {installableOnPc(entry) && (
          <button
            onClick={install}
            disabled={installing}
            className="flex h-8 shrink-0 items-center gap-1.5 rounded-lg bg-[rgb(var(--paid))] px-3 text-[12px] font-bold text-black transition-[transform,filter] duration-150 hover:brightness-110 active:scale-[0.97] disabled:opacity-60"
          >
            {installing && <ButtonSpinner size={12} color="black" trackColor="rgba(0,0,0,0.15)" />}
            {t('sync.remote.install')}
          </button>
        )}
        <button
          onClick={() => setEditing(true)}
          aria-label={t('sync.remote.editSettings')}
          title={t('sync.remote.editSettings')}
          className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg text-white/60 transition-colors hover:bg-white/[0.08] hover:text-white"
        >
          <svg viewBox="0 0 24 24" fill="currentColor" className="h-[18px] w-[18px]"><path d="M19.14 12.94a7.07 7.07 0 000-1.88l2.03-1.58a.5.5 0 00.12-.64l-1.92-3.32a.5.5 0 00-.6-.22l-2.39.96a7.03 7.03 0 00-1.63-.94l-.36-2.54a.5.5 0 00-.5-.42h-3.84a.5.5 0 00-.5.42l-.36 2.54c-.59.24-1.13.56-1.63.94l-2.39-.96a.5.5 0 00-.6.22L2.65 8.84a.5.5 0 00.12.64l2.03 1.58a7.07 7.07 0 000 1.88l-2.03 1.58a.5.5 0 00-.12.64l1.92 3.32c.13.22.39.3.6.22l2.39-.96c.5.38 1.04.7 1.63.94l.36 2.54c.04.24.25.42.5.42h3.84c.25 0 .46-.18.5-.42l.36-2.54c.59-.24 1.13-.56 1.63-.94l2.39.96c.21.08.47 0 .6-.22l1.92-3.32a.5.5 0 00-.12-.64l-2.03-1.58zM12 15.6A3.6 3.6 0 1112 8.4a3.6 3.6 0 010 7.2z" /></svg>
        </button>
        <button
          onClick={onClose}
          aria-label={t('sync.remote.close')}
          title={t('sync.remote.close')}
          className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg text-white/60 transition-colors hover:bg-white/[0.08] hover:text-white"
        >
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2.2} strokeLinecap="round" className="h-4 w-4"><path d="M6 6l12 12M18 6L6 18" /></svg>
        </button>
      </div>

      {/* L'écran d'une instance, tel quel. */}
      <div className="flex min-h-0 flex-1 flex-col overflow-hidden">
        <ModsContent key={instance.id} instance={instance} />
      </div>

      {editing && (
        <InstanceSettingsModal
          instance={instance}
          cloudEntry={entry}
          onCloudDownload={installableOnPc(entry) ? install : undefined}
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
