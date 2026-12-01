import { useEffect, useState } from 'react'
import { useFleet } from '@/stores/useFleet'
import { useStorePick } from '@/stores/useStore'
import { useDemo } from '@/stores/useDevFlags'
import { TOOLS_MONTH_EUR, YEARLY_EXPENSES, YEARLY_GOAL_EUR, coverage, euros } from '@/data/membership'
import { useT } from '@/i18n'

/**
 * La cagnotte de l'année, en tête de l'écran « Soutenir » : ce que coûte
 * YuyuFrame, ce qui est déjà collecté, et ce qui manque. C'est la première
 * chose qu'on voit, avec les deux gestes possibles juste dessous.
 *
 * La barre est découpée par dépense (serveur, domaine, Apple, outils) et se
 * remplit dans cet ordre : on lit d'un coup d'œil ce qui est déjà payé. Le
 * montant collecté vient du serveur ; sans lui (serveur d'avant, hors ligne
 * sans cache), l'objectif et son détail restent affichés, sans barre pleine.
 */
export function FundingGoal({
  compact,
  status,
  onJoin,
  onDonate,
}: {
  compact: boolean
  status: React.ReactNode
  onJoin: () => void
  onDonate: () => void
}) {
  const t = useT()
  const { language } = useStorePick('language')
  const demo = useDemo()
  const real = useFleet((s) => s.config.funding)
  const funding = real ?? (demo ? { year: new Date().getFullYear(), raised_cents: 13_700 } : null)
  const year = funding?.year ?? new Date().getFullYear()
  const raised = funding ? funding.raised_cents / 100 : null
  const ratio = raised == null ? 0 : Math.min(1, raised / YEARLY_GOAL_EUR)
  const covered = coverage(raised ?? 0)
  const shown = useCountUp(raised ?? 0)
  const left = Math.max(0, YEARLY_GOAL_EUR - (raised ?? 0))
  const eur = (v: number) => euros(v, language)

  return (
    <section className="support-card rise-in relative isolate overflow-hidden rounded-3xl border border-line bg-surface-2">
      {/* Halo de l'accent derrière le chiffre : la seule touche de couleur
          avant la barre. */}
      <div aria-hidden className="pointer-events-none absolute -left-24 -top-32 -z-10 h-80 w-80 rounded-full bg-[rgb(var(--accent)/0.22)] blur-[90px]" />
      <div aria-hidden className="bg-grid pointer-events-none absolute inset-0 -z-10" />

      <div className={`flex flex-col ${compact ? 'gap-5 p-5' : 'gap-7 p-8'}`}>
        <div className="flex flex-wrap items-center justify-between gap-3">
          <span className="text-[11px] font-bold uppercase tracking-[0.16em] text-accent-text">
            {t('plans.funding.kicker', { year })}
          </span>
          {status}
        </div>

        <div className="flex flex-col gap-2.5">
          <h1 className={`max-w-3xl font-black leading-[1.08] tracking-[-0.025em] text-txt-primary ${compact ? 'text-[25px]' : 'text-[34px]'}`}>
            {t('plans.funding.title', { goal: eur(YEARLY_GOAL_EUR) })}
          </h1>
          <p className="max-w-2xl text-[14px] leading-relaxed text-txt-secondary">{t('plans.funding.text')}</p>
        </div>

        {/* ── Le chiffre et la barre ── */}
        <div className="flex flex-col gap-3">
          <div className="flex flex-wrap items-end justify-between gap-x-6 gap-y-1">
            {raised != null ? (
              <div className="flex items-baseline gap-2">
                <span className={`font-black tabular-nums tracking-[-0.03em] text-txt-primary ${compact ? 'text-[38px]' : 'text-[52px]'} leading-none`}>
                  {eur(Math.round(shown))} €
                </span>
                <span className="text-[14px] font-semibold text-txt-secondary">{t('plans.funding.of', { goal: eur(YEARLY_GOAL_EUR) })}</span>
              </div>
            ) : (
              <span className="text-[14px] font-semibold text-txt-secondary">{t('plans.funding.unknown', { goal: eur(YEARLY_GOAL_EUR) })}</span>
            )}
            {raised != null && (
              <span className={`text-[13px] font-bold tabular-nums ${left > 0 ? 'text-[#fbbf24]' : 'text-[rgb(134,239,172)]'}`}>
                {left > 0 ? t('plans.funding.left', { left: eur(Math.ceil(left)) }) : t('plans.funding.reached')}
              </span>
            )}
          </div>

          <div className="relative h-3.5" role="progressbar" aria-valuemin={0} aria-valuemax={YEARLY_GOAL_EUR} aria-valuenow={Math.round(raised ?? 0)}>
            <Segments tone="track" />
            {ratio > 0 && (
              <div
                className="fund-fill absolute inset-0"
                style={{ clipPath: `inset(0 ${(1 - ratio) * 100}% 0 0 round 999px)` }}
              >
                <Segments tone="fill" />
                <div className="fund-sheen pointer-events-none absolute inset-y-0 left-0 w-1/4 bg-gradient-to-r from-transparent via-white/35 to-transparent" />
              </div>
            )}
          </div>
        </div>

        {/* ── Le détail des dépenses ── */}
        <ul className={`grid gap-2 ${compact ? 'grid-cols-1' : 'grid-cols-2'}`}>
          {YEARLY_EXPENSES.map((e, i) => {
            const part = covered[e.id]
            return (
              <li
                key={e.id}
                className="rise-in flex items-center gap-3 rounded-2xl border border-line-soft bg-black/20 px-4 py-3"
                style={{ '--rise-delay': `${260 + i * 60}ms` } as React.CSSProperties}
              >
                <span className="h-8 w-1.5 shrink-0 rounded-full" style={{ background: e.color }} />
                <span className="flex min-w-0 flex-1 flex-col">
                  <span className="flex items-baseline justify-between gap-3">
                    <span className="truncate text-[13.5px] font-bold text-txt-primary">{t(`plans.funding.items.${e.id}.label`)}</span>
                    <span className="shrink-0 text-[13px] font-bold tabular-nums text-txt-primary">{eur(e.eur)} €</span>
                  </span>
                  <span className="flex items-baseline justify-between gap-3">
                    <span className="min-w-0 text-[12px] leading-snug text-txt-secondary">
                      {t(`plans.funding.items.${e.id}.text`, { month: eur(TOOLS_MONTH_EUR) })}
                    </span>
                    {raised != null && <CoverBadge part={part} />}
                  </span>
                </span>
              </li>
            )
          })}
        </ul>

        {/* ── Les deux gestes ── */}
        <div className={`flex gap-2 ${compact ? 'flex-col' : 'flex-row'}`}>
          <button
            onClick={onJoin}
            className="h-11 rounded-xl bg-accent px-6 text-[14px] font-bold text-white transition-[background-color,transform] duration-150 hover:bg-accent-hover active:scale-[0.97]"
          >
            {t('plans.funding.ctaJoin')}
          </button>
          <button
            onClick={onDonate}
            className="h-11 rounded-xl bg-white/[0.08] px-6 text-[14px] font-bold text-txt-primary transition-[background-color,transform] duration-150 hover:bg-white/[0.12] active:scale-[0.97]"
          >
            {t('plans.funding.ctaDonate')}
          </button>
        </div>
      </div>
    </section>
  )
}

/** Les quatre dépenses côte à côte, à la largeur de leur montant. */
function Segments({ tone }: { tone: 'track' | 'fill' }) {
  return (
    <div className="absolute inset-0 flex gap-[3px]">
      {YEARLY_EXPENSES.map((e) => (
        <span
          key={e.id}
          className="h-full rounded-full"
          style={{ flexGrow: e.eur, flexBasis: 0, background: tone === 'track' ? 'rgb(255 255 255 / 0.07)' : e.color }}
        />
      ))}
    </div>
  )
}

function CoverBadge({ part }: { part: number }) {
  const t = useT()
  if (part >= 1) {
    return (
      <span className="flex shrink-0 items-center gap-1 text-[11.5px] font-bold text-[rgb(134,239,172)]">
        <svg viewBox="0 0 16 16" className="h-3 w-3" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round">
          <path d="M3.5 8.5l3 3 6-7" />
        </svg>
        {t('plans.funding.covered')}
      </span>
    )
  }
  if (part > 0) {
    return <span className="shrink-0 text-[11.5px] font-bold tabular-nums text-[#fbbf24]">{Math.floor(part * 100)} %</span>
  }
  return <span className="shrink-0 text-[11.5px] font-semibold text-txt-muted">{t('plans.funding.waiting')}</span>
}

/** Le montant qui monte jusqu'à sa valeur à l'ouverture de l'écran (rare :
 *  on peut se permettre l'effet). Immédiat quand les animations sont réduites. */
function useCountUp(target: number, ms = 1200): number {
  const [value, setValue] = useState(0)
  useEffect(() => {
    const reduced =
      document.documentElement.dataset.motion === 'reduced' || window.matchMedia('(prefers-reduced-motion: reduce)').matches
    if (reduced || target <= 0) {
      setValue(target)
      return
    }
    let raf = 0
    const start = performance.now() + 150
    const tick = (now: number) => {
      const p = Math.min(1, Math.max(0, (now - start) / ms))
      setValue(target * (1 - Math.pow(1 - p, 4)))
      if (p < 1) raf = requestAnimationFrame(tick)
    }
    raf = requestAnimationFrame(tick)
    return () => cancelAnimationFrame(raf)
  }, [target, ms])
  return value
}
