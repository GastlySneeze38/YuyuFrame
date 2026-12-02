import { useEffect, useMemo, useState } from 'react'
import { AnimatePresence, motion } from 'framer-motion'
import { api } from '@/api/client'
import { PageHeader, PageHeaderSeparator } from '@/components/ui/PageHeader'
import { Button } from '@/components/ui/Button'
import { BANNERS } from '@/lib/profileBanners'
import { formatDate } from '@/lib/format'
import { demoOpen } from '@/lib/adventDemo'
import { useT } from '@/i18n'
import { useStore, type AccentColor } from '@/stores/useStore'
import { useCosmetics } from '@/stores/useCosmetics'
import { useDemo } from '@/stores/useDevFlags'
import { showError } from '@/stores/useErrorToast'
import type { AdventBox, AdventCalendar, AdventReward } from '@/types/advent'
// La police des grands titres (Unbounded), comme l'écran Soutenir.
import '@/components/plans/support.css'

const EASE_OUT = [0.23, 1, 0.32, 1] as const

/** `AAAA-MM-JJ` → « 1 décembre », dans la langue de l'interface. Le jour est
 *  celui de Paris, déjà calculé par le serveur : on ne le décale pas. */
function useDayFormat() {
  const language = useStore((s) => s.language)
  const locale = language === 'sga' ? 'fr' : language
  return (date: string) => formatDate(`${date}T00:00:00Z`, locale, { day: 'numeric', month: 'long', timeZone: 'UTC' })
}

/**
 * Le calendrier de l'avent (2026-12-02). Une case par jour, qui donne une
 * bannière ou une couleur de profil, ou une couleur de l'interface du
 * launcher. Le serveur décide de tout (`GET /v1/advent`) : quelle case
 * s'ouvre, et ce qu'elle contient, qui reste caché jusqu'à l'ouverture.
 *
 * Épuré, comme le reste du launcher : une seule grille à filets, sans cartes.
 * L'effet passe par le mouvement — neige fine derrière, case du jour qui
 * respire, case qui s'ouvre sur un éclat — et tout s'arrête avec les
 * animations réduites.
 */
export default function Advent() {
  const t = useT()
  const demo = useDemo()
  const signedIn = useStore((s) => s.yuyuSignedIn)
  const calendar = useCosmetics((s) => s.advent)
  const setAdvent = useCosmetics((s) => s.setAdvent)
  const [loading, setLoading] = useState(!calendar)
  const [opening, setOpening] = useState<number | null>(null)
  const [justOpened, setJustOpened] = useState<number | null>(null)
  const [reveal, setReveal] = useState<{ day: number; reward: AdventReward } | null>(null)
  const dayText = useDayFormat()

  // Relu en entrant : un nouveau jour a pu commencer depuis le démarrage.
  useEffect(() => {
    if (!signedIn && !demo) return
    let cancelled = false
    useCosmetics.getState().refresh().finally(() => { if (!cancelled) setLoading(false) })
    return () => { cancelled = true }
  }, [signedIn, demo])

  const open = async (box: AdventBox) => {
    if (!calendar || opening !== null) return
    if (box.state === 'opened' && box.reward) {
      setReveal({ day: box.day, reward: box.reward })
      return
    }
    if (box.state !== 'ready') return
    setOpening(box.day)
    try {
      const result = demo ? demoOpen(calendar, box.day) : await api.advent.open(box.day)
      setAdvent(result.calendar)
      if (result.reward.kind === 'theme') useCosmetics.getState().grantTheme(result.reward.code)
      setJustOpened(box.day)
      // L'éclat d'abord, puis ce qu'elle contenait.
      window.setTimeout(() => setReveal({ day: box.day, reward: result.reward }), 380)
    } catch {
      showError(t('advent.error'))
    } finally {
      setOpening(null)
    }
  }

  const opened = calendar?.boxes.filter((b) => b.state === 'opened').length ?? 0

  return (
    <div className="relative flex h-full flex-col overflow-hidden bg-bg-primary text-txt-primary">
      <Snowfall />
      <PageHeader backTo="/home">
        <PageHeaderSeparator />
        <div className="min-w-0 flex-1">
          <h1 className="text-[16px] font-black leading-[1.2] tracking-[-0.01em]">{calendar?.title ?? t('advent.title')}</h1>
          {calendar && (
            <p className="mt-px text-[10px] text-txt-muted">{t('advent.progress', { opened, total: calendar.boxes.length })}</p>
          )}
        </div>
      </PageHeader>

      {!signedIn && !demo ? (
        <Empty text={t('advent.signIn')} />
      ) : !calendar ? (
        <Empty text={loading ? t('advent.loading') : t('advent.none')} />
      ) : (
        <Board
          calendar={calendar}
          opening={opening}
          justOpened={justOpened}
          onOpen={open}
          dayText={dayText}
        />
      )}

      <AnimatePresence>
        {reveal && <Reveal key={reveal.day} day={reveal.day} reward={reveal.reward} onClose={() => setReveal(null)} />}
      </AnimatePresence>
    </div>
  )
}

function Empty({ text }: { text: string }) {
  return (
    <div className="relative flex flex-1 items-center justify-center px-6">
      <p className="max-w-sm text-center text-[13px] text-txt-muted">{text}</p>
    </div>
  )
}

/** Colonnes de la grille : six pour un calendrier de 24 cases (quatre rangées). */
function columnsFor(count: number) {
  if (count <= 6) return count
  if (count <= 12) return 4
  return count <= 24 ? 6 : 7
}

function Board({ calendar, opening, justOpened, onOpen, dayText }: {
  calendar: AdventCalendar
  opening: number | null
  justOpened: number | null
  onOpen: (box: AdventBox) => void
  dayText: (date: string) => string
}) {
  const t = useT()
  const cols = columnsFor(calendar.boxes.length)
  const rows = Math.ceil(calendar.boxes.length / cols)
  const started = calendar.today >= calendar.starts_on
  const closed = calendar.today > calendar.closes_on
  const late = calendar.boxes.some((b) => b.state === 'ready' && b.date < calendar.today)

  return (
    <div className="relative flex min-h-0 flex-1 flex-col gap-5 px-8 pb-8 pt-6">
      {/* L'en-tête de la page dit déjà le titre : ici, en grand, l'année, et
          ce qu'il faut savoir pour ne rien rater. */}
      <div className="flex flex-shrink-0 flex-wrap items-end justify-between gap-x-8 gap-y-2">
        <motion.h2
          initial={{ opacity: 0, y: 12, filter: 'blur(6px)' }}
          animate={{ opacity: 1, y: 0, filter: 'blur(0px)' }}
          transition={{ duration: 0.6, ease: EASE_OUT }}
          className="font-['Unbounded_Variable'] text-[clamp(26px,3.2vw,44px)] font-bold leading-none tracking-[-0.02em]"
        >
          {calendar.year}
        </motion.h2>
        <p className="font-['IBM_Plex_Mono'] text-[11px] uppercase tracking-[0.12em] text-txt-muted">
          {closed
            ? t('advent.closed')
            : !started
              ? t('advent.startsOn', { date: dayText(calendar.starts_on) })
              : late || calendar.closes_on > calendar.boxes[calendar.boxes.length - 1]!.date
                ? t('advent.catchUp', { date: dayText(calendar.closes_on) })
                : ''}
        </p>
      </div>

      {/* Une grille à filets : `gap-px` sur un fond de filet, chaque case
          sur le fond de la page. */}
      <div
        className="grid min-h-0 flex-1 gap-px overflow-hidden rounded-2xl border border-line-soft bg-line-soft"
        style={{ gridTemplateColumns: `repeat(${cols}, minmax(0, 1fr))`, gridTemplateRows: `repeat(${rows}, minmax(0, 1fr))` }}
      >
        {calendar.boxes.map((box, i) => (
          <Cell
            key={box.day}
            box={box}
            index={i}
            today={box.date === calendar.today}
            catchUp={box.state === 'ready' && box.date < calendar.today}
            busy={opening === box.day}
            burst={justOpened === box.day}
            onOpen={() => onOpen(box)}
            dateText={dayText(box.date)}
          />
        ))}
        {/* Les cases vides de la dernière rangée, pour garder les filets. */}
        {Array.from({ length: rows * cols - calendar.boxes.length }, (_, i) => (
          <div key={`pad-${i}`} className="bg-bg-primary" />
        ))}
      </div>
    </div>
  )
}

function Cell({ box, index, today, catchUp, busy, burst, onOpen, dateText }: {
  box: AdventBox
  index: number
  today: boolean
  catchUp: boolean
  busy: boolean
  burst: boolean
  onOpen: () => void
  dateText: string
}) {
  const t = useT()
  const ready = box.state === 'ready'
  const opened = box.state === 'opened' && box.reward
  const clickable = ready || opened
  const status = today && ready
    ? t('advent.today')
    : catchUp
      ? t('advent.late')
      : box.state === 'missed'
        ? t('advent.missed')
        : box.state === 'locked'
          ? t('advent.locked', { date: dateText })
          : ''

  return (
    <motion.button
      type="button"
      disabled={!clickable || busy}
      onClick={onOpen}
      initial={{ opacity: 0, y: 8 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.45, ease: EASE_OUT, delay: Math.min(index * 0.025, 0.5) }}
      className={`group relative flex min-h-0 flex-col justify-between overflow-hidden bg-bg-primary p-3 text-left transition-colors duration-150 ${
        ready ? 'hover:bg-[rgb(var(--accent)/0.08)] active:scale-[0.98]' : opened ? 'hover:bg-white/[0.03]' : 'cursor-default'
      } ${today && ready ? 'advent-today' : ''}`}
    >
      {/* Une case à ouvrir porte une lueur d'accent, qui monte au survol. */}
      {ready && (
        <span
          aria-hidden
          className="pointer-events-none absolute inset-0 opacity-60 transition-opacity duration-200 group-hover:opacity-100"
          style={{ background: 'radial-gradient(120% 90% at 50% 120%, rgb(var(--accent) / 0.22), transparent 70%)' }}
        />
      )}
      {burst && <span aria-hidden className="advent-burst" />}

      <span className="relative flex items-start justify-between gap-2">
        <span
          className={`font-['Unbounded_Variable'] text-[clamp(16px,2vw,30px)] font-bold leading-none ${
            ready ? 'text-white' : opened ? 'text-white/70' : 'text-white/20'
          }`}
        >
          {box.day}
        </span>
        {status && (
          <span
            className={`truncate font-['IBM_Plex_Mono'] text-[9.5px] uppercase tracking-[0.1em] ${
              ready ? 'text-accent-text' : 'text-white/30'
            }`}
          >
            {status}
          </span>
        )}
      </span>

      <span className="relative flex min-h-0 items-end justify-between gap-2">
        <AnimatePresence mode="wait" initial={false}>
          {opened ? (
            <motion.span
              key="reward"
              initial={{ opacity: 0, scale: 0.9, filter: 'blur(6px)' }}
              animate={{ opacity: 1, scale: 1, filter: 'blur(0px)' }}
              transition={{ duration: 0.45, ease: EASE_OUT }}
              className="flex min-w-0 flex-1 items-center gap-2"
            >
              <RewardSwatch reward={box.reward!} size={26} />
              <span className="min-w-0">
                <span className="block truncate text-[11.5px] font-semibold text-white/85">{box.reward!.label}</span>
              </span>
            </motion.span>
          ) : ready ? (
            <motion.span key="open" exit={{ opacity: 0, scale: 0.95 }} className="text-[11.5px] font-semibold text-white/75 transition-colors group-hover:text-white">
              {busy ? '…' : t('advent.open')}
            </motion.span>
          ) : (
            <span key="lock" className="text-white/15">
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2} strokeLinecap="round" strokeLinejoin="round" className="h-4 w-4">
                <path d="M7 11V8a5 5 0 0110 0v3M6 11h12v9H6z" />
              </svg>
            </span>
          )}
        </AnimatePresence>
      </span>
    </motion.button>
  )
}

/** Ce que contient une case, dessiné : la bannière, la pastille de la
 *  couleur de profil, ou celle de la couleur du launcher (sa vraie teinte,
 *  par `data-accent`). */
function RewardSwatch({ reward, size }: { reward: AdventReward; size: number }) {
  if (reward.kind === 'banner') {
    return (
      <span
        className="block flex-shrink-0 rounded-md border border-white/15"
        style={{ width: size * 1.6, height: size, background: BANNERS[reward.code] ?? 'rgb(255 255 255 / 0.08)' }}
      />
    )
  }
  if (reward.kind === 'theme') {
    return (
      <span data-accent={reward.code} className="block flex-shrink-0 rounded-full border-2 border-white/40 bg-accent" style={{ width: size, height: size }} />
    )
  }
  return <span className="block flex-shrink-0 rounded-full border-2 border-white/40" style={{ width: size, height: size, background: reward.code }} />
}

/** Ce qu'on vient d'ouvrir, en grand, avec de quoi s'en servir tout de suite. */
function Reveal({ day, reward, onClose }: { day: number; reward: AdventReward; onClose: () => void }) {
  const t = useT()
  const setAccentColor = useStore((s) => s.setAccentColor)
  const accentColor = useStore((s) => s.accentColor)
  const [state, setState] = useState<'idle' | 'busy' | 'done'>(() => (reward.kind === 'theme' && accentColor === reward.code ? 'done' : 'idle'))

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => { if (e.key === 'Escape') onClose() }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [onClose])

  const apply = async () => {
    if (reward.kind === 'theme') {
      setAccentColor(reward.code as AccentColor)
      setState('done')
      return
    }
    setState('busy')
    try {
      const profile = await api.friends.myProfile()
      await api.friends.setProfile(reward.kind === 'banner' ? { ...profile, banner: reward.code } : { ...profile, accent: reward.code })
      setState('done')
    } catch {
      setState('idle')
      showError(t('advent.applyError'))
    }
  }

  const big = useMemo(() => <RewardSwatch reward={reward} size={reward.kind === 'banner' ? 110 : 96} />, [reward])

  return (
    <motion.div
      initial={{ opacity: 0 }}
      animate={{ opacity: 1 }}
      exit={{ opacity: 0 }}
      transition={{ duration: 0.2 }}
      onClick={onClose}
      className="absolute inset-0 z-30 flex items-center justify-center bg-black/60 backdrop-blur-sm"
    >
      <motion.div
        initial={{ opacity: 0, scale: 0.94, y: 10, filter: 'blur(8px)' }}
        animate={{ opacity: 1, scale: 1, y: 0, filter: 'blur(0px)' }}
        exit={{ opacity: 0, scale: 0.97 }}
        transition={{ duration: 0.5, ease: EASE_OUT }}
        onClick={(e) => e.stopPropagation()}
        className="flex w-[min(420px,90%)] flex-col items-center gap-5 text-center"
      >
        <p className="font-['IBM_Plex_Mono'] text-[11px] uppercase tracking-[0.14em] text-accent-text">
          {t('advent.reveal.day', { day })} · {t('advent.reveal.unlocked')}
        </p>
        <motion.div
          initial={{ rotate: -6, scale: 0.8 }}
          animate={{ rotate: 0, scale: 1 }}
          transition={{ type: 'spring', duration: 0.7, bounce: 0.35 }}
          className="drop-shadow-[0_18px_40px_rgb(var(--accent)/0.35)]"
        >
          {big}
        </motion.div>
        <div className="flex flex-col gap-1.5">
          <h3 className="font-['Unbounded_Variable'] text-[26px] font-bold leading-tight tracking-[-0.01em]">{reward.label}</h3>
          <p className="text-[12.5px] text-txt-muted">{t(`advent.kinds.${reward.kind}`)}</p>
        </div>
        <div className="flex flex-wrap justify-center gap-2">
          <Button variant="primary" disabled={state !== 'idle'} loading={state === 'busy'} onClick={apply}>
            {state === 'done' ? t('advent.reveal.applied') : reward.kind === 'theme' ? t('advent.reveal.applyTheme') : t('advent.reveal.applyProfile')}
          </Button>
          <Button variant="ghost" onClick={onClose}>{t('advent.reveal.close')}</Button>
        </div>
        <p className="text-[11px] text-white/35">{reward.kind === 'theme' ? t('advent.reveal.themeHint') : t('advent.reveal.profileHint')}</p>
      </motion.div>
    </motion.div>
  )
}

/** Une neige fine derrière la grille : une quarantaine de flocons, posés une
 *  fois, qui ne bougent que par `transform`. */
function Snowfall() {
  const flakes = useMemo(
    () =>
      Array.from({ length: 40 }, (_, i) => {
        const r = (n: number) => ((Math.sin(i * 12.9898 + n * 78.233) * 43758.5453) % 1 + 1) % 1
        return {
          left: `${r(1) * 100}%`,
          size: 1 + r(2) * 2.2,
          duration: 10 + r(3) * 14,
          delay: -r(4) * 24,
          drift: `${(r(5) - 0.5) * 40}px`,
          opacity: 0.25 + r(6) * 0.5,
        }
      }),
    [],
  )
  return (
    <div aria-hidden className="pointer-events-none absolute inset-0 overflow-hidden">
      {flakes.map((f, i) => (
        <span
          key={i}
          className="advent-flake"
          style={{
            left: f.left,
            width: f.size,
            height: f.size,
            opacity: f.opacity,
            animationDuration: `${f.duration}s`,
            animationDelay: `${f.delay}s`,
            ['--drift' as string]: f.drift,
          }}
        />
      ))}
    </div>
  )
}
