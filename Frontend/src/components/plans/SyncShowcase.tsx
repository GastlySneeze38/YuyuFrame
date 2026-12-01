import type { ReactNode } from 'react'
import { useStorePick } from '@/stores/useStore'
import { SERVICE_MONTH_EUR, euros } from '@/data/membership'
import { SUPPORT_IMAGES } from './supportImages'
import { useT } from '@/i18n'

/**
 * La vitrine du service « Synchronisation cloud » sur l'écran Soutenir.
 *
 * Elle raconte surtout le sens le plus utilisé : on règle une instance du PC
 * depuis son téléphone, et en rentrant on clique sur Jouer, la nouvelle
 * configuration est déjà là. Le sens inverse n'a qu'une ligne et une voie plus
 * discrète.
 *
 * L'animation est une seule boucle CSS (`--sync-cycle`, index.css § Écran
 * Soutenir) partagée par toutes les pièces : le réglage bouge sur le téléphone,
 * part vers le PC, y arrive, puis le bouton Jouer s'allume, pendant que
 * l'étape correspondante s'éclaire à gauche. Tant que les captures
 * (`supportImages.ts`) n'existent pas, les deux écrans sont dessinés.
 */
export function SyncShowcase({
  compact,
  included,
  onAdd,
}: {
  compact: boolean
  included: boolean
  onAdd: () => void
}) {
  const t = useT()
  const { language } = useStorePick('language')
  const price = euros(SERVICE_MONTH_EUR, language)

  return (
    <section className="support-card relative isolate overflow-hidden rounded-3xl border border-line bg-surface-2">
      <div aria-hidden className="pointer-events-none absolute -right-24 -top-24 -z-10 h-72 w-72 rounded-full bg-[rgb(var(--accent)/0.16)] blur-[90px]" />
      <div className={`grid ${compact ? 'grid-cols-1 gap-6 p-5' : 'grid-cols-[1fr_1.3fr] items-center gap-8 p-8'}`}>
        {/* ── Le texte et les trois étapes ── */}
        <div className="flex flex-col gap-5">
          <div className="flex flex-col gap-2">
            <span className="text-[11px] font-bold uppercase tracking-[0.16em] text-accent-text">{t('plans.sync.kicker')}</span>
            <h2 className={`font-black leading-[1.1] tracking-[-0.02em] text-txt-primary ${compact ? 'text-[22px]' : 'text-[27px]'}`}>
              {t('plans.sync.title')}
            </h2>
            <p className="text-[13.5px] leading-relaxed text-txt-secondary">{t('plans.sync.text')}</p>
          </div>

          <ol className="flex flex-col gap-1">
            {([1, 2, 3] as const).map((n) => (
              <li key={n} className={`sync-step sync-step-${n} flex items-start gap-3 rounded-xl px-3 py-2.5`}>
                <span className="sync-step-dot mt-0.5 flex h-6 w-6 shrink-0 items-center justify-center rounded-full text-[12px] font-black tabular-nums">
                  {n}
                </span>
                <span className="flex flex-col gap-0.5">
                  <span className="text-[13.5px] font-bold text-txt-primary">{t(`plans.sync.step${n}Title`)}</span>
                  <span className="text-[12.5px] leading-relaxed text-txt-secondary">{t(`plans.sync.step${n}`)}</span>
                </span>
              </li>
            ))}
          </ol>

          <p className="flex items-start gap-2.5 text-[12.5px] leading-relaxed text-txt-secondary">
            <svg viewBox="0 0 20 20" className="mt-0.5 h-4 w-4 shrink-0 text-txt-muted" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round">
              <path d="M4 7h11l-3-3M16 13H5l3 3" />
            </svg>
            {t('plans.sync.reverse')}
          </p>

          <div className="flex flex-wrap items-center gap-x-4 gap-y-2 border-t border-white/[0.07] pt-4">
            <span className="text-[13px] font-bold tabular-nums text-txt-primary">{t('plans.sync.price', { price })}</span>
            {included ? (
              <span className="flex items-center gap-1.5 text-[12.5px] font-semibold text-[rgb(134,239,172)]">
                <svg viewBox="0 0 16 16" className="h-3.5 w-3.5" fill="none" stroke="currentColor" strokeWidth="2.4" strokeLinecap="round" strokeLinejoin="round">
                  <path d="M3.5 8.5l3 3 6-7" />
                </svg>
                {t('plans.sync.included')}
              </span>
            ) : (
              <button
                onClick={onAdd}
                className="h-9 rounded-lg bg-[rgb(var(--accent)/0.16)] px-4 text-[13px] font-bold text-accent-text transition-[background-color,transform] duration-150 hover:bg-[rgb(var(--accent)/0.24)] active:scale-[0.97]"
              >
                {t('plans.sync.cta')}
              </button>
            )}
          </div>
        </div>

        {/* ── La scène : téléphone → PC (en tête sur téléphone, l'image
            d'abord, le texte ensuite) ── */}
        <div className={compact ? 'order-first' : ''}>
          <SyncStage compact={compact} />
        </div>
      </div>
    </section>
  )
}

function SyncStage({ compact }: { compact: boolean }) {
  const t = useT()
  return (
    <div className={`relative flex items-center rounded-2xl border border-line-soft bg-black/25 ${compact ? 'gap-2 px-3 py-6' : 'gap-3 px-5 py-10'}`}>
      <div aria-hidden className="bg-grid pointer-events-none absolute inset-0 rounded-2xl" />

      {/* Téléphone */}
      <div className="relative z-10 flex shrink-0 flex-col items-center gap-2">
        <div className={`relative overflow-hidden rounded-[20px] border-[3px] border-white/[0.14] bg-bg-secondary shadow-[0_18px_40px_-18px_rgb(0_0_0/0.8)] ${compact ? 'h-[140px] w-[66px]' : 'h-[206px] w-[96px]'}`}>
          <span className="absolute left-1/2 top-1.5 z-10 h-1.5 w-8 -translate-x-1/2 rounded-full bg-black/70" />
          {SUPPORT_IMAGES.syncPhone ? (
            <img src={SUPPORT_IMAGES.syncPhone} alt="" draggable={false} className="h-full w-full object-cover" />
          ) : (
            <MockScreen side="phone" />
          )}
        </div>
        <span className="text-[11px] font-bold uppercase tracking-[0.12em] text-txt-muted">{t('plans.sync.phone')}</span>
      </div>

      {/* Les deux voies : l'aller, franc, et le retour, discret. */}
      <div className="relative z-10 flex min-w-0 flex-1 flex-col gap-4" aria-hidden>
        <Lane strong />
        <Lane />
      </div>

      {/* PC */}
      <div className="relative z-10 flex shrink-0 flex-col items-center gap-2">
        <div className="flex flex-col items-center">
          <div className={`relative overflow-hidden rounded-lg border-[3px] border-white/[0.14] bg-bg-secondary shadow-[0_18px_40px_-18px_rgb(0_0_0/0.8)] ${compact ? 'h-[78px] w-[124px]' : 'h-[132px] w-[208px]'}`}>
            {SUPPORT_IMAGES.syncPc ? (
              <img src={SUPPORT_IMAGES.syncPc} alt="" draggable={false} className="h-full w-full object-cover" />
            ) : (
              <MockScreen side="pc" />
            )}
          </div>
          <span className={`bg-white/[0.12] ${compact ? 'h-3 w-5' : 'h-4 w-7'}`} />
          <span className={`rounded-full bg-white/[0.12] ${compact ? 'h-1 w-12' : 'h-1.5 w-20'}`} />
        </div>
        <span className="text-[11px] font-bold uppercase tracking-[0.12em] text-txt-muted">{t('plans.sync.pc')}</span>
      </div>
    </div>
  )
}

/** Une voie entre les deux appareils, avec un paquet qui la parcourt. */
function Lane({ strong = false }: { strong?: boolean }) {
  return (
    <div className={`relative ${strong ? 'h-[3px]' : 'h-px'}`}>
      <span className={`absolute inset-0 rounded-full ${strong ? 'bg-[rgb(var(--accent)/0.25)]' : 'bg-white/[0.08]'}`} />
      {strong ? (
        <>
          <span className="sync-packet absolute inset-y-0 left-0 w-full"><Packet size={10} /></span>
          <span className="sync-packet sync-packet-trail-1 absolute inset-y-0 left-0 w-full"><Packet size={6} faint /></span>
          <span className="sync-packet sync-packet-trail-2 absolute inset-y-0 left-0 w-full"><Packet size={4} faint /></span>
        </>
      ) : (
        <span className="sync-packet-back absolute inset-y-0 left-0 w-full"><Packet size={5} faint /></span>
      )}
    </div>
  )
}

function Packet({ size, faint = false }: { size: number; faint?: boolean }) {
  return (
    <span
      className={`absolute top-1/2 block -translate-x-1/2 -translate-y-1/2 rounded-full ${faint ? 'bg-[rgb(var(--accent-text)/0.6)]' : 'bg-[rgb(var(--accent-text))] shadow-[0_0_14px_3px_rgb(var(--accent)/0.7)]'}`}
      style={{ width: size, height: size }}
    />
  )
}

/**
 * Un écran du launcher dessiné en formes : l'icône de l'instance, son curseur
 * de mémoire et sa liste de mods. Le même réglage bouge sur le téléphone puis
 * arrive sur le PC (classes `sync-*-phone` / `sync-*-pc`).
 */
function MockScreen({ side }: { side: 'phone' | 'pc' }) {
  const phone = side === 'phone'
  return (
    <div className={`flex h-full w-full ${phone ? 'flex-col gap-2 px-2 pb-2 pt-5' : 'gap-2 p-2'}`}>
      {!phone && (
        <div className="flex w-[18%] flex-col gap-1.5 rounded bg-white/[0.04] p-1.5">
          {[0, 1, 2, 3].map((i) => <span key={i} className={`h-1.5 rounded-full ${i === 0 ? 'bg-[rgb(var(--accent)/0.7)]' : 'bg-white/[0.1]'}`} />)}
        </div>
      )}
      <div className="flex min-w-0 flex-1 flex-col gap-2">
        <div className="flex items-center gap-1.5">
          <span className="h-5 w-5 shrink-0 rounded-md bg-[rgb(var(--accent)/0.8)]" />
          <span className="flex flex-1 flex-col gap-1">
            <span className="h-1.5 w-3/4 rounded-full bg-white/[0.22]" />
            <span className="h-1 w-1/2 rounded-full bg-white/[0.1]" />
          </span>
        </div>
        <Bar label />
        <div className="relative h-1.5 overflow-hidden rounded-full bg-white/[0.08]">
          <span className={`sync-slider sync-slider-${side} absolute inset-0 origin-left rounded-full bg-[rgb(var(--accent))]`} />
        </div>
        <div className="flex flex-col gap-1">
          <ModRow />
          <ModRow />
          <div className={`sync-row sync-row-${side}`}>
            <ModRow fresh />
          </div>
        </div>
        {!phone && (
          <span className="sync-play relative mt-auto h-4 w-14 shrink-0 self-end rounded-md bg-[rgb(var(--accent))]" />
        )}
      </div>
    </div>
  )
}

function Bar({ label = false }: { label?: boolean }): ReactNode {
  return <span className={`h-1 rounded-full bg-white/[0.12] ${label ? 'w-1/3' : 'w-full'}`} />
}

function ModRow({ fresh = false }: { fresh?: boolean }) {
  return (
    <div className={`flex items-center gap-1 rounded px-1 py-0.5 ${fresh ? 'bg-[rgb(var(--accent)/0.18)]' : 'bg-white/[0.03]'}`}>
      <span className={`h-2.5 w-2.5 shrink-0 rounded-[3px] ${fresh ? 'bg-[rgb(var(--accent-text))]' : 'bg-white/[0.16]'}`} />
      <span className={`h-1 flex-1 rounded-full ${fresh ? 'bg-[rgb(var(--accent-text)/0.6)]' : 'bg-white/[0.1]'}`} />
    </div>
  )
}
