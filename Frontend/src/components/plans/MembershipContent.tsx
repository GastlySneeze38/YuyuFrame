import { useRef, useState, type CSSProperties } from 'react'
import { useNavigate } from 'react-router-dom'
import { useStorePick } from '@/stores/useStore'
import { openExternal } from '@/lib/openExternal'
import { api } from '@/api/client'
import {
  DONATION_PRESETS, DONATION_MAX, DONATION_MIN, MEMBERSHIP_MONTH_EUR, MEMBERSHIP_YEAR_EUR, MONTHS,
  SERVICE_MONTH_EUR, donationUrl, euros, formulaOf, priceOf, validDonation,
} from '@/data/membership'
import { useMembership } from './useMembership'
import { MembershipCheckout } from './MembershipCheckout'
import { Arrow, FundingGoal } from './FundingGoal'
import { SyncShowcase } from './SyncShowcase'
import { FutureSection } from './FutureSection'
import { Words } from './fx'
import { useReveal } from './useReveal'
import { useT } from '@/i18n'
import './support.css'

/**
 * L'écran « Soutenir YuyuFrame » (route `/plans`), le même sur PC
 * (`pages/Plans.tsx`) et sur téléphone (`mobile/MobilePlans.tsx`), qui n'y
 * ajoutent que leur en-tête.
 *
 * Dans cet ordre : l'objectif de l'année (ce que coûte YuyuFrame, ce qui est
 * collecté, avec les deux gestes possibles), la synchronisation cloud, la
 * cotisation et le don, ce que l'association prépare (tournois), puis les
 * questions.
 *
 * Mise en page (2026-12-02, `support.css`, sous `.da`) : épurée comme le
 * launcher, sans cartes — des sections ouvertes, séparées par de l'air et
 * par des filets qui se tracent ; titres en Unbounded qui montent mot à
 * mot, blocs qui sortent d'un flou à leur entrée dans l'écran (`useReveal`).
 * Le décor (grille, halos) couvre toute la largeur de la zone qui défile,
 * pas seulement la colonne de contenu : sinon il s'arrêtait net sur ses bords.
 *
 * La cotisation et le don tiennent ensemble dans un écran, bouton compris :
 * c'est là qu'on agit, il ne faut pas avoir à chercher le bouton.
 *
 * Ce qui touche à l'engagement n'est jamais en petit : payer par mois,
 * c'est s'engager pour un an, et l'écran le dit en clair à côté du prix,
 * puis le fait cocher avant de payer.
 */
export function MembershipContent({ compact = false }: { compact?: boolean }) {
  const t = useT()
  const navigate = useNavigate()
  const { yuyuSignedIn, yuyuPlanExpiresAt, isMember, isPremium, language } = useStorePick(
    'yuyuSignedIn', 'yuyuPlanExpiresAt', 'isMember', 'isPremium', 'language', 'yuyuPlan',
  )
  const m = useMembership()
  const eur = (v: number) => euros(v, language)
  const price = priceOf(m.services)
  const member = isMember()
  const until = yuyuPlanExpiresAt
    ? new Date(yuyuPlanExpiresAt * 1000).toLocaleDateString(language, { day: 'numeric', month: 'long', year: 'numeric' })
    : null

  const rootRef = useRef<HTMLDivElement>(null)
  useReveal(rootRef)
  const actRef = useRef<HTMLDivElement>(null)
  // Les deux gestes du haut mènent au bloc cotisation + don, centré : il
  // tient dans l'écran, on voit les deux colonnes et leurs boutons.
  const goToAct = () => actRef.current?.scrollIntoView({ behavior: 'smooth', block: 'center' })
  const syncIncluded = member && isPremium()

  const status = yuyuSignedIn ? (
    <span className="flex w-fit items-center gap-2 rounded-full bg-white/[0.05] px-3 py-1.5 text-[12px] font-semibold text-white">
      <span className={`h-2 w-2 rounded-full ${member ? 'bg-[rgb(134,239,172)] shadow-[0_0_10px_rgb(134,239,172)]' : 'bg-white/30'}`} />
      {member ? (until ? t('plans.statusMember', { date: until }) : t('plans.statusMemberNoEnd')) : t('plans.statusFree')}
      {syncIncluded && <span className="text-txt-secondary">· {t('plans.statusSync')}</span>}
    </span>
  ) : null

  const rule = <div aria-hidden className="da-rule" data-reveal="rule" />

  return (
    <div ref={rootRef} className="da relative isolate w-full overflow-x-clip">
      {/* ── Le décor, sur toute la largeur de la zone qui défile ── */}
      <div aria-hidden className="pointer-events-none absolute inset-0 -z-10 overflow-hidden">
        <div className="bg-grid absolute inset-x-0 top-0 h-[900px]" />
        <div className="da-orb da-orb-a left-[4%] top-[-80px] h-96 w-96 bg-[rgb(var(--accent)/0.26)]" />
        <div className="da-orb da-orb-b right-[2%] top-[260px] h-80 w-80 bg-[rgb(236_72_153/0.13)]" />
        <div className="da-orb da-orb-a right-[6%] top-[1150px] h-96 w-96 bg-[rgb(var(--accent)/0.16)]" />
        <div className="da-orb da-orb-b left-[2%] top-[2100px] h-96 w-96 bg-[rgb(var(--accent)/0.14)]" />
      </div>

      <div className={`mx-auto flex w-full max-w-5xl flex-col ${compact ? 'gap-12 px-5 pb-16 pt-5' : 'gap-20 px-10 pb-24 pt-10'}`}>
        {/* ── L'objectif de l'année : la première chose qu'on voit ── */}
        <FundingGoal compact={compact} status={status} onJoin={goToAct} onDonate={goToAct} />

        {rule}

        {/* ── Le service cloud ── */}
        <SyncShowcase
          compact={compact}
          included={syncIncluded}
          onAdd={() => {
            if (!m.services.includes('sync')) m.toggleService('sync')
            goToAct()
          }}
        />

        {rule}

        {/* ── Cotisation et don : deux colonnes, un filet entre elles ── */}
        <div ref={actRef} className={`grid ${compact ? 'grid-cols-1 gap-14' : 'grid-cols-1 gap-12 lg:grid-cols-[1.25fr_1px_1fr] lg:gap-10'}`}>
          <section className="flex flex-col gap-5">
            <div className="flex flex-col gap-3">
              <span className="da-kicker" data-reveal>{t('plans.membership.kicker')}</span>
              <Words text={t('plans.membership.title')} className="da-display text-[28px] text-white" />
              <p className="text-[13.5px] leading-relaxed text-txt-secondary" data-reveal style={{ '--d': '150ms' } as CSSProperties}>{t('plans.membership.text')}</p>
            </div>

            {/* Payer en une fois ou par mois : les deux prix sont lisibles d'un coup d'œil. */}
            <div className="grid grid-cols-2 gap-3" role="radiogroup" data-reveal style={{ '--d': '220ms' } as CSSProperties}>
              {(['year', 'month'] as const).map((b) => {
                const on = m.billing === b
                return (
                  <button
                    key={b}
                    role="radio"
                    aria-checked={on}
                    onClick={() => m.chooseBilling(b)}
                    className="da-choice flex flex-col items-start gap-0.5 px-4 py-3 text-left"
                  >
                    <span className="da-mono text-[10.5px] font-medium uppercase text-txt-secondary">{b === 'year' ? t('plans.membership.yearly') : t('plans.membership.monthly')}</span>
                    <span className="da-display text-[19px] tabular-nums text-white">
                      {b === 'year'
                        ? t('plans.membership.yearlyPrice', { price: eur(price.year) })
                        : t('plans.membership.monthlyPrice', { price: eur(price.month) })}
                    </span>
                    {b === 'month' && <span className="da-mono text-[10px] font-medium uppercase text-[#fbbf24]">{t('plans.membership.monthlyBadge')}</span>}
                  </button>
                )
              })}
            </div>

            {/* ── Le service, sur une ligne ── */}
            <label
              className="da-choice flex cursor-pointer items-center gap-3 px-4 py-3"
              data-on={m.services.includes('sync')}
              data-reveal
              style={{ '--d': '280ms' } as CSSProperties}
              title={t('plans.services.text', { price: eur(SERVICE_MONTH_EUR) })}
            >
              <input type="checkbox" checked={m.services.includes('sync')} onChange={() => m.toggleService('sync')} className="h-4 w-4 flex-shrink-0 accent-[rgb(var(--accent))]" />
              <span className="flex min-w-0 flex-1 flex-col">
                <span className="text-[13.5px] font-bold text-white">{t('plans.services.syncTitle')}</span>
                <span className="truncate text-[12px] text-txt-secondary">{t('plans.services.syncText')}</span>
              </span>
              <span className="da-mono flex-shrink-0 text-[12px] font-medium tabular-nums text-[rgb(var(--accent-text))]">{t('plans.services.perMonth', { price: eur(SERVICE_MONTH_EUR) })}</span>
            </label>

            {/* L'engagement d'un an, en clair, juste au-dessus du bouton. */}
            {m.billing === 'month' && (
              <div className="flex flex-col gap-1.5 rounded-2xl border border-[rgba(251,191,36,0.45)] bg-[rgba(251,191,36,0.07)] px-4 py-3">
                <span className="text-[12.5px] leading-relaxed text-white">
                  <span className="da-mono mr-2 text-[11px] font-medium uppercase text-[#fbbf24]">{t('plans.membership.commitmentTitle')}</span>
                  {t('plans.membership.commitmentText', { month: eur(price.month), count: MONTHS, total: eur(price.year) })}
                </span>
                <label className="flex cursor-pointer items-start gap-2.5">
                  <input type="checkbox" checked={m.committed} onChange={(e) => m.setCommitted(e.target.checked)} className="mt-0.5 h-4 w-4 accent-[#fbbf24]" />
                  <span className="text-[12.5px] font-semibold text-white">
                    {t('plans.membership.commitmentCheck', { month: eur(price.month), count: MONTHS })}
                  </span>
                </label>
              </div>
            )}

            {/* ── Le total et le bouton, sur la même ligne ── */}
            <div className="flex flex-wrap items-center justify-between gap-x-5 gap-y-3 border-t border-white/[0.08] pt-5" data-reveal style={{ '--d': '340ms' } as CSSProperties}>
              <span className="flex min-w-0 flex-col gap-0.5">
                <span className="da-mono text-[10.5px] font-medium uppercase text-txt-secondary">{t('plans.total.label')}</span>
                <span className="da-display text-[17px] tabular-nums text-white">
                  {m.billing === 'year'
                    ? t('plans.total.year', { total: eur(price.year) })
                    : t('plans.total.month', { month: eur(price.month), count: MONTHS, total: eur(price.year) })}
                </span>
                {m.billing === 'year' && <span className="text-[11.5px] text-txt-muted">{t('plans.membership.yearNote')}</span>}
              </span>
              {yuyuSignedIn ? (
                <button onClick={m.openCheckout} disabled={!m.canPay} className="da-btn da-btn-accent flex-shrink-0">
                  {member ? t('plans.total.ctaRenew') : t('plans.total.cta')}
                  <Arrow />
                </button>
              ) : (
                <button onClick={() => navigate('/yuyu')} className="da-btn da-btn-accent flex-shrink-0">
                  {t('plans.loginToJoin')}
                  <Arrow />
                </button>
              )}
            </div>
            {member && until && <span className="-mt-2 text-[11.5px] text-txt-muted">{t('plans.total.already', { date: until })}</span>}
          </section>

          {/* Le filet vertical entre les deux colonnes. */}
          {!compact && <div aria-hidden className="hidden w-px bg-gradient-to-b from-[rgb(var(--accent)/0.5)] via-white/[0.08] to-transparent lg:block" />}

          <section className="flex flex-col">
            <DonationBlock />
          </section>
        </div>

        {rule}

        {/* ── Ce que l'association prépare ── */}
        <FutureSection compact={compact} />

        {rule}

        {/* ── Questions ── */}
        <section className="flex flex-col">
          <Words text={t('plans.faq.title')} className={`da-display pb-5 text-white ${compact ? 'text-[26px]' : 'text-[32px]'}`} />
          {(['why', 'commit', 'yearWhy', 'services', 'donate'] as const).map((k, i) => (
            <details
              key={k}
              className="group border-b border-white/[0.08] py-4"
              data-reveal
              style={{ '--d': `${i * 60}ms` } as CSSProperties}
            >
              <summary className="flex cursor-pointer list-none items-center justify-between gap-4 text-[14.5px] font-bold text-white transition-colors duration-150 hover:text-[rgb(var(--accent-text))]">
                {t(`plans.faq.${k}Q`, {
                  year: eur(MEMBERSHIP_YEAR_EUR), month: eur(MEMBERSHIP_MONTH_EUR), count: MONTHS,
                })}
                <span className="flex h-7 w-7 flex-shrink-0 items-center justify-center rounded-full bg-[rgb(var(--accent)/0.14)] text-[16px] leading-none text-[rgb(var(--accent-text))] transition-transform duration-300 ease-[cubic-bezier(.23,1,.32,1)] group-open:rotate-45">+</span>
              </summary>
              <p className="pt-3 text-[14px] leading-relaxed text-txt-secondary">
                {t(`plans.faq.${k}A`, { year: eur(MEMBERSHIP_YEAR_EUR), month: eur(MEMBERSHIP_MONTH_EUR), count: MONTHS })}
              </p>
            </details>
          ))}
        </section>
      </div>

      {m.checkoutOpen && (
        <MembershipCheckout
          formula={formulaOf(m.services)}
          billing={m.billing}
          price={price}
          state={m.state}
          error={m.error}
          refreshing={m.refreshing}
          onPay={m.pay}
          onRefresh={m.refresh}
          onClose={m.closeCheckout}
        />
      )}
    </div>
  )
}

/** Faire un don : un montant, une fois ou chaque mois, puis la page de
 *  paiement dans le navigateur. Rien n'est lié au compte. Le bouton suit
 *  directement les montants : il ne doit jamais être hors de l'écran. */
function DonationBlock() {
  const t = useT()
  const { language } = useStorePick('language')
  const [amount, setAmount] = useState<number>(DONATION_PRESETS[1])
  const [custom, setCustom] = useState('')
  const [monthly, setMonthly] = useState(false)
  const value = custom ? Number(custom) : amount
  const ok = validDonation(value)
  const eur = (v: number) => euros(v, language)

  const give = () => {
    if (!ok) return
    api.analytics.track('donation_started', { monthly })
    void openExternal(donationUrl(value, monthly))
  }

  return (
    <div className="flex flex-col gap-5">
      <div className="flex flex-col gap-3">
        <span className="da-kicker" data-reveal>{t('plans.donate.kicker')}</span>
        <Words text={t('plans.donate.title')} className="da-display text-[28px] text-white" />
        <p className="text-[13.5px] leading-relaxed text-txt-secondary" data-reveal style={{ '--d': '150ms' } as CSSProperties}>{t('plans.donate.text')}</p>
      </div>

      <div className="grid grid-cols-2 gap-1 rounded-2xl bg-white/[0.04] p-1" data-reveal style={{ '--d': '220ms' } as CSSProperties}>
        {[false, true].map((mo) => (
          <button
            key={String(mo)}
            onClick={() => setMonthly(mo)}
            aria-pressed={monthly === mo}
            className={`h-9 rounded-xl text-[13px] font-bold transition-[background-color,color] duration-150 ${monthly === mo ? 'bg-[rgb(var(--accent)/0.2)] text-white' : 'text-txt-secondary hover:text-white'}`}
          >
            {mo ? t('plans.donate.monthly') : t('plans.donate.once')}
          </button>
        ))}
      </div>

      <div className="grid grid-cols-4 gap-2.5">
        {DONATION_PRESETS.map((a, i) => {
          const on = !custom && amount === a
          return (
            <button
              key={a}
              onClick={() => { setAmount(a); setCustom('') }}
              aria-pressed={on}
              data-reveal="pop"
              style={{ '--d': `${280 + i * 60}ms` } as CSSProperties}
              className="da-choice da-display h-12 text-[16px] tabular-nums text-white"
            >
              {eur(a)}€
            </button>
          )
        })}
      </div>
      <label className="flex items-center gap-3" data-reveal style={{ '--d': '360ms' } as CSSProperties}>
        <span className="da-mono shrink-0 text-[10.5px] font-medium uppercase text-txt-secondary">{t('plans.donate.custom')}</span>
        <input
          inputMode="numeric"
          value={custom}
          onChange={(e) => setCustom(e.target.value.replace(/[^0-9]/g, '').slice(0, 3))}
          placeholder={`${DONATION_MIN}–${DONATION_MAX}`}
          className="da-display h-11 w-full min-w-0 rounded-xl border border-white/10 bg-white/[0.02] px-4 text-[15px] tabular-nums text-white outline-none transition-[border-color,box-shadow] duration-150 placeholder:text-white/25 focus:border-[rgb(var(--accent)/0.8)] focus:shadow-[0_0_0_3px_rgb(var(--accent)/0.15)]"
        />
        <span className="da-display shrink-0 text-[15px] text-white">€</span>
      </label>
      {custom && !ok && <span className="-mt-2 text-[12px] text-[#fca5a5]">{t('plans.donate.invalid', { min: DONATION_MIN, max: DONATION_MAX })}</span>}
      {monthly && <span className="-mt-2 text-[12px] text-txt-secondary">{t('plans.donate.monthlyNote')}</span>}

      <div className="flex flex-col gap-2.5 border-t border-white/[0.08] pt-5" data-reveal style={{ '--d': '420ms' } as CSSProperties}>
        <button onClick={give} disabled={!ok} className="da-btn w-full">
          {monthly ? t('plans.donate.ctaMonthly', { amount: eur(ok ? value : 0) }) : t('plans.donate.cta', { amount: eur(ok ? value : 0) })}
          <Arrow />
        </button>
        <span className="text-center text-[11.5px] text-txt-muted">{t('plans.donate.noAccount')}</span>
      </div>
    </div>
  )
}
