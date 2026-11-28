import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { useNavigate } from 'react-router-dom'
import { api } from '@/api/client'
import { useStore, useStorePick } from '@/stores/useStore'
import type { Instance, InstanceSyncStatus, SyncInstance, SyncOverview, SyncUsage } from '@/types'
import { formatBytes } from '@/lib/format'
import { relativeTime } from '@/lib/friends'
import { loaderColor } from '@/lib/loader'
import { PremiumGate } from '@/components/ui/PremiumGate'
import { OrphanCloudCard } from '@/components/sync/OrphanCloudCard'
import { InstanceIcon } from '@/components/instances/InstanceIcon'
import { PageHeader } from '@/components/ui/PageHeader'
import { Toggle } from '@/components/ui/Toggle'
import { Skeleton } from '@/components/ui/Skeleton'
import { showError, showApiError, showNotice } from '@/stores/useErrorToast'
import { isNetworkError } from '@/lib/apiError'
import { useTauriEvent } from '@/hooks/useTauriEvent'
import { SYNC_ENABLED, SYNC_FLAG } from '@/config/features'
import { useFleet } from '@/stores/useFleet'
import { useT } from '@/i18n'

/// Au-delà, la liste se replie et une recherche apparaît.
const COLLAPSE_ABOVE = 8

/// L'état d'une instance tel que l'écran le dit.
type RowState = 'syncing' | 'ok' | 'pending' | 'off' | 'quota' | 'too_big' | 'offline' | 'other'

function rowState(status: InstanceSyncStatus | undefined, auto: boolean): RowState {
  if (!status) return auto ? 'pending' : 'off'
  if (status.syncing) return 'syncing'
  if (status.issue) return status.issue.kind
  if (status.synced_at > 0) return 'ok'
  return auto ? 'pending' : 'off'
}

/// Couleur de la pastille : vert = à jour, accent = en cours, ambre = à
/// vérifier, gris = rien à dire.
const DOT: Record<RowState, string> = {
  syncing: 'bg-[rgb(var(--accent))]',
  ok: 'bg-[rgb(74,222,128)]',
  pending: 'bg-[rgba(255,255,255,0.25)]',
  off: 'bg-[rgba(255,255,255,0.15)]',
  quota: 'bg-[rgb(251,191,36)]',
  too_big: 'bg-[rgb(251,191,36)]',
  offline: 'bg-[rgba(255,255,255,0.35)]',
  other: 'bg-[rgb(248,113,113)]',
}

// ── Tuiles ────────────────────────────────────────────────────────────────────

/** « à l'instant », « il y a 12 secondes »… qui se met à jour tout seul, et
 *  seul : toutes les secondes la première minute, puis plus rarement. */
function LiveAgo({ at, format }: { at: number; format?: (time: string) => string }) {
  const language = useStore((s) => s.language)
  const [now, setNow] = useState(Date.now())
  const age = now - at * 1000
  const every = age < 60_000 ? 1000 : age < 3_600_000 ? 15_000 : 60_000
  useEffect(() => {
    const timer = window.setTimeout(() => setNow(Date.now()), every)
    return () => window.clearTimeout(timer)
  }, [now, every])
  // Une horloge un peu en avance sur celle du PC ne doit pas afficher « dans 2 secondes ».
  const time = relativeTime(new Date(Math.min(at * 1000, now)).toISOString(), language, now)
  return <>{format ? format(time) : time}</>
}

function StatTile({ label, value, sub, children }: { label: string; value: React.ReactNode; sub?: string; children?: React.ReactNode }) {
  return (
    <div className="flex min-w-0 flex-col gap-1 rounded-2xl border border-line bg-surface-1 px-4 py-3.5">
      <span className="text-[10px] font-bold uppercase tracking-[0.1em] text-txt-muted">{label}</span>
      <span className="truncate text-[20px] font-black tabular-nums tracking-[-0.02em] text-txt-primary">{value}</span>
      {children}
      {sub && <span className="truncate text-[11px] text-txt-muted">{sub}</span>}
    </div>
  )
}

/// Barre de place : `scaleX` plutôt qu'une largeur, la transition reste sur
/// le compositeur.
function Meter({ ratio }: { ratio: number }) {
  const clamped = Math.max(0, Math.min(1, ratio))
  const tone = clamped > 0.9 ? 'bg-[rgb(251,191,36)]' : 'bg-[rgb(var(--accent))]'
  return (
    <div className="h-1 w-full overflow-hidden rounded-full bg-[rgba(255,255,255,0.06)]">
      <div
        className={`h-full w-full origin-left rounded-full transition-transform duration-500 ease-[cubic-bezier(0.23,1,0.32,1)] ${tone}`}
        style={{ transform: `scaleX(${clamped})` }}
      />
    </div>
  )
}

// ── Contenu ───────────────────────────────────────────────────────────────────

function SyncContent() {
  const t = useT()
  const navigate = useNavigate()
  const language = useStore((s) => s.language)
  const { instances, addInstance } = useStorePick('instances', 'addInstance')

  const [overview, setOverview] = useState<SyncOverview | null>(null)
  const [cloud, setCloud] = useState<SyncInstance[]>([])
  const [usage, setUsage] = useState<SyncUsage | null>(null)
  const [query, setQuery] = useState('')
  const [expanded, setExpanded] = useState(false)

  useEffect(() => { api.analytics.track('sync_page_viewed') }, [])

  const loadOverview = useCallback(() => {
    api.sync.overview().then(setOverview).catch(() => {})
  }, [])

  const loadCloud = useCallback(() => {
    api.sync.list()
      .then(setCloud)
      // Hors ligne, le badge de la barre de titre le dit déjà.
      .catch((e) => { if (!isNetworkError(e)) showError(e) })
    api.sync.usage().then(setUsage).catch(() => {})
  }, [])

  useEffect(() => { loadOverview(); loadCloud() }, [loadOverview, loadCloud])

  // Chaque instance qui commence ou finit prévient : l'état local se relit
  // aussitôt, le serveur un peu après, une fois la rafale passée.
  const cloudTimer = useRef<number | undefined>(undefined)
  useTauriEvent('sync_status', () => {
    loadOverview()
    window.clearTimeout(cloudTimer.current)
    cloudTimer.current = window.setTimeout(loadCloud, 600)
  })
  useEffect(() => () => window.clearTimeout(cloudTimer.current), [])

  const auto = overview?.auto ?? true
  const toggleAuto = async () => {
    const next = !auto
    setOverview((o) => (o ? { ...o, auto: next } : o))
    try {
      await api.sync.setAuto(next)
    } catch (e) {
      setOverview((o) => (o ? { ...o, auto: !next } : o))
      showApiError(e, t('common.serverUnreachable'))
    }
  }

  const byId = useMemo(() => new Map((overview?.instances ?? []).map((s) => [s.instance_id, s])), [overview])
  const cloudByName = useMemo(() => new Map(cloud.map((c) => [c.instance_name, c])), [cloud])

  // ── Chiffres ──
  const stats = useMemo(() => {
    const rows = instances.map((i) => rowState(byId.get(i.id), auto))
    const upToDate = rows.filter((r) => r === 'ok').length
    const syncing = rows.filter((r) => r === 'syncing').length
    const issues = rows.filter((r) => r === 'quota' || r === 'too_big' || r === 'other').length
    const waitingForRoom = rows.filter((r) => r === 'quota').length
    const last = Math.max(0, ...(overview?.instances ?? []).map((s) => s.synced_at))
    const manual = (overview?.instances ?? []).reduce((n, s) => n + s.missing, 0)
    return { upToDate, syncing, issues, waitingForRoom, last, manual }
  }, [instances, byId, auto, overview])

  const busy = stats.syncing > 0 || !!overview?.sweeping
  const headline = !auto
    ? { text: t('sync.stateOff'), dot: DOT.off }
    : busy
      ? { text: t('sync.stateSyncing'), dot: DOT.syncing }
      : stats.issues > 0
        ? { text: t('sync.stateIssues', { count: stats.issues }), dot: DOT.quota }
        : { text: t('sync.stateUpToDate'), dot: DOT.ok }

  // ── Liste ──
  const { shown, hidden } = useMemo(() => {
    const needle = query.trim().toLowerCase()
    const matching = needle
      ? instances.filter((i) => i.name.toLowerCase().includes(needle) || i.mc_version.includes(needle))
      : instances
    // Ce qui demande un regard d'abord, puis ce qui bouge, puis le reste.
    const weight: Record<RowState, number> = { other: 0, too_big: 0, quota: 1, syncing: 2, offline: 3, pending: 4, off: 4, ok: 5 }
    const ordered = [...matching].sort((a, b) =>
      weight[rowState(byId.get(a.id), auto)] - weight[rowState(byId.get(b.id), auto)]
      || Number(b.favorite) - Number(a.favorite)
      || a.name.localeCompare(b.name))
    if (needle || expanded || ordered.length <= COLLAPSE_ABOVE) return { shown: ordered, hidden: 0 }
    return { shown: ordered.slice(0, COLLAPSE_ABOVE), hidden: ordered.length - COLLAPSE_ABOVE }
  }, [instances, byId, auto, query, expanded])

  const orphans = cloud.filter((c) => !instances.some((i) => i.name === c.instance_name))

  const handleRestore = async (ci: SyncInstance) => {
    try {
      const created = await api.instances.create(ci.instance_name, ci.mc_version, ci.loader, ci.ram_mb)
      addInstance(created)
      const outcome = await api.sync.pull(ci.id, created.id)
      showNotice(outcome.missing.length > 0 ? t('sync.missingAfter', { count: outcome.missing.length }) : t('sync.dataRestored'))
      loadOverview()
      loadCloud()
    } catch (e) { showApiError(e, t('common.serverUnreachable')) }
  }

  const handleOrphanDelete = async (id: number) => {
    try {
      await api.sync.delete(id)
      setCloud((prev) => prev.filter((c) => c.id !== id))
      api.sync.usage().then(setUsage).catch(() => {})
    } catch (e) { showApiError(e, t('common.serverUnreachable')) }
  }

  const rowLabel = (state: RowState, status: InstanceSyncStatus | undefined) => {
    switch (state) {
      case 'ok': return <LiveAgo at={status!.synced_at} format={(time) => t('sync.rowOk', { time })} />
      case 'syncing': return t('sync.stateSyncing')
      case 'pending': return t('sync.rowPending')
      case 'off': return t('sync.rowOff')
      case 'quota': return t('sync.rowQuota')
      case 'too_big': return t('sync.rowTooBig')
      case 'offline': return t('sync.rowOffline')
      case 'other': return t('sync.rowOther')
    }
  }

  if (instances.length === 0 && orphans.length === 0 && overview) {
    return (
      <div className="flex flex-col items-center gap-2 py-8">
        <div className="text-[24px] opacity-[0.18]">🧱</div>
        <p className="text-center text-[12px] text-txt-muted">
          {t('sync.createInstanceLine1')}<br />{t('sync.createInstanceLine2')}
        </p>
      </div>
    )
  }

  return (
    <div className="mx-auto flex w-full max-w-[880px] flex-col gap-4">
      {/* ── Interrupteur ── */}
      <div className="flex items-center gap-4 rounded-2xl border border-line bg-surface-1 px-5 py-4">
        <div className="min-w-0 flex-1">
          <div className="flex items-center gap-2.5">
            <h2 className="text-[14px] font-bold text-txt-primary">{t('sync.autoTitle')}</h2>
            <span className="flex items-center gap-1.5 rounded-full bg-[rgba(255,255,255,0.05)] px-2 py-0.5">
              <span className={`h-1.5 w-1.5 rounded-full ${headline.dot} ${busy && auto ? 'animate-pulse' : ''}`} />
              <span className="text-[10.5px] font-semibold text-txt-secondary">{headline.text}</span>
            </span>
          </div>
          <p className="mt-1 text-[11.5px] leading-relaxed text-txt-muted">
            {auto ? t('sync.autoText') : t('sync.autoOffText')}
          </p>
        </div>
        {overview ? <Toggle checked={auto} onChange={toggleAuto} title={t('sync.autoTitle')} /> : <Skeleton className="h-6 w-11 rounded-full" />}
      </div>

      {/* ── Chiffres ── */}
      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        <StatTile
          label={t('sync.statInstances')}
          value={overview ? `${stats.upToDate} / ${instances.length}` : '—'}
          sub={t('sync.statInstancesSub')}
        />
        <StatTile
          label={t('sync.statSpace')}
          value={usage ? formatBytes(usage.used_bytes) : '—'}
          sub={usage ? t('sync.statSpaceSub', { max: formatBytes(usage.max_bytes), count: usage.instances }) : undefined}
        >
          <Meter ratio={usage ? usage.used_bytes / usage.max_bytes : 0} />
        </StatTile>
        <StatTile
          label={t('sync.statLast')}
          value={busy ? t('sync.stateSyncing') : stats.last > 0 ? <LiveAgo at={stats.last} /> : t('sync.statLastNever')}
          sub={t('sync.statLastSub')}
        />
        <StatTile
          label={t('sync.statManual')}
          value={overview ? String(stats.manual) : '—'}
          sub={t('sync.statManualSub')}
        />
      </div>

      {/* La place du compte est pleine : on le dit une fois, au-dessus de la liste. */}
      {stats.waitingForRoom > 0 && (
        <div className="rounded-xl border border-[rgba(251,191,36,0.25)] bg-[rgba(251,191,36,0.06)] px-4 py-2.5 text-[11.5px] leading-relaxed text-[rgba(251,191,36,0.9)]">
          {t('sync.issueQuota', { count: stats.waitingForRoom })}
        </div>
      )}

      {/* ── Instances ── */}
      <div className="flex flex-col gap-2">
        <div className="flex items-center justify-between gap-3">
          <span className="text-[10px] font-bold uppercase tracking-[0.1em] text-txt-muted">{t('sync.listTitle')}</span>
          {instances.length > COLLAPSE_ABOVE && (
            <input
              value={query}
              onChange={(e) => setQuery(e.target.value)}
              placeholder={t('sync.searchPlaceholder')}
              className="h-8 w-[220px] rounded-lg border border-line bg-surface-1 px-3 text-[12px] text-txt-primary outline-none transition-colors duration-150 placeholder:text-txt-muted focus:border-accent/45"
            />
          )}
        </div>

        <div className="overflow-hidden rounded-2xl border border-line bg-surface-1">
          {!overview
            ? Array.from({ length: Math.min(4, instances.length || 4) }, (_, i) => (
                <div key={i} className="flex items-center gap-3 border-t border-line-soft px-4 py-3 first:border-t-0">
                  <Skeleton className="h-8 w-8 rounded-xl" />
                  <Skeleton className="h-3 w-40 rounded" />
                </div>
              ))
            : shown.map((inst) => (
                <InstanceRow
                  key={inst.id}
                  instance={inst}
                  state={rowState(byId.get(inst.id), auto)}
                  label={rowLabel(rowState(byId.get(inst.id), auto), byId.get(inst.id))}
                  status={byId.get(inst.id)}
                  cloud={cloudByName.get(inst.name)}
                  onOpen={(id) => navigate(`/sync/${id}`)}
                />
              ))}
        </div>

        {hidden > 0 && (
          <button
            onClick={() => setExpanded(true)}
            className="self-center py-1 text-[11px] font-semibold text-txt-muted transition-colors duration-150 hover:text-txt-secondary"
          >
            {t('sync.showAll', { count: hidden })}
          </button>
        )}
        {expanded && !query && instances.length > COLLAPSE_ABOVE && (
          <button
            onClick={() => setExpanded(false)}
            className="self-center py-1 text-[11px] font-semibold text-txt-muted transition-colors duration-150 hover:text-txt-secondary"
          >
            {t('sync.showLess')}
          </button>
        )}
      </div>

      {/* ── Ce qui n'existe que sur un autre appareil ── */}
      {orphans.length > 0 && (
        <div className="flex flex-col gap-2">
          <span className="text-[10px] font-bold uppercase tracking-[0.1em] text-txt-muted">{t('sync.cloudNoLocalInstance')}</span>
          {orphans.map((ci) => (
            <OrphanCloudCard key={ci.id} ci={ci} onRestore={handleRestore} onDelete={handleOrphanDelete} />
          ))}
        </div>
      )}

      <p className="text-center text-[10px] text-txt-muted/70">{t('sync.quotaFooterShort')}</p>
    </div>
  )
}

/// Une ligne de lecture : rien à cliquer pour synchroniser, seulement le
/// détail de ce qui est sur le serveur.
function InstanceRow({ instance, state, label, status, cloud, onOpen }: {
  instance: Instance
  state: RowState
  label: React.ReactNode
  status: InstanceSyncStatus | undefined
  cloud: SyncInstance | undefined
  onOpen: (syncId: number) => void
}) {
  const t = useT()
  const syncId = status?.sync_id ?? cloud?.id ?? null
  const warn = state === 'quota' || state === 'too_big' || state === 'other'
  const body = (
    <>
      <InstanceIcon instance={instance} size={32} />
      <div className="min-w-0 flex-1">
        <div className="flex items-center gap-2">
          <span className="truncate text-[12.5px] font-semibold text-txt-primary">{instance.name}</span>
          <span className="shrink-0 rounded bg-[rgba(255,255,255,0.05)] px-1.5 py-px text-[10px] font-bold" style={{ color: loaderColor(instance.loader) }}>
            {instance.mc_version}
          </span>
        </div>
        <div className="mt-0.5 flex items-center gap-1.5">
          <span className={`h-1.5 w-1.5 shrink-0 rounded-full ${DOT[state]} ${state === 'syncing' ? 'animate-pulse' : ''}`} />
          <span
            className={`truncate text-[11px] ${warn ? 'text-[rgba(251,191,36,0.85)]' : 'text-txt-muted'}`}
            title={status?.issue?.message}
          >
            {label}
          </span>
          {(status?.missing ?? 0) > 0 && (
            <span className="shrink-0 text-[11px] text-[rgba(251,191,36,0.85)]">· {t('sync.rowManual', { count: status!.missing })}</span>
          )}
        </div>
      </div>
      {cloud && (
        <span className="shrink-0 text-right text-[11px] tabular-nums text-txt-muted">
          {formatBytes(cloud.total_bytes)}
          <span className="block text-[10px] opacity-70">{t('sync.fileCount', { count: cloud.file_count })}</span>
        </span>
      )}
      {syncId !== null && (
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2} strokeLinecap="round" className="h-3.5 w-3.5 shrink-0 text-txt-muted">
          <path d="M9 6l6 6-6 6" />
        </svg>
      )}
    </>
  )
  const base = 'flex w-full items-center gap-3 border-t border-line-soft px-4 py-2.5 text-left first:border-t-0'
  return syncId !== null ? (
    <button onClick={() => onOpen(syncId)} className={`${base} transition-colors duration-150 hover:bg-[rgba(255,255,255,0.03)] active:bg-[rgba(255,255,255,0.05)]`}>
      {body}
    </button>
  ) : (
    <div className={base}>{body}</div>
  )
}

// ── Page ──────────────────────────────────────────────────────────────────────

export default function Sync() {
  const t = useT()
  const navigate = useNavigate()
  const { yuyuSignedIn, isPremium } = useStorePick('yuyuSignedIn', 'isPremium', 'yuyuPlan', 'yuyuPlanExpiresAt')
  // Deux verrous : celui du code et celui du back-office, qui permet de
  // couper la sync à distance en cas d'incident.
  const allowedByFleet = useFleet((s) => s.isEnabled(SYNC_FLAG))
  const fleetMessage = useFleet((s) => s.flagMessage(SYNC_FLAG))

  if (!SYNC_ENABLED || !allowedByFleet) {
    return (
      <div className="flex h-full flex-col items-center justify-center gap-4 bg-[rgb(var(--bg-primary))]">
        <p className="text-[14px] font-bold text-txt-secondary">{t('sync.comingSoon')}</p>
        <p className="max-w-[280px] text-center text-[11px] text-txt-muted">
          {(!allowedByFleet && fleetMessage) || t('sync.comingSoonDesc')}
        </p>
        <button
          onClick={() => navigate('/home')}
          className="rounded-xl border border-[rgb(var(--accent)/0.35)] bg-[rgb(var(--accent)/0.18)] px-5 py-2 text-sm font-semibold text-[rgb(var(--accent-text)/0.9)] transition-colors duration-150 hover:bg-[rgb(var(--accent)/0.3)]"
        >
          {t('sync.back')}
        </button>
      </div>
    )
  }

  return (
    <div className="flex h-full flex-col bg-[rgb(var(--bg-primary))] text-white">
      <PageHeader px={5}>
        <h1 className="text-[16px] font-black tracking-[-0.01em] text-white">{t('sync.title')}</h1>
      </PageHeader>

      <div className="flex-1 overflow-y-auto p-5">
        {!yuyuSignedIn ? (
          <div className="flex flex-col items-center justify-center gap-3 py-10">
            <div className="text-[28px] opacity-20">🔒</div>
            <p className="text-center text-[13px] font-semibold text-txt-muted">
              {t('sync.loginToSyncLine1')}<br />{t('sync.loginToSyncLine2')}
            </p>
            <button
              onClick={() => navigate('/yuyu')}
              className="rounded-xl border border-[rgb(var(--accent)/0.35)] bg-[rgb(var(--accent)/0.18)] px-5 py-2 text-sm font-semibold text-[rgb(var(--accent-text)/0.9)] transition-colors duration-150 hover:bg-[rgb(var(--accent)/0.3)]"
            >
              {t('sync.loginCta')}
            </button>
          </div>
        ) : !isPremium() ? (
          <PremiumGate
            compact
            onUpgrade={() => navigate('/plans')}
            description={t('sync.gateDescription')}
            features={[t('sync.gateFeature1'), t('sync.gateFeature2'), t('sync.gateFeature3')]}
          />
        ) : (
          <SyncContent />
        )}
      </div>
    </div>
  )
}
