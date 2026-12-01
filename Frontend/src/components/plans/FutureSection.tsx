import { SUPPORT_IMAGES } from './supportImages'
import { useT } from '@/i18n'

/**
 * « Ce que l'association prépare », sur l'écran Soutenir : les tournois
 * organisés bénévolement, en grand avec leurs images, puis deux cartes plus
 * courtes : les prochains services cloud et le vote des membres à
 * l'assemblée générale annuelle. Une image absente (`supportImages.ts`) laisse un fond dessiné.
 */
export function FutureSection({ compact }: { compact: boolean }) {
  const t = useT()
  return (
    <section className="flex flex-col gap-4">
      <div className="flex flex-col gap-1.5">
        <span className="text-[11px] font-bold uppercase tracking-[0.16em] text-accent-text">{t('plans.future.kicker')}</span>
        <h2 className={`font-black tracking-[-0.02em] text-txt-primary ${compact ? 'text-[22px]' : 'text-[27px]'}`}>{t('plans.future.title')}</h2>
      </div>

      {/* ── Les tournois ── */}
      <div className="support-card relative isolate overflow-hidden rounded-3xl border border-line bg-surface-2">
        <div aria-hidden className="pointer-events-none absolute -bottom-32 left-1/3 -z-10 h-72 w-96 rounded-full bg-[rgb(var(--accent)/0.14)] blur-[90px]" />
        <div className={`flex flex-col ${compact ? 'gap-4 p-5' : 'gap-6 p-8'}`}>
          <div className="flex flex-col gap-2">
            <span className="flex items-center gap-2">
              <h3 className={`font-black tracking-[-0.01em] text-txt-primary ${compact ? 'text-[18px]' : 'text-[21px]'}`}>{t('plans.future.tournamentsTitle')}</h3>
              <span className="rounded-full bg-[rgb(var(--accent)/0.16)] px-2.5 py-0.5 text-[11px] font-bold uppercase tracking-[0.08em] text-accent-text">
                {t('plans.future.soon')}
              </span>
            </span>
            <p className="max-w-2xl text-[13.5px] leading-relaxed text-txt-secondary">{t('plans.future.tournamentsText')}</p>
          </div>
          <div className={`grid gap-3 ${compact ? 'grid-cols-1' : 'grid-cols-3'}`}>
            {SUPPORT_IMAGES.tournaments.map((src, i) => (
              <TournamentShot key={i} src={src} index={i} />
            ))}
          </div>
        </div>
      </div>

      {/* ── Le reste ── */}
      <div className={`grid gap-3 ${compact ? 'grid-cols-1' : 'grid-cols-2'}`}>
        <FutureCard title={t('plans.future.servicesTitle')} text={t('plans.future.servicesText')} icon={<CloudIcon />} />
        <FutureCard title={t('plans.future.voteTitle')} text={t('plans.future.voteText')} icon={<VoteIcon />} />
      </div>
    </section>
  )
}

function TournamentShot({ src, index }: { src: string | null; index: number }) {
  return (
    <div
      className="rise-in relative aspect-video overflow-hidden rounded-2xl border border-line-soft bg-black/30"
      style={{ '--rise-delay': `${index * 70}ms` } as React.CSSProperties}
    >
      {src ? (
        <img src={src} alt="" draggable={false} loading="lazy" decoding="async" className="h-full w-full object-cover" />
      ) : (
        // Fond d'attente : un quadrillage et deux épées croisées, assez
        // sobres pour ne pas passer pour une vraie image.
        <div className="flex h-full w-full items-center justify-center bg-[radial-gradient(ellipse_at_30%_20%,rgb(var(--accent)/0.22),transparent_60%)]">
          <div aria-hidden className="bg-grid absolute inset-0" />
          <svg viewBox="0 0 48 48" className="relative h-10 w-10 text-white/25" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round">
            <path d="M10 10l20 20M30 30l-3 6M30 30l6-3M33 33l5 5" />
            <path d="M38 10L18 30M18 30l3 6M18 30l-6-3M15 33l-5 5" />
          </svg>
        </div>
      )}
    </div>
  )
}

function FutureCard({ title, text, icon }: { title: string; text: string; icon: React.ReactNode }) {
  return (
    <div className="flex items-start gap-4 rounded-2xl border border-line bg-surface-2 p-5">
      <span className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-[rgb(var(--accent)/0.14)] text-accent-text">{icon}</span>
      <span className="flex flex-col gap-1">
        <span className="text-[14px] font-bold text-txt-primary">{title}</span>
        <span className="text-[12.5px] leading-relaxed text-txt-secondary">{text}</span>
      </span>
    </div>
  )
}

function CloudIcon() {
  return (
    <svg viewBox="0 0 24 24" className="h-5 w-5" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round">
      <path d="M7 18h10a4 4 0 0 0 .6-7.95A6 6 0 0 0 6.1 9.5 4.25 4.25 0 0 0 7 18z" />
    </svg>
  )
}

/** Une urne : le vote des membres à l'assemblée générale. */
function VoteIcon() {
  return (
    <svg viewBox="0 0 24 24" className="h-5 w-5" fill="none" stroke="currentColor" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round">
      <path d="M4 13h16v7H4z" />
      <path d="M8 13V4h8v9" />
      <path d="M10 8.5l1.5 1.5 3-3.5" />
    </svg>
  )
}
