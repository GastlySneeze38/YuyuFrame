import { useEffect, useRef, useState } from 'react'
import { useNavigate } from 'react-router-dom'
import { create } from 'zustand'
import { useT } from '@/i18n'
import { useStore } from '@/stores/useStore'
import { useTauriEvent } from '@/hooks/useTauriEvent'
import { useIsMobile } from '@/mobile/useIsMobile'
import { CloudGlyph, useSyncAccess } from './SyncMark'

/**
 * « Mis à jour depuis un autre appareil » (2026-11-29).
 *
 * Quand une sync applique ici ce qu'un autre appareil a changé — les réglages
 * d'une instance (`sync_applied`, émis par le Rust), ou le profil du compte
 * (`SYNC_APPLIED_EVENT`, émis par `lib/profileSync.ts`) —, une petite carte
 * le dit en bas de l'écran.
 *
 * Faite pour ne pas déranger : pas une fenêtre qui bloque, aucun focus pris,
 * pas de son ; les changements qui arrivent ensemble se regroupent dans la
 * même carte ; elle s'en va seule après quelques secondes (le compte à
 * rebours s'arrête tant que la souris est dessus) et une croix la ferme.
 * Rien quand c'est cet appareil qui envoie.
 */

/** Émis par la sync du profil quand elle applique quelque chose venu d'ailleurs. */
export const SYNC_APPLIED_EVENT = 'yf-sync-applied'

interface Counts {
  settings: number
  files: number
  refs: number
  accounts: number
  skins: number
}

interface Entry extends Counts {
  /** `profile` pour le compte, sinon l'identifiant de l'instance. */
  key: string
}

const EMPTY: Counts = { settings: 0, files: 0, refs: 0, accounts: 0, skins: 0 }
const VISIBLE_MS = 7000

const useNotices = create<{ entries: Entry[]; push: (key: string, c: Partial<Counts>) => void; clear: () => void }>((set) => ({
  entries: [],
  push: (key, c) =>
    set((s) => {
      const found = s.entries.find((e) => e.key === key)
      const add = { ...EMPTY, ...c }
      if (found) {
        return {
          entries: s.entries.map((e) =>
            e.key === key
              ? { key, settings: e.settings + add.settings, files: e.files + add.files, refs: e.refs + add.refs, accounts: e.accounts + add.accounts, skins: e.skins + add.skins }
              : e,
          ),
        }
      }
      return { entries: [...s.entries, { key, ...add }] }
    }),
  clear: () => set({ entries: [] }),
}))

/** Monté une fois, à la racine de l'application. */
export function SyncNotice() {
  const t = useT()
  const navigate = useNavigate()
  const mobile = useIsMobile()
  const access = useSyncAccess()
  const instances = useStore((s) => s.instances)
  const { entries, push, clear } = useNotices()
  const [open, setOpen] = useState(false)
  const [hover, setHover] = useState(false)
  const timer = useRef<number | undefined>(undefined)

  useTauriEvent<{ instance_id: string; settings: number; files: number; refs: number }>('sync_applied', (p) => {
    push(p.instance_id, { settings: p.settings, files: p.files, refs: p.refs })
  })
  useEffect(() => {
    const onProfile = (e: Event) => push('profile', (e as CustomEvent<Partial<Counts>>).detail)
    window.addEventListener(SYNC_APPLIED_EVENT, onProfile)
    return () => window.removeEventListener(SYNC_APPLIED_EVENT, onProfile)
  }, [push])

  // Chaque nouveauté rouvre la carte et relance son compte à rebours.
  useEffect(() => {
    if (entries.length > 0) setOpen(true)
  }, [entries])
  useEffect(() => {
    window.clearTimeout(timer.current)
    if (!open || hover) return
    timer.current = window.setTimeout(() => setOpen(false), VISIBLE_MS)
    return () => window.clearTimeout(timer.current)
  }, [open, hover, entries])
  // Une fois sortie, on oublie ce qu'elle disait (après sa sortie).
  useEffect(() => {
    if (open) return
    const id = window.setTimeout(clear, 200)
    return () => window.clearTimeout(id)
  }, [open, clear])

  if (access !== 'on' || entries.length === 0) return null

  const nameOf = (key: string) => (key === 'profile' ? t('sync.notice.profile') : instances.find((i) => i.id === key)?.name ?? key)
  const detailOf = (e: Entry) =>
    [
      e.settings > 0 && t('sync.notice.settings', { count: e.settings }),
      e.files > 0 && t('sync.notice.files', { count: e.files }),
      e.refs > 0 && t('sync.notice.refs', { count: e.refs }),
      e.accounts > 0 && t('sync.notice.accounts', { count: e.accounts }),
      e.skins > 0 && t('sync.notice.skins', { count: e.skins }),
    ]
      .filter(Boolean)
      .join(' · ')
  const shown = entries.slice(0, 3)
  const more = entries.length - shown.length

  return (
    <div
      role="status"
      aria-live="polite"
      onMouseEnter={() => setHover(true)}
      onMouseLeave={() => setHover(false)}
      // Entrée un peu plus lente que la sortie : c'est le système qui répond.
      style={{
        opacity: open ? 1 : 0,
        transform: open ? 'none' : 'translateY(8px)',
        transition: open
          ? 'opacity 220ms cubic-bezier(0.23,1,0.32,1), transform 220ms cubic-bezier(0.23,1,0.32,1)'
          : 'opacity 150ms ease-out, transform 150ms ease-out',
        pointerEvents: open ? 'auto' : 'none',
      }}
      className={`fixed z-[70] flex flex-col gap-2 rounded-xl border border-[rgb(245_200_115/0.25)] bg-bg-raised/95 p-3 shadow-[0_10px_30px_rgba(0,0,0,0.45)] backdrop-blur-sm ${
        mobile ? 'inset-x-3 bottom-[max(16px,env(safe-area-inset-bottom))]' : 'bottom-5 right-5 w-[320px]'
      }`}
    >
      <div className="flex items-center gap-2">
        <span className="text-[rgb(245_200_115)]">
          <CloudGlyph state="ok" size={15} />
        </span>
        <span className="min-w-0 flex-1 truncate text-[12.5px] font-semibold text-txt-primary">{t('sync.notice.title')}</span>
        <button
          onClick={() => setOpen(false)}
          aria-label={t('sync.notice.close')}
          className="flex h-6 w-6 shrink-0 items-center justify-center rounded-md text-white/50 transition-colors duration-150 hover:bg-white/[0.08] hover:text-white"
        >
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2.2} strokeLinecap="round" className="h-3.5 w-3.5">
            <path d="M6 6l12 12M18 6L6 18" />
          </svg>
        </button>
      </div>
      <div className="flex flex-col gap-1 pl-[23px]">
        {shown.map((e) => (
          <p key={e.key} className="truncate text-[12px] text-txt-secondary">
            <span className="font-semibold text-txt-primary">{nameOf(e.key)}</span>
            {detailOf(e) && <span> · {detailOf(e)}</span>}
          </p>
        ))}
        {more > 0 && <p className="text-[11.5px] text-txt-secondary">{t('sync.notice.more', { count: more })}</p>}
      </div>
      <button
        onClick={() => { setOpen(false); navigate(entries.length === 1 && entries[0].key === 'profile' ? '/sync?v=profile' : '/sync?v=instances') }}
        className="self-end rounded-md px-2 py-1 text-[11.5px] font-semibold text-[rgb(245_200_115)] transition-colors duration-150 hover:bg-white/[0.06]"
      >
        {t('sync.notice.open')}
      </button>
    </div>
  )
}
