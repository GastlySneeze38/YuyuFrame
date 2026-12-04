import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { useNavigate, useSearchParams } from 'react-router-dom'
import { api } from '@/api/client'
import { useStore, useStorePick } from '@/stores/useStore'
import type { Instance, InstanceSyncStatus, ProfileView, ReferencedMod, SyncDevice, SyncInstance, SyncManifest, SyncOverview, SyncUsage } from '@/types'
import { SHARED_SETTINGS } from '@/lib/launcherSettingsShare'
import { PROFILE_SYNCED_EVENT } from '@/lib/profileSync'
import { SkinFace } from '@/components/ui/SkinFace'
import { formatBytes } from '@/lib/format'
import { loaderColor } from '@/lib/loader'
import { openExternal } from '@/lib/openExternal'
import { elsewhereEntries, entryForLocal, installCloudInstance, installableOnPc, isPhoneOnly, localForEntry, platformLabel, rowState, WARN, type RowState } from '@/lib/syncShared'
import { RemoteSettingsModal } from '@/components/sync/RemoteSettingsModal'
import { PremiumGate } from '@/components/ui/PremiumGate'
import { InstanceIcon } from '@/components/instances/InstanceIcon'
import { PageHeader } from '@/components/ui/PageHeader'
import { Skeleton } from '@/components/ui/Skeleton'
import { ButtonSpinner } from '@/components/ui/ButtonSpinner'
import { FileTree } from '@/components/sync/FileTree'
import { PaidScreen, PaidSidebar, PaidSwitch } from '@/components/paid/PaidScreen'
import { showError, showApiError, showNotice } from '@/stores/useErrorToast'
import { isNetworkError } from '@/lib/apiError'
import { useTauriEvent } from '@/hooks/useTauriEvent'
import { SYNC_ENABLED, SYNC_FLAG } from '@/config/features'
import { useFleet } from '@/stores/useFleet'
import { useT } from '@/i18n'

/**
 * L'écran de la synchronisation (refonte du 2026-11-29).
 *
 * La sync est automatique et en continu : l'écran ne propose plus d'envoyer
 * ni de récupérer, et ne parle jamais de moments (« il y a… », « au prochain
 * lancement »). Il dit où en est chaque instance, ce qui est suivi, et ce qui
 * reste à remettre à la main.
 *
 * Un seul écran, sans cartes, avec une barre latérale repliable
 * (`PaidSidebar`) et trois vues : Vue d'ensemble (les chiffres, et seulement
 * ce qui demande un regard), Instances (liste à gauche, détail à droite :
 * l'ancienne page `/sync/:id` y a été fondue et redirige ici) et Réglages
 * (l'interrupteur, ce qui est synchronisé). Vue et sélection vivent dans
 * l'adresse (`?v=`, `?i=`, `?cloud=`).
 */

/// Au-delà, une recherche apparaît en tête de liste.
const SEARCH_ABOVE = 8


/// Couleur de la pastille : or = suivie, rouge redstone = à regarder.
export const DOT: Record<RowState, string> = {
  syncing: 'bg-[rgb(var(--paid))] paid-live',
  ok: 'bg-[rgb(var(--paid))]',
  pending: 'bg-white/25',
  off: 'bg-white/15',
  quota: 'bg-[rgb(var(--paid-hot))]',
  too_big: 'bg-[rgb(var(--paid-hot))]',
  offline: 'bg-white/35',
  other: 'bg-[rgb(var(--paid-hot))]',
}

/// Ce que la liste désigne : une instance de ce PC, ou une entrée du cloud
/// qui n'existe que sur un autre appareil.
type Pick = { kind: 'local'; id: string } | { kind: 'cloud'; id: number }

/// Les trois vues de la barre latérale.
const VIEWS = ['overview', 'instances', 'profile', 'settings'] as const
type View = (typeof VIEWS)[number]

// ── Contenu ───────────────────────────────────────────────────────────────────

function SyncContent() {
  const t = useT()
  const [params, setParams] = useSearchParams()
  const { instances, addInstance } = useStorePick('instances', 'addInstance')

  const [overview, setOverview] = useState<SyncOverview | null>(null)
  const [cloud, setCloud] = useState<SyncInstance[] | null>(null)
  const [usage, setUsage] = useState<SyncUsage | null>(null)
  const [devices, setDevices] = useState<SyncDevice[] | null>(null)
  // Le profil du compte (réglages, comptes hors ligne, skins) : lu sur cet
  // appareil, relu après chaque sync du profil.
  const [profile, setProfile] = useState<ProfileView | null>(null)
  useEffect(() => {
    const load = () => { api.sync.profileView().then(setProfile).catch(() => {}) }
    load()
    window.addEventListener(PROFILE_SYNCED_EVENT, load)
    return () => window.removeEventListener(PROFILE_SYNCED_EVENT, load)
  }, [])
  const [query, setQuery] = useState('')

  const loadOverview = useCallback(() => {
    api.sync.overview().then(setOverview).catch(() => {})
  }, [])
  const loadCloud = useCallback(() => {
    api.sync.list()
      .then(setCloud)
      // Hors ligne, le badge de la barre de titre le dit déjà.
      .catch((e) => { if (!isNetworkError(e)) showError(e) })
    api.sync.usage().then(setUsage).catch(() => {})
    api.sync.devices().then(setDevices).catch(() => {})
  }, [])
  useEffect(() => { loadOverview(); loadCloud() }, [loadOverview, loadCloud])

  // Chaque instance qui commence ou finit prévient : l'état local se relit
  // aussitôt, le serveur une fois la rafale passée.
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
  // L'entrée du cloud d'une instance d'ici, par le lien de la synchro (et
  // non par le nom : une instance renommée reste la même).
  const cloudOf = useCallback((i: Instance) => entryForLocal(i, cloud, overview?.instances), [cloud, overview])
  const orphans = useMemo(() => elsewhereEntries(cloud, instances, overview?.instances), [cloud, instances, overview])
  const stateOf = useCallback((i: Instance) => rowState(byId.get(i.id), auto), [byId, auto])

  // Ce qu'il faudra remettre à la main dans une instance : les éléments que
  // personne ne sait retélécharger, comptés par le serveur à chaque envoi
  // (`missing_count`) — les mêmes que le détail affiche en rouge. Le
  // `missing` local, lui, ne compte que ce qui manque sur CET appareil, et
  // valait donc 0 sur celui d'où les fichiers étaient partis.
  const manualOf = useCallback((i: Instance) => cloudOf(i)?.missing_count ?? 0, [cloudOf])

  const stats = useMemo(() => {
    const rows = instances.map(stateOf)
    const mine = instances.map((i) => cloudOf(i)).filter((c): c is SyncInstance => !!c)
    return {
      synced: rows.filter((r) => r === 'ok').length,
      busy: rows.some((r) => r === 'syncing') || !!overview?.sweeping,
      issues: rows.filter((r) => WARN.has(r)).length,
      full: rows.filter((r) => r === 'quota').length,
      manual: instances.reduce((n, i) => n + manualOf(i), 0),
      items: mine.reduce((n, c) => n + c.file_count, 0),
    }
  }, [instances, stateOf, overview, cloudOf, manualOf])

  // La vue d'ensemble ne liste que ce qui demande un regard : une instance
  // en erreur, ou qui a des mods à remettre à la main.
  const attention = useMemo(
    () => instances
      .filter((i) => WARN.has(stateOf(i)) || manualOf(i) > 0)
      .sort((a, b) => Number(WARN.has(stateOf(b))) - Number(WARN.has(stateOf(a))) || a.name.localeCompare(b.name)),
    [instances, stateOf, manualOf],
  )

  // Mods, packs et shaders de toutes les instances du cloud, pour la
  // répartition par source et ce qui n'est jamais envoyé.
  const refs = useAllRefs(cloud)

  // ── Liste ──
  const shown = useMemo(() => {
    const needle = query.trim().toLowerCase()
    const matching = needle ? instances.filter((i) => i.name.toLowerCase().includes(needle) || i.mc_version.includes(needle)) : instances
    // Ce qui demande un regard d'abord, puis le reste par nom.
    const weight = (i: Instance) => (WARN.has(stateOf(i)) ? 0 : 1)
    return [...matching].sort((a, b) => weight(a) - weight(b) || Number(b.favorite) - Number(a.favorite) || a.name.localeCompare(b.name))
  }, [instances, query, stateOf])

  // ── Sélection ── gardée dans l'adresse (`?i=` ou `?cloud=`), pour que la
  // redirection de l'ancienne page `/sync/:id` tombe sur la bonne instance.
  const pick: Pick | null = useMemo(() => {
    const i = params.get('i')
    if (i && instances.some((x) => x.id === i)) return { kind: 'local', id: i }
    const c = Number(params.get('cloud'))
    if (c) {
      const entry = cloud?.find((x) => x.id === c)
      const local = entry && localForEntry(entry, instances, overview?.instances)
      if (local) return { kind: 'local', id: local.id }
      if (entry) return { kind: 'cloud', id: c }
    }
    return shown[0] ? { kind: 'local', id: shown[0].id } : orphans[0] ? { kind: 'cloud', id: orphans[0].id } : null
  }, [params, instances, cloud, shown, orphans])
  const select = (p: Pick) => setParams(p.kind === 'local' ? { v: 'instances', i: p.id } : { v: 'instances', cloud: String(p.id) }, { replace: true })

  // ── Vue ── gardée dans l'adresse ; une instance désignée (`?i=`,
  // `?cloud=`, ancienne page `/sync/:id`) ouvre la vue Instances.
  const view: View = VIEWS.includes(params.get('v') as View)
    ? (params.get('v') as View)
    : params.get('i') || params.get('cloud') ? 'instances' : 'overview'
  const goView = (v: View) => setParams(v === 'instances' && pick ? (pick.kind === 'local' ? { v, i: pick.id } : { v, cloud: String(pick.id) }) : { v }, { replace: true })

  const handleRestore = async (ci: SyncInstance) => {
    try {
      const { instance: created, outcome } = await installCloudInstance(ci, addInstance)
      showNotice(outcome.missing.length > 0 ? t('sync.missingAfter', { count: outcome.missing.length }) : t('sync.dataRestored'))
      select({ kind: 'local', id: created.id })
      loadOverview()
      loadCloud()
    } catch (e) { showApiError(e, t('common.serverUnreachable')) }
  }
  const handleForget = async (id: number) => {
    try {
      await api.sync.delete(id)
      setCloud((prev) => prev?.filter((c) => c.id !== id) ?? prev)
      api.sync.usage().then(setUsage).catch(() => {})
      setParams({ v: 'instances' }, { replace: true })
    } catch (e) { showApiError(e, t('common.serverUnreachable')) }
  }

  const headline = !auto
    ? { text: t('sync.stateOff'), dot: DOT.off }
    : stats.busy
      ? { text: t('sync.stateSyncing'), dot: DOT.syncing }
      : stats.issues > 0
        ? { text: t('sync.stateIssues', { count: stats.issues }), dot: DOT.other }
        : { text: t('sync.live'), dot: `${DOT.ok} paid-live` }

  const selectedLocal = pick?.kind === 'local' ? instances.find((i) => i.id === pick.id) ?? null : null
  const selectedCloud = pick?.kind === 'cloud' ? orphans.find((c) => c.id === pick.id) ?? null : null

  return (
    <PaidScreen
      title={t('sync.title')}
      subtitle={t('sync.tagline')}
      right={
        <span className="flex items-center gap-2 text-[12px] font-semibold text-txt-primary">
          <span className={`h-2 w-2 rounded-full ${headline.dot}`} />
          {headline.text}
        </span>
      }
      sidebar={
        <PaidSidebar<View>
          storageKey="yf-sync-sidebar"
          active={view}
          onSelect={goView}
          collapseLabel={t('sync.nav.collapse')}
          expandLabel={t('sync.nav.expand')}
          items={[
            { key: 'overview', label: t('sync.nav.overview'), icon: <IconStats /> },
            { key: 'instances', label: t('sync.nav.instances'), icon: <IconList />, badge: stats.issues || instances.length, hot: stats.issues > 0 },
            { key: 'profile', label: t('sync.nav.profile'), icon: <IconUser /> },
            { key: 'settings', label: t('sync.nav.settings'), icon: <IconGear /> },
          ]}
          footer={
            usage && (
              <div className="flex flex-col gap-1.5">
                <span className="text-[11px] font-semibold tabular-nums text-white/85">
                  {formatBytes(usage.used_bytes)} <span className="text-white/50">/ {formatBytes(usage.max_bytes)}</span>
                </span>
                <Meter ratio={usage.used_bytes / usage.max_bytes} width="w-full" />
              </div>
            )
          }
        />
      }
    >
      {view === 'overview' && (
        <div key="overview" className="paid-swap h-full overflow-y-auto px-10 py-8">
          {/* ── Chiffres ── posés sur le fond, séparés par l'espace seul. */}
          <section className="flex flex-wrap items-end gap-x-14 gap-y-6">
            <Figure
              value={overview ? String(stats.synced) : '—'}
              suffix={overview ? `/ ${instances.length}` : undefined}
              label={t('sync.statInstances')}
              note={t('sync.statInstancesSub')}
            />
            <Figure
              value={usage ? formatBytes(usage.used_bytes) : '—'}
              label={t('sync.statSpace')}
              note={usage ? t('sync.statSpaceSub', { max: formatBytes(usage.max_bytes), count: usage.instances }) : undefined}
            >
              <Meter ratio={usage ? usage.used_bytes / usage.max_bytes : 0} />
            </Figure>
            <Figure
              value={cloud ? String(stats.items) : '—'}
              label={t('sync.statItems')}
              note={t('sync.statItemsSub')}
            />
            <Figure
              value={cloud ? String(stats.manual) : '—'}
              label={t('sync.statManual')}
              note={t('sync.statManualSub')}
              hot={stats.manual > 0}
            />
          </section>

          {stats.full > 0 && (
            <p className="mt-6 flex items-center gap-2 text-[12px] font-medium text-[rgb(var(--paid-hot))]">
              <span className="h-1.5 w-1.5 shrink-0 rounded-full bg-[rgb(var(--paid-hot))]" />
              {t('sync.issueQuota', { count: stats.full })}
            </p>
          )}

          <div className="paid-rule my-8" />

          <div className="grid grid-cols-1 gap-x-14 gap-y-10 xl:grid-cols-2">
            {/* ── Appareils ── */}
            <section className="flex min-w-0 flex-col">
              <SectionLabel>{t('sync.devicesTitle')}</SectionLabel>
              {devices === null ? (
                <SkeletonLines />
              ) : devices.length === 0 ? (
                <p className="text-[12.5px] text-txt-secondary">{t('sync.devicesNone')}</p>
              ) : (
                devices.map((d, i) => (
                  <div key={i} className="flex items-center gap-3 border-b border-white/[0.07] py-2.5">
                    <span className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-white/[0.06] text-white/85">
                      <DeviceIcon os={d.os} />
                    </span>
                    <span className="min-w-0 flex-1">
                      <span className="flex items-center gap-2">
                        <span className="truncate text-[13px] font-semibold text-txt-primary">{d.device_name || t('sync.deviceUnnamed')}</span>
                        {d.current && (
                          <span className="shrink-0 rounded px-1.5 py-px text-[10px] font-bold text-[rgb(var(--paid))] ring-1 ring-[rgb(var(--paid)/0.45)]">
                            {t('sync.deviceCurrent')}
                          </span>
                        )}
                      </span>
                      {d.os && <span className="block truncate text-[11.5px] text-txt-secondary">{platformLabel(d.os)}</span>}
                    </span>
                    <span className="shrink-0 text-[12px] font-semibold tabular-nums text-txt-primary">{t('sync.deviceInstances', { count: d.instances })}</span>
                  </div>
                ))
              )}
            </section>

            {/* ── Mods, packs et shaders ── */}
            <section className="flex min-w-0 flex-col">
              <SectionLabel>{t('sync.refsTitle')}</SectionLabel>
              {refs.loading ? (
                <SkeletonLines />
              ) : (
                <SourceBreakdown mods={refs.mods} />
              )}
            </section>

            {/* ── Place par instance ── */}
            <section className="flex min-w-0 flex-col">
              <SectionLabel>{t('sync.spaceTitle')}</SectionLabel>
              {cloud === null ? <SkeletonLines /> : <SpaceBars entries={cloud} />}
            </section>

            {/* ── Ce qui demande un regard ── le reste n'a pas besoin d'être montré. */}
            <section className="flex min-w-0 flex-col">
              <SectionLabel>{t('sync.attention')}</SectionLabel>
          {overview && cloud && (attention.length === 0 ? (
            <p className="flex items-center gap-2.5 py-2 text-[13px] font-semibold text-txt-primary">
              <span className={`h-2 w-2 rounded-full ${auto ? `${DOT.ok} paid-live` : DOT.off}`} />
              {auto ? t('sync.allGood') : t('sync.autoOffText')}
            </p>
          ) : (
            <div className="flex flex-col">
              {attention.map((inst) => (
                <button
                  key={inst.id}
                  onClick={() => select({ kind: 'local', id: inst.id })}
                  className="flex items-center gap-3 border-b border-white/[0.07] py-3 text-left transition-colors duration-150 hover:bg-white/[0.03]"
                >
                  <InstanceIcon instance={inst} size={28} />
                  <span className="min-w-0 flex-1 truncate text-[13px] font-semibold text-txt-primary">{inst.name}</span>
                  <span className="flex shrink-0 items-center gap-1.5 text-[12px] text-[rgb(var(--paid-hot))]">
                    <span className={`h-1.5 w-1.5 rounded-full ${DOT[stateOf(inst)]}`} />
                    {WARN.has(stateOf(inst))
                      ? t(`sync.row.${stateOf(inst)}`)
                      : t('sync.manualTitle', { count: manualOf(inst) })}
                  </span>
                  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2} strokeLinecap="round" className="h-3.5 w-3.5 shrink-0 text-white/40">
                    <path d="M9 6l6 6-6 6" />
                  </svg>
                </button>
              ))}
            </div>
          ))}
            </section>

            {/* ── Profil du compte ── réglages, comptes hors ligne, skins. */}
            <section className="flex min-w-0 flex-col xl:col-span-2">
              <SectionLabel>{t('sync.profile.title')}</SectionLabel>
              {profile === null ? (
                <SkeletonLines />
              ) : !profile.synced ? (
                <p className="py-2 text-[12.5px] text-txt-secondary">{t('sync.profile.notYet')}</p>
              ) : (
                <button
                  onClick={() => goView('profile')}
                  className="group flex flex-wrap items-end gap-x-12 gap-y-4 border-b border-white/[0.07] py-3 text-left transition-colors duration-150 hover:bg-white/[0.03]"
                >
                  <MiniFigure value={String(profile.settings.length)} label={t('sync.profile.statSettings')} />
                  <MiniFigure value={String(profile.offline.length)} label={t('sync.profile.statAccounts')} />
                  <MiniFigure value={String(profile.offline.filter((a) => a.skin_url).length)} label={t('sync.profile.statPublished')} />
                  <MiniFigure value={String(profile.skins.length)} label={t('sync.profile.statSkins')} />
                  <MiniFigure value={formatBytes(profile.bytes)} label={t('sync.profile.statWeight')} />
                  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2} strokeLinecap="round" className="mb-1 ml-auto h-4 w-4 shrink-0 text-white/40 transition-transform duration-150 group-hover:translate-x-0.5">
                    <path d="M9 6l6 6-6 6" />
                  </svg>
                </button>
              )}
            </section>
          </div>
        </div>
      )}

      {view === 'profile' && (
        <div key="profile" className="paid-swap h-full overflow-y-auto px-10 py-8">
          <ProfileTab profile={profile} />
        </div>
      )}

      {view === 'settings' && (
        <div key="settings" className="paid-swap h-full overflow-y-auto px-10 py-8">
          <div className="flex max-w-2xl flex-col">
            <div className="flex items-center gap-6 py-2">
              <div className="min-w-0 flex-1">
                <p className="text-[15px] font-bold text-txt-primary">{t('sync.autoTitle')}</p>
                <p className="mt-1 text-[12.5px] leading-relaxed text-txt-secondary">{auto ? t('sync.autoText') : t('sync.autoOffText')}</p>
              </div>
              {overview ? <PaidSwitch checked={auto} onChange={toggleAuto} label={t('sync.autoTitle')} /> : <Skeleton className="h-[22px] w-10 rounded-full" />}
            </div>
            <div className="paid-rule my-6" />
            <p className="text-[11px] font-bold uppercase tracking-[0.14em] text-[rgb(var(--paid))]">{t('sync.whatSyncs')}</p>
            <p className="mt-2 text-[12.5px] leading-relaxed text-txt-secondary">{t('sync.worldsGoToBackup')}</p>
            <p className="mt-6 text-[11.5px] text-txt-secondary/80">{t('sync.quotaFooterShort')}</p>
          </div>
        </div>
      )}

      {view === 'instances' && (
        // Une seule barre de défilement : c'est la vue entière qui défile, la
        // liste reste collée en haut (`sticky`) et le détail s'allonge.
        <div key="instances" className="paid-swap h-full overflow-y-auto">
        <div className="grid min-h-full grid-cols-[minmax(240px,300px)_1fr]">
          {/* ── Liste ── */}
          <aside className="sticky top-0 self-start py-3">
            {instances.length > SEARCH_ABOVE && (
              <input
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder={t('sync.searchPlaceholder')}
                className="mx-6 mb-2 h-8 w-[calc(100%-3rem)] border-b border-white/15 bg-transparent text-[12px] text-txt-primary outline-none transition-colors duration-150 placeholder:text-txt-secondary/70 focus:border-[rgb(var(--paid)/0.7)]"
              />
            )}
            <ListLabel>{t('sync.listTitle')}</ListLabel>
            {!overview
              ? Array.from({ length: 4 }, (_, i) => (
                  <div key={i} className="flex items-center gap-3 px-6 py-2.5">
                    <Skeleton className="h-7 w-7 rounded-lg" />
                    <Skeleton className="h-3 w-32 rounded" />
                  </div>
                ))
              : shown.map((inst) => (
                  <Row
                    key={inst.id}
                    active={pick?.kind === 'local' && pick.id === inst.id}
                    onClick={() => select({ kind: 'local', id: inst.id })}
                    icon={<InstanceIcon instance={inst} size={28} />}
                    name={inst.name}
                    state={stateOf(inst)}
                    label={t(`sync.row.${stateOf(inst)}`)}
                  />
                ))}

            {orphans.length > 0 && (
              <>
                <ListLabel className="mt-4">{t('sync.cloudNoLocalInstance')}</ListLabel>
                {orphans.map((c) => (
                  <Row
                    key={c.id}
                    active={pick?.kind === 'cloud' && pick.id === c.id}
                    onClick={() => select({ kind: 'cloud', id: c.id })}
                    icon={<CloudIcon />}
                    name={c.instance_name}
                    state="pending"
                    label={c.mc_version}
                  />
                ))}
              </>
            )}
          </aside>

          {/* ── Détail ── */}
          <main className="min-w-0 border-l border-white/[0.07] px-10 py-7">
            {selectedLocal ? (
              <LocalDetail
                key={selectedLocal.id}
                instance={selectedLocal}
                status={byId.get(selectedLocal.id)}
                state={stateOf(selectedLocal)}
                cloud={cloudOf(selectedLocal)}
              />
            ) : selectedCloud ? (
              <CloudDetail key={selectedCloud.id} entry={selectedCloud} onRestore={handleRestore} onForget={handleForget} />
            ) : overview && instances.length === 0 && orphans.length === 0 ? (
              <p className="pt-16 text-center text-[12px] text-txt-muted">
                {t('sync.createInstanceLine1')}<br />{t('sync.createInstanceLine2')}
              </p>
            ) : null}
          </main>
        </div>
        </div>
      )}
    </PaidScreen>
  )
}

// ── Pièces ────────────────────────────────────────────────────────────────────

const ICON = 'h-[18px] w-[18px]'
const IconStats = () => (
  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2} strokeLinecap="round" className={ICON}>
    <path d="M4 20V10M10 20V4M16 20v-7M22 20H2" />
  </svg>
)
const IconList = () => (
  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2} strokeLinecap="round" className={ICON}>
    <rect x="3" y="4" width="7" height="7" rx="1.5" />
    <rect x="3" y="13" width="7" height="7" rx="1.5" />
    <path d="M14 6h7M14 9.5h5M14 15h7M14 18.5h5" />
  </svg>
)
const IconUser = () => (
  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2} strokeLinecap="round" className={ICON}>
    <circle cx="12" cy="8" r="4" />
    <path d="M4 21c0-4 3.6-7 8-7s8 3 8 7" />
  </svg>
)
const IconGear = () => (
  <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2} strokeLinecap="round" strokeLinejoin="round" className={ICON}>
    <circle cx="12" cy="12" r="3" />
    <path d="M19.4 15a1.65 1.65 0 00.33 1.82l.06.06a2 2 0 11-2.83 2.83l-.06-.06a1.65 1.65 0 00-1.82-.33 1.65 1.65 0 00-1 1.51V21a2 2 0 11-4 0v-.09A1.65 1.65 0 009 19.4a1.65 1.65 0 00-1.82.33l-.06.06a2 2 0 11-2.83-2.83l.06-.06A1.65 1.65 0 004.68 15a1.65 1.65 0 00-1.51-1H3a2 2 0 110-4h.09A1.65 1.65 0 004.6 9a1.65 1.65 0 00-.33-1.82l-.06-.06a2 2 0 112.83-2.83l.06.06A1.65 1.65 0 009 4.68a1.65 1.65 0 001-1.51V3a2 2 0 114 0v.09a1.65 1.65 0 001 1.51 1.65 1.65 0 001.82-.33l.06-.06a2 2 0 112.83 2.83l-.06.06A1.65 1.65 0 0019.4 9a1.65 1.65 0 001.51 1H21a2 2 0 110 4h-.09a1.65 1.65 0 00-1.51 1z" />
  </svg>
)

function Figure({ value, suffix, label, note, hot, children }: {
  value: string
  suffix?: string
  label: string
  note?: string
  hot?: boolean
  children?: React.ReactNode
}) {
  return (
    <div className="flex min-w-0 flex-col gap-1.5">
      <span className="text-[10.5px] font-bold uppercase tracking-[0.14em] text-[rgb(var(--paid))]">{label}</span>
      <span className={`flex items-baseline gap-1.5 text-[38px] font-black leading-none tracking-[-0.03em] tabular-nums ${hot ? 'text-[rgb(var(--paid-hot))]' : 'text-txt-primary'}`}>
        {value}
        {suffix && <span className="text-[18px] font-bold tracking-normal text-txt-secondary">{suffix}</span>}
      </span>
      {children}
      {note && <span className="truncate text-[11.5px] text-txt-secondary">{note}</span>}
    </div>
  )
}

/// Barre de place : `scaleX` plutôt qu'une largeur, la transition reste sur
/// le compositeur.
export function Meter({ ratio, width = 'w-[180px]' }: { ratio: number; width?: string }) {
  const clamped = Math.max(0, Math.min(1, ratio))
  return (
    <div className={`mt-1 h-[3px] ${width} overflow-hidden rounded-full bg-white/[0.12]`}>
      <div
        className={`h-full w-full origin-left rounded-full transition-transform duration-500 ease-[cubic-bezier(0.23,1,0.32,1)] ${clamped > 0.9 ? 'bg-[rgb(var(--paid-hot))]' : 'bg-[rgb(var(--paid))]'}`}
        style={{ transform: `scaleX(${clamped})` }}
      />
    </div>
  )
}

/// Un chiffre plus petit que ceux d'en tête, pour les stats du profil.
export function MiniFigure({ value, label }: { value: string; label: string }) {
  return (
    <span className="flex flex-col gap-1">
      <span className="text-[22px] font-black leading-none tracking-[-0.02em] tabular-nums text-txt-primary">{value}</span>
      <span className="text-[11.5px] text-txt-secondary">{label}</span>
    </span>
  )
}

// ── Onglet Profil ─────────────────────────────────────────────────────────────

/**
 * Ce que la sync du compte fait voyager, tel que cet appareil l'a synchronisé
 * en dernier : les réglages du launcher (avec leur libellé et leur valeur
 * lisible, ceux de la page Paramètres), les comptes hors ligne et leur skin
 * publié, et les skins portés qui ont une adresse.
 */
export function ProfileTab({ profile }: { profile: ProfileView | null }) {
  const t = useT()
  const accounts = useStore((s) => s.accounts)
  if (profile === null) return <SkeletonLines />

  const nameOf = (uuid: string) =>
    profile.offline.find((a) => a.uuid === uuid)?.name ?? accounts.find((a) => a.uuid === uuid)?.username ?? uuid.slice(0, 8)

  // Chaque réglage avec le libellé et le format de la page Paramètres ; un
  // réglage inconnu de cette version reste affiché tel quel.
  const settings = profile.settings.map(([key, raw]) => {
    const s = SHARED_SETTINGS.find((x) => x.key === key)
    const value = s?.parse(raw)
    return {
      key,
      label: s ? t(s.label) : key,
      shown: s && value !== undefined ? s.format(value, t) : raw,
    }
  })

  return (
    <div className="flex flex-col gap-8">
      {/* Deux par rangée sur téléphone (`MobileSync` reprend cet onglet), en ligne sur PC. */}
      <section className="grid grid-cols-2 gap-x-6 gap-y-6 md:flex md:flex-wrap md:items-end md:gap-x-14">
        <Figure value={String(profile.settings.length)} label={t('sync.profile.statSettings')} />
        <Figure value={String(profile.offline.length)} label={t('sync.profile.statAccounts')} />
        <Figure value={String(profile.skins.length)} label={t('sync.profile.statSkins')} />
        <Figure value={formatBytes(profile.bytes)} label={t('sync.profile.statWeight')} note={t('sync.profile.weightNote')} />
      </section>
      <p className="-mt-3 max-w-2xl text-[12px] leading-relaxed text-txt-secondary">{t('sync.profile.intro')}</p>

      {!profile.synced ? (
        <p className="text-[12.5px] text-txt-secondary">{t('sync.profile.notYet')}</p>
      ) : (
        <div className="grid grid-cols-1 gap-x-14 gap-y-10 xl:grid-cols-2">
          {/* ── Réglages ── */}
          <section className="flex min-w-0 flex-col">
            <SectionLabel>{t('sync.profile.settingsTitle')}</SectionLabel>
            {settings.map((s) => (
              <div key={s.key} className="flex items-baseline gap-4 border-b border-white/[0.06] py-2">
                <span className="min-w-0 flex-1 truncate text-[12.5px] text-txt-secondary">{s.label}</span>
                <span className="shrink-0 text-[12.5px] font-semibold text-txt-primary">{s.shown}</span>
              </div>
            ))}
          </section>

          <div className="flex min-w-0 flex-col gap-10">
            {/* ── Comptes hors ligne ── */}
            <section className="flex min-w-0 flex-col">
              <SectionLabel>{t('sync.profile.accountsTitle')}</SectionLabel>
              {profile.offline.length === 0 ? (
                <p className="py-2 text-[12.5px] text-txt-secondary">{t('sync.profile.noAccounts')}</p>
              ) : (
                profile.offline.map((a) => (
                  <div key={a.uuid} className="flex items-center gap-3 border-b border-white/[0.06] py-2.5">
                    {a.skin_url ? (
                      <SkinFace dataUri={a.skin_url} size={32} className="shrink-0 rounded" />
                    ) : (
                      <span className="h-8 w-8 shrink-0 rounded bg-white/[0.06]" />
                    )}
                    <span className="min-w-0 flex-1 truncate text-[13px] font-semibold text-txt-primary">{a.name}</span>
                    <span className={`shrink-0 text-[11.5px] ${a.skin_url ? 'text-[rgb(var(--paid))]' : 'text-txt-secondary'}`}>
                      {a.skin_url ? t('sync.profile.skinPublished') : t('sync.profile.skinLocal')}
                    </span>
                  </div>
                ))
              )}
            </section>

            {/* ── Skins portés ── seulement ceux qui ont une adresse. */}
            <section className="flex min-w-0 flex-col">
              <SectionLabel>{t('sync.profile.skinsTitle')}</SectionLabel>
              {profile.skins.length === 0 ? (
                <p className="py-2 text-[12.5px] text-txt-secondary">{t('sync.profile.noSkins')}</p>
              ) : (
                <div className="flex flex-wrap gap-2.5 py-1">
                  {profile.skins.map((s) => (
                    <span key={`${s.uuid}:${s.variant}:${s.url}`} title={`${nameOf(s.uuid)} · ${s.variant}`} className="rounded-lg bg-white/[0.05] p-1.5">
                      <SkinFace dataUri={s.url} size={44} className="rounded" />
                    </span>
                  ))}
                </div>
              )}
              <p className="pt-2 text-[11.5px] text-txt-secondary">{t('sync.profile.skinsNote')}</p>
            </section>
          </div>
        </div>
      )}
    </div>
  )
}

export function SectionLabel({ children }: { children: React.ReactNode }) {
  return <span className="pb-2 text-[11px] font-bold uppercase tracking-[0.14em] text-[rgb(var(--paid))]">{children}</span>
}

export function SkeletonLines() {
  return (
    <div className="flex flex-col gap-3 py-2">
      <Skeleton className="h-3 w-56 rounded" />
      <Skeleton className="h-3 w-72 rounded" />
      <Skeleton className="h-3 w-44 rounded" />
    </div>
  )
}

/// L'icône d'un appareil, d'après le système qu'il annonce.
export function DeviceIcon({ os }: { os: string | null }) {
  const name = (os ?? '').toLowerCase()
  const phone = name.includes('android') || name.includes('ios') || name.includes('iphone')
  return phone ? (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.8} strokeLinecap="round" className="h-4 w-4">
      <rect x="6.5" y="2.5" width="11" height="19" rx="2.5" />
      <path d="M11 18.5h2" />
    </svg>
  ) : (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.8} strokeLinecap="round" className="h-4 w-4">
      <rect x="2.5" y="4" width="19" height="12.5" rx="2" />
      <path d="M8 20h8M12 16.5V20" />
    </svg>
  )
}

/// Couleurs des sources : celles de leurs marques, l'or pour Horizon, le rouge
/// redstone pour ce que personne ne connaît.
const SOURCES: { key: ReferencedMod['source']; label: string; color: string }[] = [
  { key: 'modrinth', label: 'Modrinth', color: 'rgb(27 217 106)' },
  { key: 'curseforge', label: 'CurseForge', color: 'rgb(241 100 54)' },
  { key: 'horizon', label: 'Horizon', color: 'rgb(var(--paid))' },
  { key: 'unknown', label: '', color: 'rgb(var(--paid-hot))' },
]

/// Les mods, packs et shaders de toutes les instances, par source : une barre
/// découpée et sa légende, et ce qui n'a jamais eu à partir.
export function SourceBreakdown({ mods }: { mods: ReferencedMod[] }) {
  const t = useT()
  const total = mods.length
  const saved = mods.filter((m) => m.automatic).reduce((n, m) => n + m.size, 0)
  const counts = SOURCES.map((s) => ({ ...s, count: mods.filter((m) => m.source === s.key).length })).filter((s) => s.count > 0)

  if (total === 0) return <p className="py-2 text-[12.5px] text-txt-secondary">{t('sync.refsNone')}</p>
  return (
    <div className="flex flex-col gap-3 py-1">
      <div className="flex items-baseline gap-3">
        <span className="text-[28px] font-black leading-none tracking-[-0.02em] tabular-nums text-txt-primary">{total}</span>
        <span className="text-[12px] text-txt-secondary">{t('sync.refsSaved', { size: formatBytes(saved) })}</span>
      </div>
      <div className="flex h-2 w-full overflow-hidden rounded-full bg-white/[0.08]">
        {counts.map((s) => (
          <span key={s.key} style={{ width: `${(s.count / total) * 100}%`, background: s.color }} className="h-full first:rounded-l-full last:rounded-r-full" />
        ))}
      </div>
      <div className="flex flex-wrap gap-x-5 gap-y-1.5">
        {counts.map((s) => (
          <span key={s.key} className="flex items-center gap-1.5 text-[12px] text-txt-secondary">
            <span className="h-2 w-2 rounded-full" style={{ background: s.color }} />
            {s.label || t('sync.unknownSource')}
            <span className="font-semibold tabular-nums text-txt-primary">{s.count}</span>
          </span>
        ))}
      </div>
    </div>
  )
}

/// La place que prend chaque instance du cloud, de la plus lourde à la plus
/// légère, rapportée à la plus lourde.
export function SpaceBars({ entries }: { entries: SyncInstance[] }) {
  const t = useT()
  const sorted = [...entries].sort((a, b) => b.total_bytes - a.total_bytes)
  const max = Math.max(1, ...sorted.map((e) => e.total_bytes))
  if (sorted.length === 0) return <p className="py-2 text-[12.5px] text-txt-secondary">{t('sync.detailNotSynced')}</p>
  return (
    <div className="flex flex-col gap-2.5 py-1">
      {sorted.map((e) => (
        <div key={e.id} className="grid grid-cols-[minmax(0,140px)_1fr_64px] items-center gap-3">
          <span className="truncate text-[12.5px] font-medium text-txt-primary">{e.instance_name}</span>
          <span className="h-1.5 overflow-hidden rounded-full bg-white/[0.08]">
            <span
              className="block h-full w-full origin-left rounded-full bg-[rgb(var(--paid))] transition-transform duration-500 ease-[cubic-bezier(0.23,1,0.32,1)]"
              style={{ transform: `scaleX(${e.total_bytes / max})` }}
            />
          </span>
          <span className="text-right text-[11.5px] tabular-nums text-txt-secondary">{formatBytes(e.total_bytes)}</span>
        </div>
      ))}
    </div>
  )
}

/// Les références de toutes les entrées du cloud, gardées pour la session par
/// révision (même principe que `useCloudContent`), quatre à la fois.
const refsCache = new Map<string, ReferencedMod[]>()

export function useAllRefs(entries: SyncInstance[] | null) {
  const [mods, setMods] = useState<ReferencedMod[] | null>(null)
  const key = entries?.map((e) => `${e.id}:${e.revision}`).join(',') ?? null
  useEffect(() => {
    if (!entries || key === null) return
    let alive = true
    ;(async () => {
      const out: ReferencedMod[] = []
      for (let i = 0; i < entries.length; i += 4) {
        const batch = await Promise.all(
          entries.slice(i, i + 4).map(async (e) => {
            const k = `${e.id}:${e.revision}`
            const hit = refsCache.get(k)
            if (hit) return hit
            const got = await api.sync.referencedMods(e.id).catch(() => [] as ReferencedMod[])
            refsCache.set(k, got)
            return got
          }),
        )
        batch.forEach((b) => out.push(...b))
      }
      if (alive) setMods(out)
    })()
    return () => { alive = false }
    // `key` résume `entries` : relancer seulement quand une révision change.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [key])
  return { mods: mods ?? [], loading: mods === null }
}

function ListLabel({ children, className = '' }: { children: React.ReactNode; className?: string }) {
  return <p className={`px-6 pb-1.5 pt-1 text-[10.5px] font-bold uppercase tracking-[0.14em] text-[rgb(var(--paid))] ${className}`}>{children}</p>
}

/// Une ligne de la liste : rien à cliquer pour synchroniser, seulement le
/// choix de ce qu'on regarde. La sélection est un filet d'or à gauche.
function Row({ active, onClick, icon, name, state, label }: {
  active: boolean
  onClick: () => void
  icon: React.ReactNode
  name: string
  state: RowState
  label: string
}) {
  return (
    <button
      onClick={onClick}
      className={`relative flex w-full items-center gap-3 px-6 py-2.5 text-left transition-colors duration-150 ${active ? 'bg-[rgb(var(--paid)/0.1)]' : 'hover:bg-white/[0.04]'}`}
    >
      <span
        className={`absolute inset-y-1.5 left-0 w-[2px] origin-center rounded-r bg-[rgb(var(--paid))] transition-transform duration-200 ease-[cubic-bezier(0.23,1,0.32,1)] ${active ? 'scale-y-100' : 'scale-y-0'}`}
      />
      {icon}
      <span className="min-w-0 flex-1">
        <span className={`block truncate text-[12.5px] font-semibold ${active ? 'text-txt-primary' : 'text-txt-secondary'}`}>{name}</span>
        <span className="mt-0.5 flex items-center gap-1.5">
          <span className={`h-1.5 w-1.5 shrink-0 rounded-full ${DOT[state]}`} />
          <span className={`truncate text-[11px] ${WARN.has(state) ? 'text-[rgb(var(--paid-hot))]' : 'text-txt-secondary'}`}>{label}</span>
        </span>
      </span>
    </button>
  )
}

function CloudIcon() {
  return (
    <span className="flex h-7 w-7 shrink-0 items-center justify-center rounded-lg bg-white/[0.04] text-txt-muted">
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.8} strokeLinecap="round" strokeLinejoin="round" className="h-3.5 w-3.5">
        <path d="M7 18a4.5 4.5 0 01-.6-8.96A6 6 0 0118 8.5a4 4 0 01-1 9.5H7z" />
      </svg>
    </span>
  )
}

/// En-tête commun aux deux détails : grand nom, version, et une ligne d'infos.
export function DetailHead({ name, mcVersion, loader, line }: { name: string; mcVersion: string; loader: string; line: React.ReactNode }) {
  return (
    <header className="flex flex-col gap-2">
      <div className="flex items-baseline gap-3">
        <h2 className="truncate text-[26px] font-black leading-tight tracking-[-0.02em]">{name}</h2>
        <span className="shrink-0 text-[12px] font-bold" style={{ color: loaderColor(loader) }}>{mcVersion}</span>
        <span className="shrink-0 text-[11px] uppercase tracking-[0.1em] text-txt-secondary">{loader}</span>
      </div>
      <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-[12px] text-txt-secondary">{line}</div>
      <div className="paid-rule mt-2" />
    </header>
  )
}

const Dot = () => <span className="text-white/15">·</span>

/// Le détail d'une instance de ce PC : ce qui la suit, et ce qui manque.
function LocalDetail({ instance, status, state, cloud }: {
  instance: Instance
  status: InstanceSyncStatus | undefined
  state: RowState
  cloud: SyncInstance | undefined
}) {
  const t = useT()
  const syncId = status?.sync_id ?? cloud?.id ?? null
  const { manifest, mods, loading } = useCloudContent(syncId, cloud?.revision)

  return (
    <div className="paid-swap flex flex-col gap-5">
      <DetailHead
        name={instance.name}
        mcVersion={instance.mc_version}
        loader={instance.loader}
        line={
          <>
            <span className="flex items-center gap-1.5">
              <span className={`h-1.5 w-1.5 rounded-full ${DOT[state]}`} />
              <span className={WARN.has(state) ? 'text-[rgb(var(--paid-hot))]' : 'text-txt-secondary'}>{t(`sync.row.${state}`)}</span>
            </span>
            {cloud && (
              <>
                <Dot />
                <span className="tabular-nums">{formatBytes(cloud.total_bytes)}</span>
                <Dot />
                <span>{t('sync.fileCount', { count: cloud.file_count })}</span>
              </>
            )}
          </>
        }
      />

      {/* La raison exacte, quand une instance ne suit pas. */}
      {status?.issue && WARN.has(state) && (
        <p className="-mt-3 text-[11.5px] leading-relaxed text-[rgb(var(--paid-hot)/0.85)]">{status.issue.message}</p>
      )}

      {syncId === null ? (
        <p className="text-[12.5px] text-txt-secondary">{t('sync.detailNotSynced')}</p>
      ) : loading ? (
        <div className="flex flex-col gap-2">
          <Skeleton className="h-3 w-48 rounded" />
          <Skeleton className="h-3 w-72 rounded" />
          <Skeleton className="h-3 w-60 rounded" />
        </div>
      ) : (
        <>
          {mods.length > 0 && <ReferencedMods mods={mods} />}
          {manifest && <CloudTabs files={manifest.files} mods={mods} rootLabel={instance.name} />}
        </>
      )}
    </div>
  )
}

/// Une instance qui n'existe que sur un autre appareil.
function CloudDetail({ entry, onRestore, onForget }: {
  entry: SyncInstance
  onRestore: (e: SyncInstance) => Promise<void>
  onForget: (id: number) => Promise<void>
}) {
  const t = useT()
  const [busy, setBusy] = useState<'restore' | 'forget' | null>(null)
  const [editing, setEditing] = useState(false)
  const phone = isPhoneOnly(entry)
  const { manifest, mods, loading } = useCloudContent(entry.id, entry.revision)
  const run = async (what: 'restore' | 'forget') => {
    setBusy(what)
    try { await (what === 'restore' ? onRestore(entry) : onForget(entry.id)) } finally { setBusy(null) }
  }

  return (
    <div className="paid-swap flex flex-col gap-5">
      <DetailHead
        name={entry.instance_name}
        mcVersion={entry.mc_version}
        loader={entry.loader}
        line={
          <>
            <span className="text-txt-secondary">{phone ? t('sync.remote.onPhone') : t('sync.detailOnlyElsewhere')}</span>
            <Dot />
            <span className="tabular-nums">{formatBytes(entry.total_bytes)}</span>
          </>
        }
      />
      {phone && <p className="-mt-2 text-[12px] text-txt-secondary">{t('sync.remote.phoneHint')}</p>}
      <div className="flex items-center gap-4">
        {/* Ses réglages se modifient toujours à distance, sans rien
            installer. Celle d'un autre PC peut en plus s'installer ici ;
            celle d'un téléphone ne se lance pas sur PC. */}
        <button
          onClick={() => setEditing(true)}
          disabled={busy !== null}
          className="flex h-9 items-center gap-2 rounded-lg bg-[rgb(var(--paid))] px-4 text-[12px] font-bold text-black transition-[transform,filter] duration-150 ease-out hover:brightness-110 active:scale-[0.97] disabled:opacity-60"
        >
          {t('sync.remote.editSettings')}
        </button>
        {installableOnPc(entry) && (
          <button
            onClick={() => run('restore')}
            disabled={busy !== null}
            className="flex h-9 items-center gap-2 rounded-lg border border-[rgb(var(--paid)/0.5)] px-4 text-[12px] font-bold text-[rgb(var(--paid))] transition-[transform,background-color] duration-150 ease-out hover:bg-[rgb(var(--paid)/0.1)] active:scale-[0.97] disabled:opacity-60"
          >
            {busy === 'restore' && <ButtonSpinner size={13} />}
            {t('sync.remote.install')}
          </button>
        )}
        <button
          onClick={() => run('forget')}
          disabled={busy !== null}
          className="text-[12px] font-semibold text-txt-muted transition-colors duration-150 hover:text-[rgb(var(--paid-hot))] disabled:opacity-60"
        >
          {t('sync.deleteCloudBackup')}
        </button>
      </div>
      {loading ? null : (
        <>
          {mods.length > 0 && <ReferencedMods mods={mods} />}
          {manifest && <CloudTabs files={manifest.files} mods={mods} rootLabel={entry.instance_name} />}
        </>
      )}
      {editing && <RemoteSettingsModal entry={entry} onClose={() => setEditing(false)} />}
    </div>
  )
}

/// Le contenu d'une entrée du cloud, gardé pour la session par révision :
/// repasser d'une instance à l'autre ne recharge rien.
const contentCache = new Map<string, { manifest: SyncManifest | null; mods: ReferencedMod[] }>()

export function useCloudContent(syncId: number | null, revision: number | undefined) {
  const key = syncId === null ? null : `${syncId}:${revision ?? 0}`
  const [state, setState] = useState(() => (key ? contentCache.get(key) ?? null : null))
  useEffect(() => {
    if (!key || syncId === null) return
    const cached = contentCache.get(key)
    if (cached) { setState(cached); return }
    setState(null)
    let alive = true
    Promise.all([
      api.sync.manifest(syncId).catch(() => null),
      api.sync.referencedMods(syncId).catch(() => [] as ReferencedMod[]),
    ]).then(([manifest, mods]) => {
      const value = { manifest, mods }
      contentCache.set(key, value)
      if (alive) setState(value)
    })
    return () => { alive = false }
  }, [key, syncId])
  return { manifest: state?.manifest ?? null, mods: state?.mods ?? [], loading: key !== null && state === null }
}

// ── Mods, packs et shaders ───────────────────────────────────────────────────

const SOURCE_LABEL: Record<ReferencedMod['source'], string> = {
  modrinth: 'Modrinth',
  curseforge: 'CurseForge',
  horizon: 'Horizon',
  unknown: '',
}

/**
 * Le serveur ne stocke jamais les mods, packs et shaders : il garde de quoi
 * les retélécharger. Ce qui ne peut pas l'être passe en tête, en rouge : c'est
 * ce qu'il faudra remettre à la main sur un autre appareil.
 */
export function ReferencedMods({ mods }: { mods: ReferencedMod[] }) {
  const t = useT()
  const manual = mods.filter((m) => !m.automatic)
  const saved = mods.filter((m) => m.automatic).reduce((sum, m) => sum + m.size, 0)

  return (
    // Deux lignes au plus : le total, puis ce qui est à remettre à la main.
    // L'explication longue passe en bulle ; la liste complète est l'onglet
    // « Mods, packs et shaders » de `CloudTabs`.
    <section className="flex flex-col gap-2">
      <p className="truncate text-[12.5px]">
        <span className="font-bold text-txt-primary">{t('sync.referencedTitle', { count: mods.length })}</span>
        <span className="text-txt-secondary"> · {t('sync.refsSaved', { size: formatBytes(saved) })}</span>
      </p>

      {manual.length > 0 && (
        <div className="flex flex-wrap items-center gap-x-2 gap-y-1.5">
          <span title={t('sync.manualText')} className="flex cursor-help items-center gap-1.5 text-[12px] font-semibold text-[rgb(var(--paid-hot))]">
            <span className="h-1.5 w-1.5 rounded-full bg-[rgb(var(--paid-hot))]" />
            {t('sync.manualTitle', { count: manual.length })}
          </span>
          {manual.map((m) => {
            const label = `${m.folder}/${m.file}`
            return m.page_url ? (
              <button
                key={label}
                onClick={() => openExternal(m.page_url!)}
                title={t('sync.manualOpen', { source: SOURCE_LABEL[m.source] })}
                className="max-w-[260px] truncate rounded bg-[rgb(var(--paid-hot)/0.12)] px-1.5 py-0.5 font-mono text-[11px] text-txt-primary transition-colors duration-150 hover:bg-[rgb(var(--paid-hot)/0.2)] active:scale-[0.97]"
              >
                {label} ↗
              </button>
            ) : (
              <span key={label} title={t('sync.unknownSource')} className="max-w-[260px] truncate rounded bg-white/[0.06] px-1.5 py-0.5 font-mono text-[11px] text-txt-primary">
                {label}
              </span>
            )
          })}
        </div>
      )}

    </section>
  )
}

/**
 * Deux onglets au-dessus de l'explorateur : ce que le serveur stocke (la
 * config, fichier par fichier) et les mods, packs et shaders qu'il ne stocke
 * pas mais sait retrouver. Le trait d'or glisse d'un onglet à l'autre.
 */
function CloudTabs({ files, mods, rootLabel }: { files: SyncManifest['files']; mods: ReferencedMod[]; rootLabel: string }) {
  const t = useT()
  const [tab, setTab] = useState<'files' | 'mods'>('files')
  const tabs = [
    { key: 'files' as const, label: t('sync.storedContent'), count: files.length },
    { key: 'mods' as const, label: t('sync.refsTitle'), count: mods.length },
  ]

  return (
    <section className="flex flex-col">
      <div role="tablist" className="flex gap-6 border-b border-white/[0.08]">
        {tabs.map((x) => {
          const on = tab === x.key
          return (
            <button
              key={x.key}
              role="tab"
              aria-selected={on}
              onClick={() => setTab(x.key)}
              className={`relative flex items-center gap-2 pb-2 pt-1 text-[12.5px] font-semibold transition-colors duration-150 ${on ? 'text-txt-primary' : 'text-txt-secondary hover:text-txt-primary'}`}
            >
              {x.label}
              <span className={`rounded px-1.5 text-[10.5px] font-bold tabular-nums ${on ? 'bg-[rgb(var(--paid)/0.18)] text-[rgb(var(--paid))]' : 'bg-white/[0.07] text-txt-secondary'}`}>
                {x.count}
              </span>
              <span
                className={`absolute inset-x-0 -bottom-px h-[2px] origin-center rounded-full bg-[rgb(var(--paid))] transition-transform duration-200 ease-[cubic-bezier(0.23,1,0.32,1)] ${on ? 'scale-x-100' : 'scale-x-0'}`}
              />
            </button>
          )
        })}
      </div>
      {tab === 'files' ? <FileTree files={files} rootLabel={rootLabel} /> : <ModsList mods={mods} />}
    </section>
  )
}

type ModSort = 'name' | 'source' | 'size'

/// Les mods, packs et shaders en liste, aux colonnes de l'explorateur :
/// ce qui est à remettre à la main en tête, puis par dossier et par nom.
function ModsList({ mods }: { mods: ReferencedMod[] }) {
  const t = useT()
  const [sort, setSort] = useState<{ key: ModSort; desc: boolean }>({ key: 'name', desc: false })
  const rows = useMemo(() => {
    const dir = sort.desc ? -1 : 1
    const label = (m: ReferencedMod) => `${m.folder}/${m.file}`
    const by = (a: ReferencedMod, b: ReferencedMod) =>
      sort.key === 'size' ? (a.size - b.size) * dir
      : sort.key === 'source' ? (SOURCE_LABEL[a.source] || '~').localeCompare(SOURCE_LABEL[b.source] || '~') * dir || label(a).localeCompare(label(b))
      : label(a).localeCompare(label(b), undefined, { numeric: true, sensitivity: 'base' }) * dir
    return [...mods].sort((a, b) => Number(a.automatic) - Number(b.automatic) || by(a, b))
  }, [mods, sort])
  const toggle = (key: ModSort) => setSort((s) => (s.key === key ? { key, desc: !s.desc } : { key, desc: key === 'size' }))

  if (mods.length === 0) return <p className="py-6 text-center text-[12.5px] text-txt-secondary">{t('sync.refsNone')}</p>
  return (
    <div className="flex flex-col">
      <div className="grid grid-cols-[minmax(0,1fr)_130px_90px] border-b border-white/[0.08] text-[11.5px] text-txt-secondary">
        <ModHead label={t('sync.explorer.name')} active={sort.key === 'name'} desc={sort.desc} onClick={() => toggle('name')} />
        <ModHead label={t('sync.explorer.source')} active={sort.key === 'source'} desc={sort.desc} onClick={() => toggle('source')} />
        <ModHead label={t('sync.explorer.size')} active={sort.key === 'size'} desc={sort.desc} onClick={() => toggle('size')} right />
      </div>
      {rows.map((m) => {
        const label = `${m.folder}/${m.file}`
        const open = m.page_url ? () => openExternal(m.page_url!) : undefined
        return (
          <button
            key={label}
            onClick={open}
            title={!m.automatic ? t('sync.manualText') : undefined}
            className={`grid grid-cols-[minmax(0,1fr)_130px_90px] items-center rounded-[4px] text-left text-[12.5px] transition-colors duration-100 hover:bg-white/[0.06] ${open ? '' : 'cursor-default'}`}
          >
            <span className="flex min-w-0 items-center gap-2 px-2 py-[5px]">
              <span className={`h-1.5 w-1.5 shrink-0 rounded-full ${m.automatic ? 'bg-white/25' : 'bg-[rgb(var(--paid-hot))]'}`} />
              <span className={`truncate font-mono text-[11.5px] ${m.enabled ? 'text-txt-primary' : 'text-txt-secondary line-through'}`}>{label}</span>
            </span>
            <span className={`truncate px-2 ${m.automatic ? 'text-txt-secondary' : 'text-[rgb(var(--paid-hot))]'}`}>
              {SOURCE_LABEL[m.source] || t('sync.unknownSource')}
            </span>
            <span className="px-2 text-right tabular-nums text-txt-secondary">{formatBytes(m.size)}</span>
          </button>
        )
      })}
    </div>
  )
}

function ModHead({ label, active, desc, onClick, right }: { label: string; active: boolean; desc: boolean; onClick: () => void; right?: boolean }) {
  return (
    <button
      onClick={onClick}
      className={`flex items-center gap-1 px-2 py-1.5 transition-colors duration-150 hover:bg-white/[0.05] hover:text-txt-primary ${right ? 'justify-end' : ''} ${active ? 'text-txt-primary' : ''}`}
    >
      {label}
      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2.2} strokeLinecap="round" className={`h-3 w-3 transition-[opacity,transform] duration-150 ${active ? 'opacity-70' : 'opacity-0'} ${desc ? 'rotate-180' : ''}`}>
        <path d="M6 15l6-6 6 6" />
      </svg>
    </button>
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

  if (SYNC_ENABLED && allowedByFleet && yuyuSignedIn && isPremium()) return <SyncContent />

  return (
    <div className="flex h-full flex-col bg-[rgb(var(--bg-primary))] text-white">
      <PageHeader px={5}>
        <h1 className="text-[16px] font-black tracking-[-0.01em] text-white">{t('sync.title')}</h1>
      </PageHeader>
      <div className="flex-1 overflow-y-auto p-5">
        {!SYNC_ENABLED || !allowedByFleet ? (
          <div className="flex flex-col items-center gap-3 py-16">
            <p className="text-[14px] font-bold text-txt-secondary">{t('sync.comingSoon')}</p>
            <p className="max-w-[280px] text-center text-[11px] text-txt-muted">{(!allowedByFleet && fleetMessage) || t('sync.comingSoonDesc')}</p>
          </div>
        ) : !yuyuSignedIn ? (
          <div className="flex flex-col items-center justify-center gap-3 py-10">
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
        ) : (
          <PremiumGate
            compact
            onUpgrade={() => navigate('/plans')}
            description={t('sync.gateDescription')}
            features={[t('sync.gateFeature1'), t('sync.gateFeature2'), t('sync.gateFeature3')]}
          />
        )}
      </div>
    </div>
  )
}
