import type { CSSProperties } from 'react'
import { SUPPORT_IMAGES } from './supportImages'
import { Words } from './fx'
import { useT } from '@/i18n'

/**
 * « Ce que l'association prépare », sur l'écran Soutenir (`support.css`).
 * Sans cartes : les tournois organisés bénévolement en grand, leurs images
 * qui se dévoilent de bas en haut en cascade, puis deux colonnes séparées
 * par un filet (prochains services cloud, vote à l'assemblée générale
 * annuelle). Une image absente (`supportImages.ts`) laisse un fond dessiné.
 */
export function FutureSection({ compact }: { compact: boolean }) {
  const t = useT()
  return (
    <section className={`flex flex-col ${compact ? 'gap-7' : 'gap-10'}`}>
      <div className="flex flex-col gap-4">
        <span className="da-kicker" data-reveal>{t('plans.future.kicker')}</span>
        <Words text={t('plans.future.title')} className={`da-display text-white ${compact ? 'text-[28px]' : 'text-[42px]'}`} />
      </div>

      {/* ── Les tournois ── */}
      <div className="relative isolate flex flex-col gap-6">
        <div aria-hidden className="da-orb da-orb-a -left-20 top-0 -z-10 h-80 w-96 bg-[rgb(var(--accent)/0.16)]" />
        <div className="flex flex-col gap-3" data-reveal>
          <span className="flex flex-wrap items-center gap-3">
            <h3 className={`da-display text-white ${compact ? 'text-[20px]' : 'text-[26px]'}`}>{t('plans.future.tournamentsTitle')}</h3>
            <span className="da-mono rounded-full bg-[rgb(var(--accent)/0.16)] px-3 py-1 text-[11px] font-medium uppercase text-[rgb(var(--accent-text))]">
              {t('plans.future.soon')}
            </span>
          </span>
          <p className="max-w-2xl text-[14.5px] leading-relaxed text-txt-secondary">{t('plans.future.tournamentsText')}</p>
        </div>
        <div className={`grid gap-4 ${compact ? 'grid-cols-1' : 'grid-cols-3'}`}>
          {SUPPORT_IMAGES.tournaments.map((src, i) => (
            <TournamentShot key={i} src={src} index={i} />
          ))}
        </div>
      </div>

      {/* ── Le reste : deux colonnes, un filet entre elles ── */}
      <div className={`grid ${compact ? 'grid-cols-1 gap-7' : 'grid-cols-2'}`}>
        <FutureItem index={0} title={t('plans.future.servicesTitle')} text={t('plans.future.servicesText')} icon={<CloudIcon />} first compact={compact} />
        <FutureItem index={1} title={t('plans.future.voteTitle')} text={t('plans.future.voteText')} icon={<VoteIcon />} compact={compact} />
      </div>
    </section>
  )
}

/** Une image de tournoi : elle se dévoile de bas en haut, en cascade, et grossit au survol. */
function TournamentShot({ src, index }: { src: string | null; index: number }) {
  return (
    <div
      data-reveal="wipe"
      style={{ '--d': `${150 + index * 140}ms` } as CSSProperties}
      className="group relative aspect-video overflow-hidden rounded-2xl bg-bg-card shadow-[0_20px_50px_-24px_rgb(var(--accent)/0.6)]"
    >
      {src ? (
        <img
          src={src}
          alt=""
          draggable={false}
          loading="lazy"
          decoding="async"
          className="h-full w-full object-cover transition-transform duration-700 ease-[cubic-bezier(.23,1,.32,1)] [@media(hover:hover)]:group-hover:scale-105"
        />
      ) : (
        // Fond d'attente : un quadrillage et deux épées croisées, assez
        // sobres pour ne pas passer pour une vraie image.
        <div className="flex h-full w-full items-center justify-center bg-[radial-gradient(ellipse_at_30%_20%,rgb(var(--accent)/0.3),transparent_65%)]">
          <div aria-hidden className="bg-grid absolute inset-0" />
          <svg viewBox="0 0 48 48" className="relative h-10 w-10 text-white/25" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round">
            <path d="M10 10l20 20M30 30l-3 6M30 30l6-3M33 33l5 5" />
            <path d="M38 10L18 30M18 30l3 6M18 30l-6-3M15 33l-5 5" />
          </svg>
        </div>
      )}
      <div aria-hidden className="pointer-events-none absolute inset-0 rounded-2xl ring-1 ring-inset ring-white/[0.08]" />
    </div>
  )
}

function FutureItem({ title, text, icon, index, first = false, compact }: {
  title: string
  text: string
  icon: React.ReactNode
  index: number
  first?: boolean
  compact: boolean
}) {
  return (
    <div
      data-reveal
      style={{ '--d': `${index * 140}ms` } as CSSProperties}
      className={`group flex items-start gap-5 ${compact ? '' : first ? 'pr-10' : 'border-l border-white/[0.08] pl-10'}`}
    >
      <span className="da-tile h-12 w-12">{icon}</span>
      <span className="flex flex-col gap-1.5">
        <span className="da-display text-[17px] text-white">{title}</span>
        <span className="text-[13.5px] leading-relaxed text-txt-secondary">{text}</span>
      </span>
    </div>
  )
}

function CloudIcon() {
  return (
    <svg viewBox="0 0 24 24" className="h-6 w-6" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round">
      <path d="M7 18h10a4 4 0 0 0 .6-7.95A6 6 0 0 0 6.1 9.5 4.25 4.25 0 0 0 7 18z" />
    </svg>
  )
}

/** Une urne : le vote des membres à l'assemblée générale. */
function VoteIcon() {
  return (
    <svg viewBox="0 0 24 24" className="h-6 w-6" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round">
      <path d="M4 13h16v7H4z" />
      <path d="M8 13V4h8v9" />
      <path d="M10 8.5l1.5 1.5 3-3.5" />
    </svg>
  )
}
