import { useEffect, useMemo, useState } from 'react'
import { api } from '@/api/client'
import { useT } from '@/i18n'
import { useStorePick } from '@/stores/useStore'
import { showApiError, showNotice } from '@/stores/useErrorToast'
import { formatBytes, formatRelativeTime } from '@/lib/format'
import { ScreenHeader } from '@/mobile/ui/ScreenHeader'
import { Sheet, SheetTitle } from '@/mobile/ui/Sheet'
import { TouchRange } from '@/mobile/ui/TouchRange'
import { CheckRow, LIST, Note, RowChevron, Section } from '@/mobile/ui/kit'
import { SkeletonRows } from '@/components/ui/Skeleton'
import type { Instance, RemoteSettings, SyncInstance, SyncUsage } from '@/types'

/**
 * La cloud sync sur téléphone (2026-11-28).
 *
 * Deux usages, parce que le téléphone ne lance pas les instances Java du PC :
 *
 * - **changer les réglages d'une instance du PC** depuis le téléphone : ils
 *   sont écrits sur le serveur, et le PC les prend avant son prochain
 *   lancement (`sync_remote_settings_set`) ;
 * - **partager les réglages** (touches, graphismes, son) entre une instance
 *   du téléphone et une instance du PC : seuls ceux qu'elles ont toutes les
 *   deux voyagent (`sync_link_set`).
 *
 * Une instance du téléphone peut aussi être synchronisée pour elle-même, comme
 * sur PC.
 */

type Options = Record<string, string>

/** Les réglages qu'on règle au curseur, avec leur conversion depuis `options.txt`. */
const SLIDERS: {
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

export default function MobileSync() {
  const t = useT()
  const { instances } = useStorePick('instances')
  const [cloud, setCloud] = useState<SyncInstance[] | null>(null)
  const [usage, setUsage] = useState<SyncUsage | null>(null)
  const [editing, setEditing] = useState<SyncInstance | null>(null)
  const [linking, setLinking] = useState<Instance | null>(null)
  const [links, setLinks] = useState<Record<string, number | null>>({})
  const [busy, setBusy] = useState<string | null>(null)

  const reload = () => {
    api.sync.list().then(setCloud).catch((e) => { setCloud([]); showApiError(e, t('common.serverUnreachable')) })
    api.sync.usage().then(setUsage).catch(() => {})
  }
  useEffect(reload, []) // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => {
    for (const i of instances) {
      api.sync.link(i.id).then((id) => setLinks((l) => ({ ...l, [i.id]: id }))).catch(() => {})
    }
  }, [instances])

  const byName = useMemo(() => new Map((cloud ?? []).map((c) => [c.instance_name, c])), [cloud])

  const syncLocal = async (i: Instance) => {
    setBusy(i.id)
    try {
      const outcome = await api.sync.push(i.id)
      showNotice(outcome.missing.length > 0 ? t('sync.missingAfter', { count: outcome.missing.length }) : t('sync.savedToCloud'))
      reload()
    } catch (e) {
      showApiError(e, t('common.serverUnreachable'))
    } finally {
      setBusy(null)
    }
  }

  return (
    <div className="flex h-full flex-col overflow-hidden bg-[rgb(var(--bg-primary))] text-txt-primary">
      <ScreenHeader title={t('sync.title')} subtitle={t('sync.mobile.subtitle')} />

      <div className="min-h-0 flex-1 overflow-y-auto overscroll-contain px-4 pb-[max(32px,env(safe-area-inset-bottom))] pt-4">
        <div className="flex flex-col gap-8">
          <Section title={t('sync.mobile.cloudSection')}>
            {cloud === null ? (
              <SkeletonRows count={3} />
            ) : cloud.length === 0 ? (
              <Note>{t('sync.mobile.cloudEmpty')}</Note>
            ) : (
              <div className={LIST}>
                {cloud.map((c) => (
                  <button key={c.id} onClick={() => setEditing(c)} className="press flex min-h-[60px] items-center gap-3 px-4 text-left active:bg-white/[0.04]">
                    <span className="flex min-w-0 flex-1 flex-col">
                      <span className="truncate text-[15px] font-semibold text-white">{c.instance_name}</span>
                      <span className="truncate text-[13px] text-white/55">
                        {c.mc_version} · {formatRelativeTime(Math.floor(new Date(c.updated_at).getTime() / 1000))}
                        {c.missing_count > 0 && ` · ${t('sync.mobile.manualCount', { count: c.missing_count })}`}
                      </span>
                    </span>
                    <RowChevron />
                  </button>
                ))}
              </div>
            )}
          </Section>

          <Section title={t('sync.mobile.phoneSection')}>
            {instances.length === 0 ? (
              <Note>{t('sync.createInstanceLine1')}</Note>
            ) : (
              <div className={LIST}>
                {instances.map((i) => {
                  const linked = links[i.id] ? (cloud ?? []).find((c) => c.id === links[i.id]) : undefined
                  const synced = byName.get(i.name)
                  return (
                    <div key={i.id} className="flex flex-col gap-2 px-4 py-3">
                      <div className="flex items-center gap-3">
                        <span className="flex min-w-0 flex-1 flex-col">
                          <span className="truncate text-[15px] font-semibold text-white">{i.name}</span>
                          <span className="truncate text-[13px] text-white/55">
                            {synced ? t('sync.savedTimeAgo', { time: formatRelativeTime(Math.floor(new Date(synced.updated_at).getTime() / 1000)) }) : t('sync.neverSaved')}
                          </span>
                        </span>
                        <button
                          onClick={() => syncLocal(i)}
                          disabled={busy !== null}
                          className="press h-10 shrink-0 rounded-xl bg-[rgb(var(--accent))] px-4 text-[14px] font-semibold text-white disabled:opacity-50"
                        >
                          {busy === i.id ? t('sync.saving') : t('sync.mobile.syncNow')}
                        </button>
                      </div>
                      <button onClick={() => setLinking(i)} className="press flex min-h-[44px] items-center gap-2 rounded-xl bg-white/[0.04] px-3 text-left">
                        <span className="min-w-0 flex-1 truncate text-[13px] text-white/70">
                          {linked ? t('sync.mobile.linkedTo', { name: linked.instance_name }) : t('sync.mobile.linkNone')}
                        </span>
                        <RowChevron />
                      </button>
                    </div>
                  )
                })}
              </div>
            )}
          </Section>

          <p className="px-1 text-center text-[13px] text-white/45">
            {usage ? t('sync.quotaFooter', { used: formatBytes(usage.used_bytes), max: formatBytes(usage.max_bytes) }) : t('sync.quotaFooterShort')}
          </p>
        </div>
      </div>

      <RemoteSettingsSheet entry={editing} onClose={() => setEditing(null)} />
      <LinkSheet
        instance={linking}
        cloud={(cloud ?? []).filter((c) => c.instance_name !== linking?.name)}
        current={linking ? links[linking.id] ?? null : null}
        onClose={() => setLinking(null)}
        onChange={(id) => linking && setLinks((l) => ({ ...l, [linking.id]: id }))}
      />
    </div>
  )
}

// ── Réglages d'une instance d'un autre appareil ─────────────────────────────

function RemoteSettingsSheet({ entry, onClose }: { entry: SyncInstance | null; onClose: () => void }) {
  const t = useT()
  const [settings, setSettings] = useState<RemoteSettings | null>(null)
  const [changes, setChanges] = useState<Options>({})
  const [query, setQuery] = useState('')
  const [all, setAll] = useState(false)
  const [saving, setSaving] = useState(false)

  useEffect(() => {
    setSettings(null)
    setChanges({})
    setQuery('')
    setAll(false)
    if (!entry) return
    api.sync.remoteSettings(entry.id).then(setSettings).catch((e) => showApiError(e, t('common.serverUnreachable')))
  }, [entry]) // eslint-disable-line react-hooks/exhaustive-deps

  const options: Options = useMemo(() => {
    const file = settings?.files.find((f) => f.path === 'options.txt')
    return Object.fromEntries(file?.entries ?? [])
  }, [settings])
  const value = (key: string) => changes[key] ?? options[key]
  const set = (key: string, v: string) => setChanges((c) => ({ ...c, [key]: v }))
  const count = Object.keys(changes).length

  const save = async () => {
    if (!entry || count === 0) return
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

  const needle = query.trim().toLowerCase()
  const rawKeys = Object.keys(options).filter((k) => !needle || k.toLowerCase().includes(needle))

  return (
    <Sheet
      open={entry !== null}
      onClose={onClose}
      full
      header={<SheetTitle>{entry?.instance_name}</SheetTitle>}
      footer={
        <button onClick={save} disabled={count === 0 || saving} className="press h-12 w-full rounded-2xl bg-[rgb(var(--accent))] text-[16px] font-bold text-white disabled:opacity-40">
          {saving ? t('sync.saving') : t('sync.mobile.saveRemote', { count })}
        </button>
      }
    >
      {!settings ? (
        <SkeletonRows count={6} />
      ) : Object.keys(options).length === 0 ? (
        <Note>{t('sync.mobile.noOptions')}</Note>
      ) : (
        <div className="flex flex-col gap-6">
          <p className="text-[13px] leading-relaxed text-white/55">{t('sync.mobile.remoteHint')}</p>
          <div className="flex flex-col gap-5">
            {SLIDERS.filter((s) => options[s.key] !== undefined && Number.isFinite(s.read(options[s.key]))).map((s) => {
              const n = s.read(value(s.key))
              return (
                <div key={s.key} className="flex flex-col gap-2">
                  <div className="flex items-baseline justify-between gap-3">
                    <span className="text-[15px] text-white">{t(`sync.mobile.setting.${s.label}`)}</span>
                    <span className="text-[15px] font-semibold tabular-nums text-white/80">
                      {s.key === 'guiScale' && n === 0 ? t('sync.mobile.auto') : s.key === 'maxFps' && n >= 260 ? '∞' : `${n}${s.unit ?? ''}`}
                    </span>
                  </div>
                  <TouchRange min={s.min} max={s.max} value={n} onChange={(v) => set(s.key, s.write(v))} label={t(`sync.mobile.setting.${s.label}`)} />
                </div>
              )
            })}
          </div>

          <div className="flex flex-col gap-3">
            <CheckRow label={t('sync.mobile.allSettings')} checked={all} onClick={() => setAll((v) => !v)} />
            {all && (
              <>
                <input
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                  placeholder={t('sync.mobile.searchSetting')}
                  className="h-11 rounded-xl border border-white/[0.08] bg-white/[0.04] px-3 text-[15px] text-white outline-none placeholder:text-white/35"
                />
                <div className={LIST}>
                  {rawKeys.slice(0, 200).map((k) => (
                    <label key={k} className="flex flex-col gap-1 px-4 py-2.5">
                      <span className="truncate font-mono text-[12px] text-white/55">{k}</span>
                      <input
                        defaultValue={value(k)}
                        onBlur={(e) => e.target.value !== options[k] && set(k, e.target.value)}
                        className="h-10 rounded-lg bg-white/[0.04] px-2.5 font-mono text-[14px] text-white outline-none"
                      />
                    </label>
                  ))}
                </div>
              </>
            )}
          </div>
        </div>
      )}
    </Sheet>
  )
}

// ── Réglages partagés avec une instance d'un autre appareil ─────────────────

function LinkSheet({ instance, cloud, current, onClose, onChange }: {
  instance: Instance | null
  cloud: SyncInstance[]
  current: number | null
  onClose: () => void
  onChange: (id: number | null) => void
}) {
  const t = useT()
  const [saving, setSaving] = useState(false)

  const choose = async (id: number | null) => {
    if (!instance) return
    setSaving(true)
    try {
      await api.sync.setLink(instance.id, id)
      onChange(id)
      showNotice(id === null ? t('sync.mobile.unlinked') : t('sync.mobile.linked'))
      onClose()
    } catch (e) {
      showApiError(e, t('common.serverUnreachable'))
    } finally {
      setSaving(false)
    }
  }

  return (
    <Sheet open={instance !== null} onClose={onClose} header={<SheetTitle>{t('sync.mobile.linkTitle')}</SheetTitle>}>
      <div className="flex flex-col gap-3">
        <p className="text-[13px] leading-relaxed text-white/55">{t('sync.mobile.linkHint', { name: instance?.name ?? '' })}</p>
        <div className={`flex flex-col ${saving ? 'pointer-events-none opacity-50' : ''}`}>
          <CheckRow label={t('sync.mobile.linkNone')} checked={current === null} onClick={() => choose(null)} />
          {cloud.map((c) => (
            <CheckRow key={c.id} label={c.instance_name} sub={c.mc_version} checked={current === c.id} onClick={() => choose(c.id)} />
          ))}
        </div>
      </div>
    </Sheet>
  )
}
