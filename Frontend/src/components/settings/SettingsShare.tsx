import { useEffect, useState } from 'react'
import { api } from '@/api/client'
import { ModalShell } from '@/components/ui/ModalShell'
import { ShareLinkButton } from '@/components/ui/ShareLinkButton'
import { ShareLinkInput } from '@/components/ui/ShareLinkInput'
import {
  applySettingChanges,
  currentSettingsText,
  settingsChanges,
  SHARED_SETTINGS,
  type SettingChange,
} from '@/lib/launcherSettingsShare'
import { showError } from '@/stores/useErrorToast'
import { useT } from '@/i18n'

/**
 * Partage des paramètres du launcher (`lib/launcherSettingsShare.ts`) :
 * - `SettingsShareModal` : « Partager » dans l'en-tête de la page — ce qui
 *   part, le lien, et un champ pour appliquer un lien reçu ;
 * - `SettingsLinkModal` : un lien à appliquer (paramètres optimisés du
 *   créateur, ou lien cliqué, `App.tsx`).
 *
 * Rien ne s'applique sans être montré : la liste des changements (« actuel →
 * nouveau ») précède le bouton, et un réglage déjà à la bonne valeur n'y
 * figure pas.
 */

/** Appliquer un lien de paramètres : aperçu des changements, puis application. */
export function SettingsLinkApply({ initialLink, onApplied }: { initialLink?: string; onApplied?: () => void }) {
  const t = useT()
  const [changes, setChanges] = useState<SettingChange[] | null>(null)
  const [busy, setBusy] = useState(false)
  const [applied, setApplied] = useState<number | null>(null)

  const load = async (text: string) => {
    setChanges(null)
    setApplied(null)
    try {
      setChanges(await settingsChanges(await api.shareLink.read('settings', text)))
    } catch (e) {
      showError(e)
    }
  }

  const apply = async () => {
    if (!changes) return
    setBusy(true)
    try {
      await applySettingChanges(changes)
      setApplied(changes.length)
      setChanges(null)
      onApplied?.()
    } catch (e) {
      showError(e)
    } finally {
      setBusy(false)
    }
  }

  return (
    <div className="flex flex-col gap-3">
      <ShareLinkInput kind="settings" value={initialLink} placeholder="yuyuframe://settings/…" onReady={load} />

      {changes && changes.length === 0 && <p className="text-[12px] text-txt-muted">{t('settingsShare.nothingChanges')}</p>}

      {changes && changes.length > 0 && (
        <>
          <div className="flex flex-col divide-y divide-white/5 rounded-xl border border-line bg-surface-2">
            {changes.map(({ setting, current, next }) => (
              <div key={setting.key} className="flex items-center justify-between gap-3 px-3.5 py-2">
                <span className="min-w-0 truncate text-[12px] text-txt-secondary">{t(setting.label)}</span>
                <span className="shrink-0 text-[12px]">
                  <span className="text-txt-muted">{setting.format(current, t)}</span>
                  <span className="px-1.5 text-txt-muted">→</span>
                  <span className="font-semibold text-txt-primary">{setting.format(next, t)}</span>
                </span>
              </div>
            ))}
          </div>
          <button
            onClick={apply}
            disabled={busy}
            className="w-fit rounded-xl bg-accent px-4 py-2 text-[12.5px] font-bold text-white transition-colors hover:bg-accent-hover disabled:opacity-40"
          >
            {busy ? t('common.loading') : t('settingsShare.applyAction', { count: changes.length })}
          </button>
        </>
      )}

      {applied !== null && (
        <p className="text-[12px] text-[rgba(134,239,172,0.85)]">{t('settingsShare.applied', { count: applied })}</p>
      )}
    </div>
  )
}

export function SettingsShareModal({ onClose, onApplied }: { onClose: () => void; onApplied?: () => void }) {
  const t = useT()
  const [current, setCurrent] = useState<Record<string, string> | null>(null)

  // Ce qui partira, affiché tel quel : on sait ce qu'on envoie.
  useEffect(() => {
    let alive = true
    currentSettingsText()
      .then((text) => {
        if (!alive) return
        const values: Record<string, string> = {}
        for (const line of text.split('\n')) {
          const sep = line.indexOf('=')
          values[line.slice(0, sep)] = line.slice(sep + 1)
        }
        setCurrent(values)
      })
      .catch(() => setCurrent({}))
    return () => { alive = false }
  }, [])

  return (
    <ModalShell title={t('settingsShare.shareTitle')} onClose={onClose}>
      <div className="flex flex-col gap-4 py-2">
        <p className="text-[12.5px] leading-relaxed text-txt-secondary">{t('settingsShare.shareDesc')}</p>

        {current && (
          <div className="flex flex-col divide-y divide-white/5 rounded-xl border border-line bg-surface-2">
            {SHARED_SETTINGS.map((s) => {
              const raw = current[s.key]
              const value = raw === undefined ? undefined : s.parse(raw)
              return (
                <div key={s.key} className="flex items-center justify-between gap-3 px-3.5 py-1.5">
                  <span className="min-w-0 truncate text-[12px] text-txt-secondary">{t(s.label)}</span>
                  <span className="shrink-0 text-[12px] font-semibold text-txt-primary">
                    {value === undefined ? '—' : s.format(value, t)}
                  </span>
                </div>
              )
            })}
          </div>
        )}
        <p className="text-[11px] text-txt-muted">{t('settingsShare.notShared')}</p>

        <ShareLinkButton make={async () => api.shareLink.build('settings', await currentSettingsText())} />

        <div className="h-px bg-white/6" />

        <p className="text-[12.5px] font-semibold text-txt-primary">{t('settingsShare.applyTitle')}</p>
        <SettingsLinkApply onApplied={onApplied} />
      </div>
    </ModalShell>
  )
}

/** Un lien précis à appliquer : paramètres optimisés, ou lien cliqué. */
export function SettingsLinkModal({
  link,
  title,
  desc,
  onClose,
  onApplied,
}: {
  link: string
  /** Par défaut : « Paramètres partagés » (lien cliqué). */
  title?: string
  desc?: string
  onClose: () => void
  /** La page Paramètres relit ce qu'elle garde hors du magasin (statistiques). */
  onApplied?: () => void
}) {
  const t = useT()
  // Le lien est déjà connu : il n'a pas à être montré (une ligne
  // d'idéogrammes qui ne dit rien à personne). On le lit tout de suite, et la
  // fenêtre ne montre que ce qui va changer (2026-11-30).
  const [changes, setChanges] = useState<SettingChange[] | null>(null)
  const [failed, setFailed] = useState(false)
  const [busy, setBusy] = useState(false)
  const [applied, setApplied] = useState<number | null>(null)

  useEffect(() => {
    if (!link) return
    let alive = true
    api.shareLink
      .read('settings', link)
      .then(settingsChanges)
      .then((c) => { if (alive) setChanges(c) })
      .catch((e) => { if (alive) { setFailed(true); showError(e) } })
    return () => { alive = false }
  }, [link])

  const apply = async () => {
    if (!changes) return
    setBusy(true)
    try {
      await applySettingChanges(changes)
      setApplied(changes.length)
      onApplied?.()
    } catch (e) {
      showError(e)
    } finally {
      setBusy(false)
    }
  }

  // Un état final (déjà à jour, appliqué) : une phrase et « Fermer ».
  const done = applied !== null ? t('settingsShare.applied', { count: applied }) : changes?.length === 0 ? t('settingsShare.nothingChanges') : null

  return (
    <ModalShell title={title ?? t('settingsShare.receivedTitle')} onClose={onClose} maxWidth="max-w-md">
      <div className="flex flex-col gap-5 pb-1 pt-1">
        {desc && !done && <p className="-mt-1 text-[13px] leading-relaxed text-txt-secondary">{desc}</p>}

        {!link ? (
          <p className="text-[13px] text-txt-muted">{t('settingsShare.optimizedSoon')}</p>
        ) : done ? (
          <div className="flex flex-col items-center gap-3 py-4 text-center">
            <span className="flex h-11 w-11 items-center justify-center rounded-full bg-[rgba(74,222,128,0.12)] text-[rgb(134,239,172)]">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2.4} strokeLinecap="round" strokeLinejoin="round" className="h-5 w-5">
                <path d="M5 12.5l4.5 4.5L19 7.5" />
              </svg>
            </span>
            <p className="text-[13.5px] font-semibold text-txt-primary">{done}</p>
          </div>
        ) : failed ? null : changes === null ? (
          <div className="flex flex-col gap-2.5">
            {[0, 1, 2].map((i) => <div key={i} className="h-4 animate-pulse rounded bg-white/[0.05]" />)}
          </div>
        ) : (
          // Le libellé et la nouvelle valeur : l'ancienne passe en bulle.
          <ul className="flex flex-col">
            {changes.map(({ setting, current, next }) => (
              <li
                key={setting.key}
                title={`${setting.format(current, t)} → ${setting.format(next, t)}`}
                className="flex items-center justify-between gap-4 border-b border-white/[0.06] py-2.5 last:border-b-0"
              >
                <span className="min-w-0 truncate text-[13px] text-txt-secondary">{t(setting.label)}</span>
                <span className="shrink-0 text-[13px] font-semibold text-txt-primary">{setting.format(next, t)}</span>
              </li>
            ))}
          </ul>
        )}

        <div className={`flex gap-2 ${done ? 'justify-center' : 'justify-end'}`}>
          {done || failed || !link ? (
            <button onClick={onClose} className="h-10 rounded-xl bg-white/[0.07] px-5 text-[13px] font-semibold text-txt-primary transition-colors duration-150 hover:bg-white/[0.11] active:scale-[0.97]">
              {t('common.close')}
            </button>
          ) : (
            <>
              <button onClick={onClose} className="h-10 rounded-xl px-4 text-[13px] font-semibold text-txt-secondary transition-colors duration-150 hover:text-txt-primary">
                {t('common.cancel')}
              </button>
              <button
                onClick={apply}
                disabled={busy || !changes}
                className="h-10 rounded-xl bg-accent px-5 text-[13px] font-bold text-white transition-[background-color,transform] duration-150 hover:bg-accent-hover active:scale-[0.97] disabled:opacity-40"
              >
                {busy ? t('common.loading') : t('settingsShare.applyAction', { count: changes?.length ?? 0 })}
              </button>
            </>
          )}
        </div>
      </div>
    </ModalShell>
  )
}
