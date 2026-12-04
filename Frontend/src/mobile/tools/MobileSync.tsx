import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { useNavigate, useSearchParams } from 'react-router-dom'
import { api } from '@/api/client'
import { useT } from '@/i18n'
import { useStorePick } from '@/stores/useStore'
import { showApiError, showNotice } from '@/stores/useErrorToast'
import { formatBytes } from '@/lib/format'
import { useSyncState } from '@/stores/useSyncState'
import { useSyncAccess } from '@/components/sync/SyncMark'
import { PaidSwitch } from '@/components/paid/PaidScreen'
import { InstanceIcon } from '@/components/instances/InstanceIcon'
import { Skeleton, SkeletonRows } from '@/components/ui/Skeleton'
import { ButtonSpinner } from '@/components/ui/ButtonSpinner'
import { Sheet, SheetTitle } from '@/mobile/ui/Sheet'
import { SwipeTabs } from '@/mobile/ui/SwipeTabs'
import { TouchRange } from '@/mobile/ui/TouchRange'
import { CheckRow, Note, Segmented } from '@/mobile/ui/kit'
import { fetchProjectVersions } from '@/components/mods/modUtils'
import { PROFILE_SYNCED_EVENT } from '@/lib/profileSync'
import { REMOTE_SLIDERS, elsewhereEntries, entryForLocal, installCloudInstance, installableOnPhone, isDesktopOnly, isPhoneOnly, platformLabel, rowState, WARN, type RowState } from '@/lib/syncShared'
import {
  DOT, DetailHead, DeviceIcon, Meter, MiniFigure, ProfileTab, ReferencedMods, SectionLabel, SkeletonLines,
  SourceBreakdown, SpaceBars, useAllRefs, useCloudContent,
} from '@/pages/Sync'
import backdrop from '@/assets/paid/redstone.webp'
import type { Instance, ProfileView, RemoteSettings, SyncDevice, SyncInstance, SyncUsage } from '@/types'

/**
 * La synchronisation sur téléphone (refonte du 2026-11-30) : le même écran
 * que sur PC (`pages/Sync.tsx`), dans sa forme et dans ce qu'il dit.
 *
 * Même cadre doré des écrans payants — en-tête or posé sur l'image du jeu
 * sous un voile, filet d'or, contenu sans cartes séparé par des filets — et
 * les mêmes quatre vues : Vue d'ensemble (les chiffres, les appareils, la
 * répartition des mods, la place, ce qui demande un regard, le profil),
 * Instances, Profil et Réglages. La barre latérale du PC devient une rangée
 * d'onglets qu'on change aussi en balayant (`SwipeTabs`).
 *
 * Ce qui diffère, parce que le téléphone ne lance pas les instances Java du
 * PC : une instance qui n'existe que sur PC se règle à distance (ses
 * réglages sont écrits sur le serveur, `sync_remote_settings_set`) ; une
 * instance du téléphone peut partager ses réglages avec une instance du PC
 * (`sync_link_set`). Une instance d'un autre téléphone s'installe ici, comme
 * une instance d'un autre PC sur PC.
 *
 * Les pièces communes (chiffres, barres, profil, détail) sont celles du PC,
 * exportées par `pages/Sync.tsx` : écrites deux fois, elles divergeraient.
 */

const VIEWS = ['overview', 'instances', 'profile', 'settings'] as const
type View = (typeof VIEWS)[number]

/** Le détail ouvert en feuille : une instance du téléphone, ou une entrée du cloud. */
type Detail = { kind: 'local'; id: string } | { kind: 'cloud'; id: number }

export default function MobileSync() {
  const t = useT()
  const [params, setParams] = useSearchParams()
  const { instances, addInstance } = useStorePick('instances', 'addInstance')

  // L'état local et le cloud viennent du magasin commun, tenu à jour par
  // l'événement `sync_status` ; la place, les appareils et le profil sont
  // propres à cet écran.
  useSyncAccess()
  const overview = useSyncState((s) => s.overview)
  const cloud = useSyncState((s) => s.cloud)
  const [usage, setUsage] = useState<SyncUsage | null>(null)
  const [devices, setDevices] = useState<SyncDevice[] | null>(null)
  const [profile, setProfile] = useState<ProfileView | null>(null)
  const [links, setLinks] = useState<Record<string, number | null>>({})
  const [detail, setDetail] = useState<Detail | null>(null)
  const [editing, setEditing] = useState<SyncInstance | null>(null)
  const [addingTo, setAddingTo] = useState<SyncInstance | null>(null)
  const [linking, setLinking] = useState<Instance | null>(null)

  const loadAccount = useCallback(() => {
    api.sync.usage().then(setUsage).catch(() => {})
    api.sync.devices().then(setDevices).catch(() => setDevices([]))
  }, [])
  useEffect(loadAccount, [loadAccount, cloud])
  useEffect(() => {
    const load = () => { api.sync.profileView().then(setProfile).catch(() => {}) }
    load()
    window.addEventListener(PROFILE_SYNCED_EVENT, load)
    return () => window.removeEventListener(PROFILE_SYNCED_EVENT, load)
  }, [])
  useEffect(() => {
    for (const i of instances) {
      api.sync.link(i.id).then((id) => setLinks((l) => ({ ...l, [i.id]: id }))).catch(() => {})
    }
  }, [instances])

  const auto = overview?.auto ?? true
  const toggleAuto = async () => {
    const next = !auto
    useSyncState.setState((s) => ({ overview: s.overview ? { ...s.overview, auto: next } : s.overview }))
    try {
      await api.sync.setAuto(next)
    } catch (e) {
      useSyncState.setState((s) => ({ overview: s.overview ? { ...s.overview, auto: !next } : s.overview }))
      showApiError(e, t('common.serverUnreachable'))
    }
  }

  const byId = useMemo(() => new Map((overview?.instances ?? []).map((s) => [s.instance_id, s])), [overview])
  // L'entrée du cloud d'une instance d'ici, par le lien de la synchro (et
  // non par le nom : une instance renommée reste la même).
  const cloudOf = useCallback((i: Instance) => entryForLocal(i, cloud, overview?.instances), [cloud, overview])
  // Le cloud ne montre que ce qui n'est pas sur ce téléphone : les siennes
  // sont dans la section du dessus.
  const elsewhere = useMemo(() => elsewhereEntries(cloud, instances, overview?.instances), [cloud, instances, overview])
  const stateOf = useCallback((i: Instance): RowState => rowState(byId.get(i.id), auto), [byId, auto])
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

  const attention = useMemo(
    () => instances
      .filter((i) => WARN.has(stateOf(i)) || manualOf(i) > 0)
      .sort((a, b) => Number(WARN.has(stateOf(b))) - Number(WARN.has(stateOf(a))) || a.name.localeCompare(b.name)),
    [instances, stateOf, manualOf],
  )
  const refs = useAllRefs(cloud)

  const headline = !auto
    ? { text: t('sync.stateOff'), dot: DOT.off }
    : stats.busy
      ? { text: t('sync.stateSyncing'), dot: DOT.syncing }
      : stats.issues > 0
        ? { text: t('sync.stateIssues', { count: stats.issues }), dot: DOT.other }
        : { text: t('sync.live'), dot: `${DOT.ok} paid-live` }

  // La vue vit dans l'adresse (`?v=`), comme sur PC : « Voir » de la
  // notification de sync tombe sur la bonne.
  const view: View = VIEWS.includes(params.get('v') as View) ? (params.get('v') as View) : 'overview'
  const goView = (v: View) => setParams({ v }, { replace: true })

  const handleInstall = async (entry: SyncInstance) => {
    try {
      const { outcome } = await installCloudInstance(entry, addInstance)
      showNotice(outcome.missing.length > 0 ? t('sync.missingAfter', { count: outcome.missing.length }) : t('sync.dataRestored'))
      setDetail(null)
      useSyncState.getState().ensure()
    } catch (e) { showApiError(e, t('common.serverUnreachable')) }
  }

  const detailLocal = detail?.kind === 'local' ? instances.find((i) => i.id === detail.id) ?? null : null
  const detailCloud = detail?.kind === 'cloud' ? elsewhere.find((c) => c.id === detail.id) ?? null : null

  return (
    <div className="paid-scope flex h-full flex-col overflow-hidden bg-[rgb(var(--bg-primary))] text-txt-primary">
      <PaidHeader
        title={t('sync.title')}
        subtitle={t('sync.tagline')}
        status={
          <span className="flex items-center gap-2 text-[13px] font-semibold text-white">
            <span className={`h-2 w-2 rounded-full ${headline.dot}`} />
            {headline.text}
          </span>
        }
        tabs={VIEWS.map((v) => ({
          key: v,
          label: t(`sync.nav.${v}`),
          badge: v === 'instances' && stats.issues > 0 ? stats.issues : undefined,
        }))}
        active={view}
        onTab={goView}
      />

      <SwipeTabs tabs={VIEWS} value={view} onChange={goView}>
        <div key={view} className="min-h-0 flex-1 overflow-y-auto overscroll-contain px-5 pb-[max(32px,env(safe-area-inset-bottom))] pt-6">
          {view === 'overview' && (
            <div className="flex flex-col">
              {/* ── Chiffres ── deux par rangée, posés sur le fond. */}
              <section className="grid grid-cols-2 gap-x-6 gap-y-6">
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
                  <Meter ratio={usage ? usage.used_bytes / usage.max_bytes : 0} width="w-full" />
                </Figure>
                <Figure value={cloud ? String(stats.items) : '—'} label={t('sync.statItems')} note={t('sync.statItemsSub')} />
                <Figure value={cloud ? String(stats.manual) : '—'} label={t('sync.statManual')} note={t('sync.statManualSub')} hot={stats.manual > 0} />
              </section>

              {stats.full > 0 && (
                <p className="mt-5 flex items-center gap-2 text-[13px] font-medium text-[rgb(var(--paid-hot))]">
                  <span className="h-1.5 w-1.5 shrink-0 rounded-full bg-[rgb(var(--paid-hot))]" />
                  {t('sync.issueQuota', { count: stats.full })}
                </p>
              )}

              <div className="paid-rule my-7" />

              <div className="flex flex-col gap-9">
                {/* ── Ce qui demande un regard ── en tête sur téléphone : c'est la seule chose à faire. */}
                <section className="flex flex-col">
                  <SectionLabel>{t('sync.attention')}</SectionLabel>
                  {!overview || !cloud ? (
                    <SkeletonLines />
                  ) : attention.length === 0 ? (
                    <p className="flex items-center gap-2.5 py-2 text-[14px] font-semibold text-txt-primary">
                      <span className={`h-2 w-2 rounded-full ${auto ? `${DOT.ok} paid-live` : DOT.off}`} />
                      {auto ? t('sync.allGood') : t('sync.autoOffText')}
                    </p>
                  ) : (
                    attention.map((inst) => (
                      <button
                        key={inst.id}
                        onClick={() => setDetail({ kind: 'local', id: inst.id })}
                        className="press flex min-h-[52px] items-center gap-3 border-b border-white/[0.07] text-left"
                      >
                        <InstanceIcon instance={inst} size={30} />
                        <span className="flex min-w-0 flex-1 flex-col">
                          <span className="truncate text-[14px] font-semibold text-txt-primary">{inst.name}</span>
                          <span className="flex items-center gap-1.5 truncate text-[12.5px] text-[rgb(var(--paid-hot))]">
                            <span className={`h-1.5 w-1.5 shrink-0 rounded-full ${DOT[stateOf(inst)]}`} />
                            {WARN.has(stateOf(inst)) ? t(`sync.row.${stateOf(inst)}`) : t('sync.manualTitle', { count: manualOf(inst) })}
                          </span>
                        </span>
                        <Chevron />
                      </button>
                    ))
                  )}
                </section>

                {/* ── Appareils ── */}
                <section className="flex flex-col">
                  <SectionLabel>{t('sync.devicesTitle')}</SectionLabel>
                  {devices === null ? (
                    <SkeletonLines />
                  ) : devices.length === 0 ? (
                    <p className="text-[13px] text-txt-secondary">{t('sync.devicesNone')}</p>
                  ) : (
                    devices.map((d, i) => (
                      <div key={i} className="flex min-h-[52px] items-center gap-3 border-b border-white/[0.07]">
                        <span className="flex h-9 w-9 shrink-0 items-center justify-center rounded-lg bg-white/[0.06] text-white/85">
                          <DeviceIcon os={d.os} />
                        </span>
                        <span className="min-w-0 flex-1">
                          <span className="flex items-center gap-2">
                            <span className="truncate text-[14px] font-semibold text-txt-primary">{d.device_name || t('sync.deviceUnnamed')}</span>
                            {d.current && (
                              <span className="shrink-0 rounded px-1.5 py-px text-[10.5px] font-bold text-[rgb(var(--paid))] ring-1 ring-[rgb(var(--paid)/0.45)]">
                                {t('sync.deviceCurrent')}
                              </span>
                            )}
                          </span>
                          {d.os && <span className="block truncate text-[12.5px] text-txt-secondary">{platformLabel(d.os)}</span>}
                        </span>
                        <span className="shrink-0 text-[13px] font-semibold tabular-nums text-txt-primary">{t('sync.deviceInstances', { count: d.instances })}</span>
                      </div>
                    ))
                  )}
                </section>

                {/* ── Mods, packs et shaders ── */}
                <section className="flex flex-col">
                  <SectionLabel>{t('sync.refsTitle')}</SectionLabel>
                  {refs.loading ? <SkeletonLines /> : <SourceBreakdown mods={refs.mods} />}
                </section>

                {/* ── Place par instance ── */}
                <section className="flex flex-col">
                  <SectionLabel>{t('sync.spaceTitle')}</SectionLabel>
                  {cloud === null ? <SkeletonLines /> : <SpaceBars entries={cloud} />}
                </section>

                {/* ── Profil du compte ── */}
                <section className="flex flex-col">
                  <SectionLabel>{t('sync.profile.title')}</SectionLabel>
                  {profile === null ? (
                    <SkeletonLines />
                  ) : !profile.synced ? (
                    <p className="py-2 text-[13px] text-txt-secondary">{t('sync.profile.notYet')}</p>
                  ) : (
                    <button onClick={() => goView('profile')} className="press grid grid-cols-3 items-end gap-x-4 gap-y-4 border-b border-white/[0.07] py-3 text-left">
                      <MiniFigure value={String(profile.settings.length)} label={t('sync.profile.statSettings')} />
                      <MiniFigure value={String(profile.offline.length)} label={t('sync.profile.statAccounts')} />
                      <MiniFigure value={String(profile.skins.length)} label={t('sync.profile.statSkins')} />
                    </button>
                  )}
                </section>
              </div>
            </div>
          )}

          {view === 'instances' && (
            <div className="flex flex-col gap-9">
              <section className="flex flex-col">
                <SectionLabel>{t('sync.mobile.phoneSection')}</SectionLabel>
                {instances.length === 0 ? (
                  <p className="py-2 text-[13px] text-txt-secondary">{t('sync.createInstanceLine1')}</p>
                ) : !overview ? (
                  <SkeletonLines />
                ) : (
                  [...instances]
                    .sort((a, b) => Number(WARN.has(stateOf(b))) - Number(WARN.has(stateOf(a))) || a.name.localeCompare(b.name))
                    .map((inst) => {
                      const state = stateOf(inst)
                      const linked = links[inst.id] ? (cloud ?? []).find((c) => c.id === links[inst.id]) : undefined
                      return (
                        <button
                          key={inst.id}
                          onClick={() => setDetail({ kind: 'local', id: inst.id })}
                          className="press flex min-h-[60px] items-center gap-3 border-b border-white/[0.07] py-2 text-left"
                        >
                          <InstanceIcon instance={inst} size={32} />
                          <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                            <span className="truncate text-[15px] font-semibold text-txt-primary">{inst.name}</span>
                            <span className={`flex items-center gap-1.5 truncate text-[12.5px] ${WARN.has(state) ? 'text-[rgb(var(--paid-hot))]' : 'text-txt-secondary'}`}>
                              <span className={`h-1.5 w-1.5 shrink-0 rounded-full ${DOT[state]}`} />
                              <span className="truncate">
                                {t(`sync.row.${state}`)}
                                {linked && ` · ${t('sync.mobile.linkedTo', { name: linked.instance_name })}`}
                              </span>
                            </span>
                          </span>
                          <Chevron />
                        </button>
                      )
                    })
                )}
              </section>

              <section className="flex flex-col">
                <SectionLabel>{t('sync.remote.title')}</SectionLabel>
                {cloud === null ? (
                  <SkeletonLines />
                ) : elsewhere.length === 0 ? (
                  <p className="py-2 text-[13px] leading-relaxed text-txt-secondary">{t('sync.mobile.cloudEmpty')}</p>
                ) : (
                  elsewhere.map((c) => (
                    <button
                      key={c.id}
                      onClick={() => setDetail({ kind: 'cloud', id: c.id })}
                      className="press flex min-h-[60px] items-center gap-3 border-b border-white/[0.07] py-2 text-left opacity-90"
                    >
                      <span className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-white/[0.05] text-white/60">
                        <DeviceIcon os={isDesktopOnly(c) ? 'windows' : 'android'} />
                      </span>
                      <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                        <span className="truncate text-[15px] font-semibold text-white/80">{c.instance_name}</span>
                        <span className="truncate text-[12.5px] text-txt-secondary">
                          {c.mc_version} · {isDesktopOnly(c) ? t('sync.remote.onPc') : isPhoneOnly(c) ? t('sync.remote.onPhone') : t('sync.detailOnlyElsewhere')}
                        </span>
                      </span>
                      <span className="shrink-0 text-[13px] font-semibold text-[rgb(var(--paid))]">
                        {installableOnPhone(c) ? t('sync.remote.install') : t('sync.remote.editSettings')}
                      </span>
                    </button>
                  ))
                )}
              </section>
            </div>
          )}

          {view === 'profile' && <ProfileTab profile={profile} />}

          {view === 'settings' && (
            <div className="flex flex-col">
              <div className="flex items-center gap-5 py-1">
                <div className="min-w-0 flex-1">
                  <p className="text-[16px] font-bold text-txt-primary">{t('sync.autoTitle')}</p>
                  <p className="mt-1 text-[13px] leading-relaxed text-txt-secondary">{auto ? t('sync.autoText') : t('sync.autoOffText')}</p>
                </div>
                {overview ? <PaidSwitch checked={auto} onChange={toggleAuto} label={t('sync.autoTitle')} /> : <Skeleton className="h-[22px] w-10 rounded-full" />}
              </div>
              <div className="paid-rule my-6" />
              <SectionLabel>{t('sync.whatSyncs')}</SectionLabel>
              <p className="text-[13px] leading-relaxed text-txt-secondary">{t('sync.worldsGoToBackup')}</p>
              {usage && (
                <div className="mt-7 flex flex-col gap-1.5">
                  <span className="text-[13px] font-semibold tabular-nums text-txt-primary">
                    {formatBytes(usage.used_bytes)} <span className="text-txt-secondary">/ {formatBytes(usage.max_bytes)}</span>
                  </span>
                  <Meter ratio={usage.used_bytes / usage.max_bytes} width="w-full" />
                </div>
              )}
              <p className="mt-4 text-[12.5px] text-txt-secondary/80">{t('sync.quotaFooterShort')}</p>
            </div>
          )}
        </div>
      </SwipeTabs>

      <DetailSheet
        local={detailLocal}
        entry={detailLocal ? cloudOf(detailLocal) : detailCloud ?? undefined}
        state={detailLocal ? stateOf(detailLocal) : null}
        issue={detailLocal ? byId.get(detailLocal.id)?.issue ?? null : null}
        linked={detailLocal && links[detailLocal.id] ? (cloud ?? []).find((c) => c.id === links[detailLocal.id]) : undefined}
        onClose={() => setDetail(null)}
        onLink={() => detailLocal && setLinking(detailLocal)}
        onEdit={(e) => setEditing(e)}
        onInstall={handleInstall}
        onAddMod={(e) => setAddingTo(e)}
      />
      <RemoteSettingsSheet entry={editing} onClose={() => setEditing(null)} />
      <AddModSheet entry={addingTo} onClose={() => setAddingTo(null)} />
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

// ── En-tête ─────────────────────────────────────────────────────────────────

/**
 * L'en-tête doré des écrans payants, version téléphone : l'image du jeu sous
 * un voile (sur PC elle vit dans la barre latérale, qui n'existe pas ici),
 * le titre or, l'état, puis les onglets. Le trait d'or glisse sous l'onglet
 * actif.
 */
function PaidHeader<K extends string>({ title, subtitle, status, tabs, active, onTab }: {
  title: string
  subtitle: string
  status: ReactNode
  tabs: { key: K; label: string; badge?: number }[]
  active: K
  onTab: (k: K) => void
}) {
  const t = useT()
  const navigate = useNavigate()
  const back = () => {
    const idx = (window.history.state as { idx?: number } | null)?.idx ?? 0
    if (idx > 0) navigate(-1)
    else navigate('/home', { replace: true })
  }
  // Les onglets prennent la largeur de leur libellé (« Vue d'ensemble » ne
  // tient pas dans un quart d'écran) : le trait d'or se cale donc sur
  // l'onglet actif mesuré, et suit un changement de langue ou de taille.
  const navRef = useRef<HTMLElement>(null)
  const [bar, setBar] = useState<{ x: number; w: number } | null>(null)
  useLayoutEffect(() => {
    const nav = navRef.current
    if (!nav) return
    const measure = () => {
      const el = nav.querySelector<HTMLElement>('[aria-selected="true"]')
      if (el) setBar({ x: el.offsetLeft, w: el.offsetWidth })
    }
    measure()
    const ro = new ResizeObserver(measure)
    ro.observe(nav)
    return () => ro.disconnect()
    // Les libellés et pastilles en clé : `tabs` est un tableau neuf à chaque rendu.
  }, [active, tabs.map((x) => `${x.label}:${x.badge ?? ''}`).join('|')]) // eslint-disable-line react-hooks/exhaustive-deps

  return (
    <header className="relative shrink-0 overflow-hidden">
      <div aria-hidden className="pointer-events-none absolute inset-0">
        <img src={backdrop} alt="" draggable={false} decoding="async" className="absolute inset-0 h-full w-full select-none object-cover object-[38%_60%]" />
        <div className="absolute inset-0 bg-[linear-gradient(180deg,rgb(10_10_13/0.7)_0%,rgb(10_10_13/0.88)_60%,rgb(var(--bg-primary))_100%)]" />
      </div>

      <div className="relative flex items-center gap-2 px-1 pt-[max(8px,env(safe-area-inset-top))]">
        <button onClick={back} aria-label={t('competitive.back')} className="press flex h-11 w-11 shrink-0 items-center justify-center rounded-full text-[rgb(var(--paid-light))]">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2.4} strokeLinecap="round" strokeLinejoin="round" className="h-6 w-6">
            <path d="M15 6l-6 6 6 6" />
          </svg>
        </button>
        <span className="ml-auto pr-4">{status}</span>
      </div>

      <div className="relative flex items-center gap-3 px-5 pb-4 pt-1">
        <span className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-[rgb(var(--paid)/0.16)] text-[rgb(var(--paid))]">
          <svg viewBox="0 0 24 24" fill="currentColor" className="h-5 w-5">
            <path d="M3 7.5l4.5 3.5L12 4l4.5 7L21 7.5 19 18H5L3 7.5zM5 20h14v1.5H5z" />
          </svg>
        </span>
        <div className="min-w-0">
          <h1 className="paid-title truncate text-[24px] font-black leading-[1.15] tracking-[-0.02em]">{title}</h1>
          <p className="truncate text-[13px] text-[rgb(var(--paid-light)/0.75)]">{subtitle}</p>
        </div>
      </div>

      <nav ref={navRef} role="tablist" className="relative flex justify-between border-b border-white/[0.07] px-2">
        {tabs.map((tab) => {
          const on = tab.key === active
          return (
            <button
              key={tab.key}
              role="tab"
              aria-selected={on}
              onClick={() => onTab(tab.key)}
              className={`relative flex h-11 min-w-0 shrink items-center justify-center gap-1.5 px-2.5 text-[13px] font-semibold transition-colors duration-150 ${on ? 'text-[rgb(var(--paid-light))]' : 'text-white/55'}`}
            >
              <span className="truncate">{tab.label}</span>
              {tab.badge !== undefined && (
                <span className="shrink-0 rounded-md bg-[rgb(var(--paid-hot)/0.2)] px-1.5 text-[10.5px] font-bold tabular-nums text-[rgb(var(--paid-hot))]">{tab.badge}</span>
              )}
            </button>
          )
        })}
        {/* Le trait d'or : un seul élément qui glisse, en transform. */}
        {bar && (
          <span
            aria-hidden
            className="absolute bottom-0 left-0 h-[2px] w-[100px] origin-left rounded-full bg-[rgb(var(--paid))] transition-transform duration-200 ease-[cubic-bezier(0.23,1,0.32,1)]"
            style={{ transform: `translateX(${bar.x}px) scaleX(${bar.w / 100})` }}
          />
        )}
      </nav>
    </header>
  )
}

// ── Pièces ──────────────────────────────────────────────────────────────────

/** Le chiffre des écrans payants, à la taille d'une demi-largeur de téléphone. */
function Figure({ value, suffix, label, note, hot, children }: {
  value: string
  suffix?: string
  label: string
  note?: string
  hot?: boolean
  children?: ReactNode
}) {
  return (
    <div className="flex min-w-0 flex-col gap-1.5">
      <span className="truncate text-[10.5px] font-bold uppercase tracking-[0.14em] text-[rgb(var(--paid))]">{label}</span>
      <span className={`flex items-baseline gap-1.5 truncate text-[30px] font-black leading-none tracking-[-0.03em] tabular-nums ${hot ? 'text-[rgb(var(--paid-hot))]' : 'text-txt-primary'}`}>
        {value}
        {suffix && <span className="text-[16px] font-bold tracking-normal text-txt-secondary">{suffix}</span>}
      </span>
      {children}
      {note && <span className="line-clamp-2 text-[12px] leading-snug text-txt-secondary">{note}</span>}
    </div>
  )
}

function Chevron() {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2} strokeLinecap="round" className="h-4 w-4 shrink-0 text-white/35">
      <path d="M9 6l6 6-6 6" />
    </svg>
  )
}

/** Bouton or des écrans payants. */
function GoldButton({ onClick, busy, children }: { onClick: () => void; busy?: boolean; children: ReactNode }) {
  return (
    <button
      onClick={onClick}
      disabled={busy}
      className="press flex h-12 w-full items-center justify-center gap-2 rounded-2xl bg-[rgb(var(--paid))] text-[15px] font-bold text-black disabled:opacity-60"
    >
      {busy && <ButtonSpinner size={15} color="black" trackColor="rgba(0,0,0,0.15)" />}
      {children}
    </button>
  )
}

// ── Détail d'une instance ───────────────────────────────────────────────────

/**
 * Le détail du PC (`LocalDetail` / `CloudDetail`) dans une feuille : l'état,
 * le poids, ce que le serveur sait retélécharger et ce qu'il faudra remettre
 * à la main, puis le geste propre au téléphone.
 */
function DetailSheet({ local, entry, state, issue, linked, onClose, onLink, onEdit, onInstall, onAddMod }: {
  local: Instance | null
  entry: SyncInstance | undefined
  state: RowState | null
  issue: { message: string } | null
  linked: SyncInstance | undefined
  onClose: () => void
  onLink: () => void
  onEdit: (e: SyncInstance) => void
  onInstall: (e: SyncInstance) => Promise<void>
  onAddMod: (e: SyncInstance) => void
}) {
  const t = useT()
  const [busy, setBusy] = useState(false)
  const open = local !== null || entry !== undefined
  const { mods, loading } = useCloudContent(entry?.id ?? null, entry?.revision)
  const remote = !local && entry
  const desktop = remote ? isDesktopOnly(entry) : false

  const install = async () => {
    if (!entry) return
    setBusy(true)
    try { await onInstall(entry) } finally { setBusy(false) }
  }

  const [removing, setRemoving] = useState<string | null>(null)
  const remove = async (key: string, file: string) => {
    if (!entry) return
    setRemoving(key)
    try {
      await api.sync.remoteRemoveMod(entry.id, key)
      showNotice(t('sync.mobile.removedMod', { name: file }))
    } catch (e) {
      showApiError(e, t('common.serverUnreachable'))
    } finally {
      setRemoving(null)
    }
  }

  return (
    <Sheet
      open={open}
      onClose={onClose}
      full
      label={local?.name ?? entry?.instance_name}
      footer={
        remote ? (
          // Les réglages se modifient toujours sans rien installer ; seule
          // une instance Horizon qui n'est pas que sur PC peut en plus
          // s'installer ici (`installableOnPhone`).
          <div className="paid-scope flex flex-col gap-2">
            <GoldButton onClick={() => onEdit(entry)}>{t('sync.remote.editSettings')}</GoldButton>
            {installableOnPhone(entry) && (
              <button
                onClick={install}
                disabled={busy}
                className="press flex h-12 w-full items-center justify-center gap-2 rounded-2xl border border-[rgb(var(--paid)/0.5)] text-[15px] font-bold text-[rgb(var(--paid))] disabled:opacity-60"
              >
                {busy && <ButtonSpinner size={14} />}
                {t('sync.remote.install')}
              </button>
            )}
          </div>
        ) : undefined
      }
    >
      <div className="paid-scope flex flex-col gap-6">
        {(local || entry) && (
          <DetailHead
            name={local?.name ?? entry!.instance_name}
            mcVersion={local?.mc_version ?? entry!.mc_version}
            loader={local?.loader ?? entry!.loader}
            line={
              <>
                {state ? (
                  <span className="flex items-center gap-1.5">
                    <span className={`h-1.5 w-1.5 rounded-full ${DOT[state]}`} />
                    <span className={WARN.has(state) ? 'text-[rgb(var(--paid-hot))]' : ''}>{t(`sync.row.${state}`)}</span>
                  </span>
                ) : (
                  <span>{desktop ? t('sync.remote.onPc') : t('sync.detailOnlyElsewhere')}</span>
                )}
                {entry && (
                  <>
                    <span className="text-white/15">·</span>
                    <span className="tabular-nums">{formatBytes(entry.total_bytes)}</span>
                    <span className="text-white/15">·</span>
                    <span>{t('sync.fileCount', { count: entry.file_count })}</span>
                  </>
                )}
              </>
            }
          />
        )}

        {issue && state && WARN.has(state) && (
          <p className="-mt-3 text-[12.5px] leading-relaxed text-[rgb(var(--paid-hot)/0.85)]">{issue.message}</p>
        )}
        {desktop && <p className="-mt-2 text-[13px] leading-relaxed text-txt-secondary">{t('sync.mobile.remoteHint')}</p>}

        {/* Une instance du téléphone peut partager ses réglages avec une du PC. */}
        {local && (
          <section className="flex flex-col">
            <SectionLabel>{t('sync.mobile.linkTitle')}</SectionLabel>
            <button onClick={onLink} className="press flex min-h-[52px] items-center gap-3 border-b border-white/[0.07] text-left">
              <span className="min-w-0 flex-1 truncate text-[14px] text-txt-primary">
                {linked ? t('sync.mobile.linkedTo', { name: linked.instance_name }) : t('sync.mobile.linkNone')}
              </span>
              <Chevron />
            </button>
          </section>
        )}

        {!entry ? (
          <p className="text-[13px] text-txt-secondary">{t('sync.detailNotSynced')}</p>
        ) : loading ? (
          <SkeletonLines />
        ) : mods.length > 0 || remote ? (
          <section className="flex flex-col gap-3">
            <SectionLabel>{t('sync.refsTitle')}</SectionLabel>
            {/* Une instance du PC : on ajoute et on retire dans la liste du
                cloud, sans rien télécharger ici. */}
            {remote && entry.loader !== 'horizon' && (
              <button
                onClick={() => onAddMod(entry)}
                className="press flex h-11 items-center justify-center gap-2 rounded-xl bg-[rgb(var(--paid)/0.14)] text-[14px] font-bold text-[rgb(var(--paid-light))]"
              >
                <span className="text-[18px] leading-none">+</span>
                {t('sync.mobile.addMod')}
              </button>
            )}
            {mods.length > 0 && <ReferencedMods mods={mods} />}
            <div className="flex flex-col">
              {[...mods]
                .sort((a, b) => Number(a.automatic) - Number(b.automatic) || a.file.localeCompare(b.file))
                .map((m) => {
                  const key = `${m.folder}/${m.file}`
                  return (
                    <div key={key} className="flex min-h-[44px] items-center gap-3 border-b border-white/[0.06]">
                      <span className={`h-1.5 w-1.5 shrink-0 rounded-full ${m.automatic ? 'bg-[rgb(var(--paid))]' : 'bg-[rgb(var(--paid-hot))]'}`} />
                      <span className={`min-w-0 flex-1 truncate text-[13px] ${m.enabled ? 'text-txt-primary' : 'text-txt-secondary line-through'}`}>{m.file}</span>
                      {remote ? (
                        <button
                          onClick={() => void remove(key, m.file)}
                          disabled={removing !== null}
                          className="press flex h-8 shrink-0 items-center gap-1.5 rounded-lg px-2 text-[12px] font-semibold text-txt-secondary disabled:opacity-50"
                        >
                          {removing === key && <ButtonSpinner size={11} />}
                          {t('sync.mobile.removeMod')}
                        </button>
                      ) : (
                        <span className="shrink-0 text-[11.5px] tabular-nums text-txt-secondary">{formatBytes(m.size)}</span>
                      )}
                    </div>
                  )
                })}
            </div>
          </section>
        ) : null}
      </div>
    </Sheet>
  )
}

// ── Ajouter un mod à une instance du PC ─────────────────────────────────────

type AddKind = 'mod' | 'resourcepack' | 'shader'

/**
 * Chercher sur Modrinth ce qui convient à une instance du PC (sa version, son
 * loader) et l'ajouter à la liste du cloud. Rien n'est téléchargé sur le
 * téléphone : le PC le fera à sa prochaine synchronisation
 * (`sync_remote_add_mod`, qui revérifie la compatibilité).
 */
export function AddModSheet({ entry, onClose }: { entry: SyncInstance | null; onClose: () => void }) {
  const t = useT()
  const [kind, setKind] = useState<AddKind>('mod')
  const [query, setQuery] = useState('')
  const [hits, setHits] = useState<Record<string, unknown>[] | null>(null)
  const [adding, setAdding] = useState<string | null>(null)
  // Une instance vanilla n'a pas de loader : pas de mods, seulement des packs.
  const vanilla = !entry || entry.loader === 'vanilla' || !entry.loader
  const effectiveKind: AddKind = vanilla && kind === 'mod' ? 'resourcepack' : kind

  useEffect(() => {
    if (!entry) return
    setHits(null)
    let alive = true
    const timer = window.setTimeout(() => {
      api.mods
        .searchAdvanced({
          query: query.trim(),
          gameVersion: entry.mc_version,
          loader: effectiveKind === 'mod' ? entry.loader : undefined,
          projectType: effectiveKind,
          sort: query.trim() ? 'relevance' : 'downloads',
          limit: 20,
        })
        .then((r) => { if (alive) setHits(r.hits) })
        .catch((e) => { if (alive) { setHits([]); showApiError(e, t('common.serverUnreachable')) } })
    }, 300)
    return () => { alive = false; window.clearTimeout(timer) }
  }, [entry, query, effectiveKind]) // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => { if (!entry) { setQuery(''); setKind('mod') } }, [entry])

  const add = async (hit: Record<string, unknown>) => {
    if (!entry) return
    const projectId = String(hit.project_id ?? '')
    const title = String(hit.title ?? projectId)
    setAdding(projectId)
    try {
      const versions = await fetchProjectVersions(projectId, effectiveKind === 'mod' ? entry.loader : '', entry.mc_version)
      const version = versions.find((v) => v.version_type === 'release') ?? versions[0]
      if (!version) {
        showNotice(t('sync.mobile.addModNoVersion'))
        return
      }
      await api.sync.remoteAddMod(entry.id, version.id)
      showNotice(t('sync.mobile.addModAdded', { name: title }))
    } catch (e) {
      showApiError(e, t('common.serverUnreachable'))
    } finally {
      setAdding(null)
    }
  }

  const kinds: { value: AddKind; label: string }[] = [
    ...(vanilla ? [] : [{ value: 'mod' as const, label: t('sync.mobile.kindMod') }]),
    { value: 'resourcepack', label: t('sync.mobile.kindPack') },
    { value: 'shader', label: t('sync.mobile.kindShader') },
  ]

  return (
    <Sheet open={entry !== null} onClose={onClose} full header={<SheetTitle>{t('sync.mobile.addModTitle', { name: entry?.instance_name ?? '' })}</SheetTitle>}>
      <div className="paid-scope flex flex-col gap-4">
        <p className="text-[13px] leading-relaxed text-txt-secondary">{t('sync.mobile.addModHint')}</p>
        <Segmented value={effectiveKind} options={kinds} onChange={setKind} size="sm" />
        <input
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder={t('sync.mobile.addModSearch')}
          className="h-11 border-b border-white/15 bg-transparent px-1 text-[15px] text-white outline-none transition-colors duration-150 placeholder:text-white/35 focus:border-[rgb(var(--paid)/0.7)]"
        />
        {hits === null ? (
          <SkeletonRows count={6} />
        ) : hits.length === 0 ? (
          <p className="py-2 text-[13px] text-txt-secondary">{t('sync.mobile.addModEmpty', { version: entry?.mc_version ?? '', loader: entry?.loader ?? '' })}</p>
        ) : (
          <div className="flex flex-col">
            {hits.map((hit) => {
              const id = String(hit.project_id ?? '')
              return (
                <div key={id} className="flex min-h-[60px] items-center gap-3 border-b border-white/[0.06] py-2">
                  {typeof hit.icon_url === 'string' && hit.icon_url ? (
                    <img src={hit.icon_url} alt="" loading="lazy" className="h-10 w-10 shrink-0 rounded-lg bg-white/[0.04] object-cover" />
                  ) : (
                    <span className="h-10 w-10 shrink-0 rounded-lg bg-white/[0.06]" />
                  )}
                  <span className="flex min-w-0 flex-1 flex-col">
                    <span className="truncate text-[14px] font-semibold text-txt-primary">{String(hit.title ?? id)}</span>
                    <span className="line-clamp-1 text-[12px] text-txt-secondary">{String(hit.description ?? '')}</span>
                  </span>
                  <button
                    onClick={() => void add(hit)}
                    disabled={adding !== null}
                    className="press flex h-9 shrink-0 items-center gap-1.5 rounded-xl bg-[rgb(var(--paid)/0.16)] px-3 text-[13px] font-bold text-[rgb(var(--paid-light))] disabled:opacity-50"
                  >
                    {adding === id && <ButtonSpinner size={12} />}
                    {t('sync.mobile.addModAdd')}
                  </button>
                </div>
              )
            })}
          </div>
        )}
      </div>
    </Sheet>
  )
}

// ── Réglages d'une instance d'un autre appareil ─────────────────────────────

type Options = Record<string, string>

export function RemoteSettingsSheet({ entry, onClose }: { entry: SyncInstance | null; onClose: () => void }) {
  return (
    <Sheet open={entry !== null} onClose={onClose} full header={<SheetTitle>{entry?.instance_name}</SheetTitle>}>
      {entry && <RemoteSettingsEditor entry={entry} onSaved={onClose} />}
    </Sheet>
  )
}

/**
 * Les réglages du jeu d'une instance, lus et écrits dans le cloud : les
 * curseurs courants, puis tous les réglages d'`options.txt`. Dans la feuille
 * de l'écran Sync, et dans l'onglet « Paramètres du jeu » des paramètres d'une
 * instance du cloud (`InstanceSettingsModal`).
 */
export function RemoteSettingsEditor({ entry, onSaved }: { entry: SyncInstance; onSaved?: () => void }) {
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
    api.sync.remoteSettings(entry.id).then(setSettings).catch((e) => showApiError(e, t('common.serverUnreachable')))
  }, [entry.id]) // eslint-disable-line react-hooks/exhaustive-deps

  const options: Options = useMemo(() => {
    const file = settings?.files.find((f) => f.path === 'options.txt')
    return Object.fromEntries(file?.entries ?? [])
  }, [settings])
  const value = (key: string) => changes[key] ?? options[key]
  const set = (key: string, v: string) => setChanges((c) => ({ ...c, [key]: v }))
  const count = Object.keys(changes).length

  const save = async () => {
    if (count === 0) return
    setSaving(true)
    try {
      await api.sync.setRemoteSettings(entry.id, 'options.txt', changes)
      showNotice(t('sync.mobile.savedRemote'))
      // Les valeurs enregistrées deviennent la référence : le compteur
      // retombe à zéro si l'éditeur reste ouvert (onglet des paramètres).
      setSettings((s) => s && {
        ...s,
        files: s.files.map((f) => f.path === 'options.txt'
          ? { ...f, entries: Object.entries({ ...Object.fromEntries(f.entries), ...changes }) as [string, string][] }
          : f),
      })
      setChanges({})
      onSaved?.()
    } catch (e) {
      showApiError(e, t('common.serverUnreachable'))
    } finally {
      setSaving(false)
    }
  }

  const needle = query.trim().toLowerCase()
  const rawKeys = Object.keys(options).filter((k) => !needle || k.toLowerCase().includes(needle))

  return (
    <div className="paid-scope flex flex-col gap-6">
      <div>
        {!settings ? (
          <SkeletonRows count={6} />
        ) : Object.keys(options).length === 0 ? (
          <Note>{t('sync.mobile.noOptions')}</Note>
        ) : (
          <div className="flex flex-col gap-6">
            <p className="text-[13px] leading-relaxed text-txt-secondary">{t('sync.mobile.remoteHint')}</p>
            <div className="flex flex-col gap-5">
              {REMOTE_SLIDERS.filter((s) => options[s.key] !== undefined && Number.isFinite(s.read(options[s.key]))).map((s) => {
                const n = s.read(value(s.key))
                return (
                  <div key={s.key} className="flex flex-col gap-2">
                    <div className="flex items-baseline justify-between gap-3">
                      <span className="text-[15px] text-txt-primary">{t(`sync.mobile.setting.${s.label}`)}</span>
                      <span className={`text-[15px] font-semibold tabular-nums ${changes[s.key] !== undefined ? 'text-[rgb(var(--paid))]' : 'text-white/80'}`}>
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
                    className="h-11 border-b border-white/15 bg-transparent px-1 text-[15px] text-white outline-none transition-colors duration-150 placeholder:text-white/35 focus:border-[rgb(var(--paid)/0.7)]"
                  />
                  <div className="flex flex-col">
                    {rawKeys.slice(0, 200).map((k) => (
                      <label key={k} className="flex flex-col gap-1 border-b border-white/[0.06] py-2.5">
                        <span className="truncate font-mono text-[12px] text-txt-secondary">{k}</span>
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
      </div>
      {settings && Object.keys(options).length > 0 && (
        <button
          onClick={save}
          disabled={count === 0 || saving}
          className="press sticky bottom-0 h-12 w-full rounded-2xl bg-[rgb(var(--paid))] text-[15px] font-bold text-black disabled:opacity-40"
        >
          {saving ? t('sync.saving') : t('sync.mobile.saveRemote', { count })}
        </button>
      )}
    </div>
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
