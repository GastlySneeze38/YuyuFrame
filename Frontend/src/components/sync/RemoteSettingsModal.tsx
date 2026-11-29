import { useEffect, useMemo, useState } from 'react'
import { api } from '@/api/client'
import { useT } from '@/i18n'
import { ModalShell } from '@/components/ui/ModalShell'
import { Skeleton } from '@/components/ui/Skeleton'
import { showApiError, showNotice } from '@/stores/useErrorToast'
import { REMOTE_SLIDERS } from '@/lib/syncShared'
import type { RemoteSettings, SyncInstance } from '@/types'

/**
 * Changer les réglages d'une instance qui vit sur un autre appareil (un
 * téléphone, vu du PC) sans pouvoir la lancer ici (2026-11-29). Les réglages
 * sont écrits sur le serveur ; l'appareil qui a l'instance les prend à sa
 * prochaine synchronisation. Même logique que la feuille du téléphone
 * (`MobileSync`), mêmes curseurs (`REMOTE_SLIDERS`).
 */
export function RemoteSettingsModal({ entry, onClose }: { entry: SyncInstance; onClose: () => void }) {
  const t = useT()
  const [settings, setSettings] = useState<RemoteSettings | null>(null)
  const [changes, setChanges] = useState<Record<string, string>>({})
  const [saving, setSaving] = useState(false)

  useEffect(() => {
    api.sync.remoteSettings(entry.id).then(setSettings).catch((e) => showApiError(e, t('common.serverUnreachable')))
  }, [entry.id]) // eslint-disable-line react-hooks/exhaustive-deps

  const options = useMemo<Record<string, string>>(() => {
    const file = settings?.files.find((f) => f.path === 'options.txt')
    return Object.fromEntries(file?.entries ?? [])
  }, [settings])
  const value = (key: string) => changes[key] ?? options[key]
  const count = Object.keys(changes).length
  const sliders = REMOTE_SLIDERS.filter((s) => options[s.key] !== undefined && Number.isFinite(s.read(options[s.key])))

  const save = async () => {
    if (count === 0) return
    setSaving(true)
    try {
      await api.sync.setRemoteSettings(entry.id, 'options.txt', changes)
      showNotice(t('sync.mobile.savedRemote'))
      onClose()
    } catch (e) {
      showApiError(e, t('common.serverUnreachable'))
    } finally {
      setSaving(false)
    }
  }

  return (
    <ModalShell title={entry.instance_name} onClose={onClose} maxWidth="max-w-lg">
      <div className="flex flex-col gap-5">
        <p className="text-[12.5px] leading-relaxed text-txt-secondary">{t('sync.mobile.remoteHint')}</p>
        {!settings ? (
          <div className="flex flex-col gap-4">
            {[0, 1, 2, 3].map((i) => <Skeleton key={i} className="h-8 w-full rounded" />)}
          </div>
        ) : sliders.length === 0 ? (
          <p className="text-[12.5px] text-txt-secondary">{t('sync.mobile.noOptions')}</p>
        ) : (
          <div className="flex flex-col gap-4">
            {sliders.map((s) => {
              const n = s.read(value(s.key))
              const shown = s.key === 'guiScale' && n === 0 ? t('sync.mobile.auto') : s.key === 'maxFps' && n >= 260 ? '∞' : `${n}${s.unit ?? ''}`
              return (
                <label key={s.key} className="flex flex-col gap-1.5">
                  <span className="flex items-baseline justify-between gap-3 text-[13px]">
                    <span className="text-txt-primary">{t(`sync.mobile.setting.${s.label}`)}</span>
                    <span className="font-semibold tabular-nums text-txt-secondary">{shown}</span>
                  </span>
                  <input
                    type="range"
                    min={s.min}
                    max={s.max}
                    value={n}
                    onChange={(e) => setChanges((c) => ({ ...c, [s.key]: s.write(Number(e.target.value)) }))}
                    className="w-full accent-[rgb(245_200_115)]"
                  />
                </label>
              )
            })}
          </div>
        )}
        <div className="flex justify-end gap-2">
          <button onClick={onClose} className="h-9 rounded-lg px-4 text-[12.5px] font-semibold text-txt-secondary transition-colors duration-150 hover:bg-white/[0.06] hover:text-txt-primary">
            {t('common.cancel')}
          </button>
          <button
            onClick={save}
            disabled={count === 0 || saving}
            className="h-9 rounded-lg bg-[rgb(245_200_115)] px-4 text-[12.5px] font-bold text-black transition-[transform,filter,opacity] duration-150 hover:brightness-110 active:scale-[0.97] disabled:opacity-40"
          >
            {saving ? t('sync.saving') : t('sync.mobile.saveRemote', { count })}
          </button>
        </div>
      </div>
    </ModalShell>
  )
}
