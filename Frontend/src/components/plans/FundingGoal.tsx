import { useEffect, useRef, useState, type CSSProperties, type ReactNode, type RefObject } from 'react'
import { useFleet } from '@/stores/useFleet'
import { useStorePick } from '@/stores/useStore'
import { useDemo } from '@/stores/useDevFlags'
import { TOOLS_MONTH_EUR, YEARLY_EXPENSES, YEARLY_GOAL_EUR, coverage, euros } from '@/data/membership'
import { useT } from '@/i18n'
import { Words, useSpotlight } from './fx'

/**
 * La cagnotte de l'année, en tête de l'écran « Soutenir » (`support.css`).
 * Une section ouverte, sans cadre : le titre qui monte mot à mot, la somme
 * collectée qui défile jusqu'à sa valeur, une barre lumineuse qui se
 * remplit, puis les quatre dépenses en colonnes séparées par des filets, et
 * les deux gestes. Un halo de l'accent suit la souris.
 *
 * La barre se remplit dépense après dépense (serveur, domaine, Apple,
 * outils). Le montant collecté vient du serveur ; sans lui (serveur d'avant,
 * hors ligne sans cache), l'objectif et son détail restent affichés, sans
 * barre pleine.
 */
export function FundingGoal({
  compact,
  status,
  onJoin,
  onDonate,
}: {
  compact: boolean
  status: ReactNode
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
  const numberRef = useRef<HTMLDivElement>(null)
  const shown = useCountUp(raised ?? 0, numberRef)
  const left = Math.max(0, YEARLY_GOAL_EUR - (raised ?? 0))
  const eur = (v: number) => euros(v, language)
  const { container, spot } = useSpotlight()

  return (
    <section ref={container} className={`da-spot relative isolate ${compact ? 'pt-2' : 'pt-4'}`}>
      {/* Le halo qui suit la souris. La grille et les halos flottants sont
          posés par MembershipContent, sur toute la largeur de la page. */}
      <div ref={spot} aria-hidden className="da-spotlight -z-10" />

      <div className={`flex flex-col ${compact ? 'gap-7' : 'gap-10'}`}>
        <div className="flex flex-col gap-5">
          <div className="flex flex-wrap items-center justify-between gap-3" data-reveal>
            <span className="da-kicker">{t('plans.funding.kicker', { year })}</span>
            {status}
          </div>
          <Words
            as="h1"
            text={t('plans.funding.title', { goal: eur(YEARLY_GOAL_EUR) })}
            className={`da-display max-w-4xl text-white ${compact ? 'text-[30px]' : 'text-[52px]'}`}
          />
          <p className="max-w-2xl text-[15px] leading-relaxed text-txt-secondary" data-reveal style={{ '--d': '250ms' } as CSSProperties}>
            {t('plans.funding.text')}
          </p>
        </div>

        {/* ── Le chiffre et la barre ── */}
        <div ref={numberRef} className="flex flex-col gap-5" data-reveal style={{ '--d': '380ms' } as CSSProperties}>
          <div className="flex flex-wrap items-end justify-between gap-x-6 gap-y-2">
            {raised != null ? (
              <div className="flex items-baseline gap-3">
                <span className={`da-display tabular-nums leading-none text-white drop-shadow-[0_0_30px_rgb(var(--accent)/0.45)] ${compact ? 'text-[56px]' : 'text-[96px]'}`}>
                  {eur(Math.round(shown))}
                  <span className="da-accent-text">€</span>
                </span>
                <span className="da-mono text-[12px] uppercase text-txt-secondary">{t('plans.funding.of', { goal: eur(YEARLY_GOAL_EUR) })}</span>
              </div>
            ) : (
              <span className="da-mono text-[13px] uppercase text-txt-secondary">{t('plans.funding.unknown', { goal: eur(YEARLY_GOAL_EUR) })}</span>
            )}
            {raised != null && (
              <span className={`da-mono text-[12.5px] font-medium uppercase ${left > 0 ? 'text-[#fbbf24]' : 'text-[rgb(134,239,172)]'}`}>
                {left > 0 ? t('plans.funding.left', { left: eur(Math.ceil(left)) }) : t('plans.funding.reached')}
              </span>
            )}
          </div>

          <div className="da-bar" role="progressbar" aria-valuemin={0} aria-valuemax={YEARLY_GOAL_EUR} aria-valuenow={Math.round(raised ?? 0)}>
            {ratio > 0 && (
              <div className="da-bar-fill" style={{ clipPath: `inset(0 ${(1 - ratio) * 100}% 0 0 round 9999px)` }}>
                <div className="da-bar-sheen" />
              </div>
            )}
          </div>
        </div>

        {/* ── Le détail des dépenses : des colonnes, pas des cartes ── */}
        <ul className={`grid ${compact ? 'grid-cols-2 gap-x-5 gap-y-6' : 'grid-cols-4'}`}>
          {YEARLY_EXPENSES.map((e, i) => {
            const part = covered[e.id]
            return (
              <li
                key={e.id}
                data-reveal
                style={{ '--d': `${480 + i * 90}ms`, '--sd': `${1500 + i * 160}ms` } as CSSProperties}
                className={`flex flex-col gap-2 ${compact ? '' : `px-6 ${i === 0 ? 'pl-0' : 'border-l border-white/[0.08]'}`}`}
              >
                <span className="flex items-start gap-2">
                  <span className="mt-[5px] h-2 w-2 flex-shrink-0 rounded-full" style={{ background: e.color, boxShadow: `0 0 12px ${e.color}` }} />
                  <span className="da-mono text-[11px] font-medium uppercase leading-snug text-txt-secondary">{t(`plans.funding.items.${e.id}.label`)}</span>
                </span>
                <span className="da-display text-[26px] tabular-nums leading-none text-white">{eur(e.eur)} €</span>
                <span className="text-[12px] leading-snug text-txt-muted">{t(`plans.funding.items.${e.id}.text`, { month: eur(TOOLS_MONTH_EUR) })}</span>
                {raised != null && <CoverBadge part={part} />}
              </li>
            )
          })}
        </ul>

        {/* ── Les deux gestes ── */}
        <div className={`flex gap-3 ${compact ? 'flex-col' : 'flex-row'}`} data-reveal="pop" style={{ '--d': '700ms' } as CSSProperties}>
          <button onClick={onJoin} className="da-btn da-btn-accent">
            {t('plans.funding.ctaJoin')}
            <Arrow />
          </button>
          <button onClick={onDonate} className="da-btn">
            {t('plans.funding.ctaDonate')}
            <Arrow />
          </button>
        </div>
      </div>
    </section>
  )
}

export function Arrow() {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2.2} strokeLinecap="round" strokeLinejoin="round" className="da-arrow h-4 w-4">
      <path d="M5 12h14M13 6l6 6-6 6" />
    </svg>
  )
}

/** Couvert : une coche qui se trace ; en partie : le pourcentage ; sinon, en attente. */
function CoverBadge({ part }: { part: number }) {
  const t = useT()
  if (part >= 1) {
    return (
      <span className="da-badge-pop flex w-fit items-center gap-1.5 rounded-full bg-[rgba(134,239,172,0.12)] px-2.5 py-1 text-[11.5px] font-bold text-[rgb(134,239,172)]">
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={3} strokeLinecap="round" strokeLinejoin="round" className="da-check h-3.5 w-3.5">
          <path d="M5 12.5l4.5 4.5L19 7" />
        </svg>
        {t('plans.funding.covered')}
      </span>
    )
  }
  if (part > 0) {
    return (
      <span className="flex w-fit items-center gap-2">
        <span className="h-1 w-16 overflow-hidden rounded-full bg-white/10">
          <span className="block h-full rounded-full bg-[#fbbf24]" style={{ width: `${part * 100}%` }} />
        </span>
        <span className="da-mono text-[11.5px] font-medium tabular-nums text-[#fbbf24]">{Math.floor(part * 100)} %</span>
      </span>
    )
  }
  return <span className="da-mono text-[11px] uppercase text-txt-muted">{t('plans.funding.waiting')}</span>
}

/**
 * Le montant qui monte jusqu'à sa valeur quand le chiffre entre dans
 * l'écran (rare : on peut se permettre l'effet). Immédiat quand les
 * animations sont réduites.
 */
function useCountUp(target: number, anchor: RefObject<HTMLElement | null>, ms = 1800): number {
  const [value, setValue] = useState(0)
  useEffect(() => {
    const reduced =
      document.documentElement.dataset.motion === 'reduced' || window.matchMedia('(prefers-reduced-motion: reduce)').matches
    if (reduced || target <= 0) {
      setValue(target)
      return
    }
    let raf = 0
    const run = () => {
      const start = performance.now() + 350
      const tick = (now: number) => {
        const p = Math.min(1, Math.max(0, (now - start) / ms))
        setValue(target * (1 - Math.pow(1 - p, 4)))
        if (p < 1) raf = requestAnimationFrame(tick)
      }
      raf = requestAnimationFrame(tick)
    }
    const el = anchor.current
    if (!el || typeof IntersectionObserver === 'undefined') {
      run()
      return () => cancelAnimationFrame(raf)
    }
    const io = new IntersectionObserver((entries) => {
      if (entries.some((e) => e.isIntersecting)) {
        io.disconnect()
        run()
      }
    }, { threshold: 0.3 })
    io.observe(el)
    return () => {
      io.disconnect()
      cancelAnimationFrame(raf)
    }
  }, [target, ms, anchor])
  return value
}
