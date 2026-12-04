import { useEffect, type MouseEvent } from 'react'
import { useNavigate } from 'react-router-dom'
import { useStorePick } from '@/stores/useStore'
import { useFleet } from '@/stores/useFleet'
import { useSyncState } from '@/stores/useSyncState'
import { SYNC_ENABLED, SYNC_FLAG } from '@/config/features'
import { entryForLocal, rowState, WARN, type RowState } from '@/lib/syncShared'
import { useT } from '@/i18n'
import type { Instance } from '@/types'

/**
 * Le petit nuage de la sync, posé à côté de tout ce qui se synchronise
 * (2026-11-29) : une instance dans la liste, l'instance choisie de l'accueil,
 * ses réglages, sa liste de serveurs. Discret — gris ou or pâle, sans
 * libellé —, il dit l'état au survol et mène à l'écran Sync au clic.
 *
 * Sans abonnement, c'est un nuage barré qui mène aux offres : la sync existe,
 * on voit qu'elle n'est pas là.
 */

/** Ce que le compte peut faire de la sync : rien à montrer, la proposer, ou l'utiliser. */
export type SyncAccess = 'hidden' | 'locked' | 'on'

export function useSyncAccess(): SyncAccess {
  const allowedByFleet = useFleet((s) => s.isEnabled(SYNC_FLAG))
  const { yuyuSignedIn, isPremium } = useStorePick('yuyuSignedIn', 'isPremium', 'yuyuPlan', 'yuyuPlanExpiresAt')
  const visible = SYNC_ENABLED && allowedByFleet
  const on = visible && yuyuSignedIn && isPremium()
  const { ensure, clear } = useSyncState.getState()
  useEffect(() => { if (on) ensure(); else clear() }, [on, ensure, clear])
  return !visible ? 'hidden' : on ? 'on' : 'locked'
}

/** L'état de sync d'une instance de cet appareil, et son entrée du cloud. */
export function useInstanceSync(instance: Pick<Instance, 'id' | 'name'>) {
  const overview = useSyncState((s) => s.overview)
  const cloud = useSyncState((s) => s.cloud)
  const status = overview?.instances.find((s) => s.instance_id === instance.id)
  const state: RowState | null = overview ? rowState(status, overview.auto) : null
  return { state, status, entry: entryForLocal(instance, cloud, overview?.instances) }
}

const GOLD = 'rgb(245 200 115)'
const RED = 'rgb(255 107 99)'
const GREY = 'rgba(255,255,255,0.38)'

export function SyncMark({ instance, size = 14, className = '', passive = false }: {
  instance: Pick<Instance, 'id' | 'name'>
  size?: number
  className?: string
  /** Dans un élément déjà cliquable (une carte-bouton) : l'état seul, sans
   *  clic — un bouton ne peut pas en contenir un autre. */
  passive?: boolean
}) {
  const t = useT()
  const navigate = useNavigate()
  const access = useSyncAccess()
  const { state } = useInstanceSync(instance)
  if (access === 'hidden') return null

  const locked = access === 'locked'
  const color = locked || !state ? GREY : WARN.has(state) ? RED : state === 'ok' || state === 'syncing' ? GOLD : GREY
  const label = locked ? t('sync.mark.locked') : state ? `${t(`sync.row.${state}`)} · ${t('sync.mark.open')}` : t('sync.title')

  const go = (e: MouseEvent) => {
    // La carte autour a son propre clic (choisir l'instance) : on s'arrête là.
    e.stopPropagation()
    navigate(locked ? '/plans' : `/sync?i=${encodeURIComponent(instance.id)}`)
  }

  if (passive) {
    return (
      <span title={label} style={{ color }} className={`relative inline-flex shrink-0 items-center justify-center opacity-80 ${className}`}>
        <CloudGlyph state={locked ? 'locked' : state} size={size} />
      </span>
    )
  }

  return (
    <button
      onClick={go}
      title={label}
      aria-label={label}
      style={{ color }}
      className={`relative inline-flex shrink-0 items-center justify-center rounded-md p-0.5 opacity-80 transition-[opacity,transform,background-color] duration-150 hover:bg-white/[0.08] hover:opacity-100 active:scale-[0.9] ${className}`}
    >
      <CloudGlyph state={locked ? 'locked' : state} size={size} />
      {state === 'syncing' && !locked && (
        <span className="paid-live absolute right-0 top-0 h-1.5 w-1.5 rounded-full" style={{ background: GOLD }} />
      )}
    </button>
  )
}

/**
 * Le nuage de ce que la sync **du compte** fait voyager (réglages du
 * launcher, comptes hors ligne, skins publiés) : pas d'état par élément, tout
 * part dans le même petit bloc. Or quand la sync tourne, gris barré quand elle
 * est coupée ; au clic, l'onglet Profil de l'écran Sync. Sans abonnement,
 * barré et vers les offres, comme `SyncMark`.
 */
export function ProfileSyncMark({ size = 13, className = '', passive = false }: { size?: number; className?: string; passive?: boolean }) {
  const t = useT()
  const navigate = useNavigate()
  const access = useSyncAccess()
  const auto = useSyncState((s) => s.overview?.auto ?? true)
  if (access === 'hidden') return null

  const locked = access === 'locked'
  const on = !locked && auto
  const color = on ? GOLD : GREY
  const label = locked ? t('sync.mark.locked') : on ? t('sync.mark.profile') : t('sync.row.off')
  const glyph = <CloudGlyph state={locked ? 'locked' : on ? 'ok' : 'off'} size={size} />

  if (passive) {
    return (
      <span title={label} style={{ color }} className={`inline-flex shrink-0 items-center opacity-80 ${className}`}>
        {glyph}
      </span>
    )
  }
  return (
    <button
      onClick={(e) => { e.stopPropagation(); navigate(locked ? '/plans' : '/sync?v=profile') }}
      onPointerDown={(e) => e.stopPropagation()}
      title={label}
      aria-label={label}
      style={{ color }}
      className={`inline-flex shrink-0 items-center justify-center rounded-md p-0.5 opacity-80 transition-[opacity,transform,background-color] duration-150 hover:bg-white/[0.08] hover:opacity-100 active:scale-[0.9] ${className}`}
    >
      {glyph}
    </button>
  )
}

/// Le nuage, et ce qu'il porte : une coche (synchronisée), un point
/// d'exclamation (à regarder), une barre (pas de sync).
export function CloudGlyph({ state, size = 14 }: { state: RowState | 'locked' | null; size?: number }) {
  const mark =
    state === 'ok' ? <path d="M9.4 13.4l1.9 1.9 3.5-3.7" />
    : state && state !== 'locked' && WARN.has(state) ? <path d="M12 10.2v3.2M12 16.2h.01" />
    : state === 'locked' || state === 'off' ? <path d="M4.5 4.5l15 15" />
    : null
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.9} strokeLinecap="round" strokeLinejoin="round" width={size} height={size}>
      <path d="M7 18.5a4.5 4.5 0 01-.6-8.96A6 6 0 0118 9a4 4 0 01-1 9.5H7z" />
      {mark}
    </svg>
  )
}
