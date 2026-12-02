import { motion } from 'framer-motion'
import { useNavigate } from 'react-router-dom'
import { BANNERS } from '@/lib/profileBanners'
import { useAdventDayFormat } from '@/lib/adventDate'
import { liveAdvent, useCosmetics } from '@/stores/useCosmetics'
import { useT } from '@/i18n'
import type { AdventBox } from '@/types/advent'

/** Cases montrées en aperçu : une semaine et un jour, autour d'aujourd'hui. */
const PREVIEW = 8
const EASE_OUT = [0.23, 1, 0.32, 1] as const

/**
 * Le calendrier de l'avent sur l'accueil, sous le titre (2026-12-02) : une
 * grande carte qui y mène, avec en aperçu les cases autour d'aujourd'hui —
 * ouvertes (ce qu'elles ont donné), à ouvrir (lueur d'accent), à venir.
 * Rien hors saison : la carte n'existe que tant qu'un calendrier est ouvert.
 */
export function AdventCard() {
  const t = useT()
  const navigate = useNavigate()
  const dayText = useAdventDayFormat()
  const calendar = useCosmetics((s) => liveAdvent(s.advent))
  if (!calendar) return null

  const boxes = calendar.boxes
  const todayIndex = boxes.findIndex((b) => b.date === calendar.today)
  const anchor = todayIndex >= 0 ? todayIndex : calendar.today < calendar.starts_on ? 0 : boxes.length - 1
  const start = Math.max(0, Math.min(anchor - 3, boxes.length - PREVIEW))
  const preview = boxes.slice(start, start + PREVIEW)
  const ready = boxes.filter((b) => b.state === 'ready').length
  const opened = boxes.filter((b) => b.state === 'opened').length
  const status = calendar.today < calendar.starts_on
    ? t('advent.startsOn', { date: dayText(calendar.starts_on) })
    : ready > 0
      ? t('advent.card.toOpen', { count: ready })
      : t('advent.card.upToDate')

  return (
    <motion.button
      type="button"
      initial={{ opacity: 0, y: 8, filter: 'blur(6px)' }}
      animate={{ opacity: 1, y: 0, filter: 'blur(0px)' }}
      transition={{ duration: 0.45, ease: EASE_OUT }}
      onClick={() => navigate('/advent')}
      className="group relative flex w-[min(34vw,380px)] flex-col gap-3 overflow-hidden rounded-2xl border border-[rgb(var(--accent-text)/0.3)] bg-[rgba(14,13,24,0.74)] p-4 text-left shadow-[0_12px_34px_rgba(0,0,0,0.45)] backdrop-blur-[8px] transition-[border-color,transform] duration-200 hover:border-[rgb(var(--accent-text)/0.6)] active:scale-[0.98] max-sm:w-full"
    >
      {/* Une neige fine, la même que la ligne du rail. */}
      <span aria-hidden className="rail-advent-snow pointer-events-none absolute inset-0" />
      <span
        aria-hidden
        className="pointer-events-none absolute inset-0 opacity-70 transition-opacity duration-200 group-hover:opacity-100"
        style={{ background: 'radial-gradient(90% 120% at 100% 0%, rgb(var(--accent) / 0.25), transparent 60%)' }}
      />

      <span className="relative flex items-start justify-between gap-3">
        <span className="flex min-w-0 flex-col gap-1">
          <span className="font-['IBM_Plex_Mono'] text-[10px] uppercase tracking-[0.14em] text-[rgb(var(--accent-text))]">
            {t('advent.progress', { opened, total: boxes.length })}
          </span>
          <span className="truncate text-[17px] font-bold leading-tight text-white">{calendar.title}</span>
          <span className="truncate text-[12px] text-white/55">{status}</span>
        </span>
        <span className="flex h-8 w-8 flex-none items-center justify-center rounded-full bg-white/[0.06] text-white/60 transition-[background-color,color,transform] duration-200 group-hover:translate-x-0.5 group-hover:bg-[rgb(var(--accent)/0.3)] group-hover:text-white">
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2.2} strokeLinecap="round" strokeLinejoin="round" className="h-4 w-4">
            <path d="M9 6l6 6-6 6" />
          </svg>
        </span>
      </span>

      {/* L'aperçu : les cases autour d'aujourd'hui. */}
      <span className="relative grid gap-1.5" style={{ gridTemplateColumns: `repeat(${preview.length}, minmax(0, 1fr))` }}>
        {preview.map((box) => (
          <PreviewCell key={box.day} box={box} today={box.date === calendar.today} />
        ))}
      </span>
    </motion.button>
  )
}

function PreviewCell({ box, today }: { box: AdventBox; today: boolean }) {
  const ready = box.state === 'ready'
  const reward = box.state === 'opened' ? box.reward : null
  const fill = reward
    ? reward.kind === 'banner'
      ? BANNERS[reward.code]
      : reward.kind === 'accent'
        ? reward.code
        : undefined
    : undefined
  return (
    <span
      data-accent={reward?.kind === 'theme' ? reward.code : undefined}
      className={`relative flex aspect-[4/5] items-start justify-start overflow-hidden rounded-md border p-1 text-[10px] font-bold leading-none ${
        reward
          ? `border-white/15 text-white/90 ${reward.kind === 'theme' ? 'bg-accent' : ''}`
          : ready
            ? `border-[rgb(var(--accent-text)/0.55)] bg-[rgb(var(--accent)/0.18)] text-white ${today ? 'advent-today' : ''}`
            : 'border-white/[0.07] bg-white/[0.02] text-white/25'
      }`}
      style={fill ? { background: fill } : undefined}
    >
      <span className="relative drop-shadow-[0_1px_2px_rgba(0,0,0,0.8)]">{box.day}</span>
    </span>
  )
}
