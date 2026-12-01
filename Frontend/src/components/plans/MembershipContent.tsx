import { useRef, useState } from 'react'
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
import { FundingGoal } from './FundingGoal'
import { SyncShowcase } from './SyncShowcase'
import { FutureSection } from './FutureSection'
import { useT } from '@/i18n'

/**
 * L'écran « Soutenir YuyuFrame » (route `/plans`), le même sur PC
 * (`pages/Plans.tsx`) et sur téléphone (`mobile/MobilePlans.tsx`), qui n'y
 * ajoutent que leur en-tête.
 *
 * Dans cet ordre : l'objectif de l'année (ce que coûte YuyuFrame, ce qui est
 * collecté, avec les deux gestes possibles), la synchronisation cloud, la
 * cotisation et le don, ce que l'association prépare (tournois), puis les
 * questions. Ce qui touche à l'engagement n'est jamais en petit :
 * payer par mois, c'est s'engager pour un an, et l'écran le dit en clair à
 * côté du prix, puis le fait cocher avant de payer.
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

  const membershipRef = useRef<HTMLElement>(null)
  const donateRef = useRef<HTMLDivElement>(null)
  const goTo = (el: HTMLElement | null) => el?.scrollIntoView({ behavior: 'smooth', block: 'start' })
  const syncIncluded = member && isPremium()

  const status = yuyuSignedIn ? (
    <span className="flex w-fit items-center gap-2 rounded-full bg-black/25 px-3 py-1.5 text-[12px] font-semibold text-txt-primary">
      <span className={`h-2 w-2 rounded-full ${member ? 'bg-[rgb(134,239,172)]' : 'bg-white/30'}`} />
      {member ? (until ? t('plans.statusMember', { date: until }) : t('plans.statusMemberNoEnd')) : t('plans.statusFree')}
      {syncIncluded && <span className="text-txt-secondary">· {t('plans.statusSync')}</span>}
    </span>
  ) : null

  return (
    <div className={`mx-auto flex w-full max-w-5xl flex-col ${compact ? 'gap-8 px-4 pb-12 pt-4' : 'gap-10 px-10 pb-16 pt-8'}`}>
      {/* ── L'objectif de l'année : la première chose qu'on voit ── */}
      <FundingGoal
        compact={compact}
        status={status}
        onJoin={() => goTo(membershipRef.current)}
        onDonate={() => goTo(donateRef.current)}
      />

      {/* ── Le service cloud ── */}
      <SyncShowcase
        compact={compact}
        included={syncIncluded}
        onAdd={() => {
          if (!m.services.includes('sync')) m.toggleService('sync')
          goTo(membershipRef.current)
        }}
      />

      <div className={`grid gap-6 ${compact ? 'grid-cols-1' : 'grid-cols-1 lg:grid-cols-[1.35fr_1fr]'}`}>
        {/* ── Cotisation et services ── */}
        <section ref={membershipRef} className="flex scroll-mt-4 flex-col gap-5 rounded-2xl border border-line bg-surface-2 p-6">
          <div className="flex flex-col gap-1.5">
            <span className="text-[11px] font-bold uppercase tracking-[0.16em] text-accent-text">{t('plans.membership.kicker')}</span>
            <h2 className="text-[20px] font-black tracking-[-0.01em] text-txt-primary">{t('plans.membership.title')}</h2>
            <p className="text-[13px] leading-relaxed text-txt-secondary">{t('plans.membership.text')}</p>
          </div>

          {/* Payer en une fois ou par mois : les deux prix sont lisibles d'un coup d'œil. */}
          <div className="grid grid-cols-2 gap-2" role="radiogroup">
            {(['year', 'month'] as const).map((b) => {
              const on = m.billing === b
              return (
                <button
                  key={b}
                  role="radio"
                  aria-checked={on}
                  onClick={() => m.chooseBilling(b)}
                  className={`flex flex-col items-start gap-0.5 rounded-xl border px-4 py-3 text-left transition-colors duration-150 active:scale-[0.98] ${
                    on ? 'border-[rgb(var(--accent)/0.7)] bg-[rgb(var(--accent)/0.12)]' : 'border-line hover:border-white/20'
                  }`}
                >
                  <span className="text-[12px] font-semibold text-txt-secondary">{b === 'year' ? t('plans.membership.yearly') : t('plans.membership.monthly')}</span>
                  <span className="text-[17px] font-black tabular-nums text-txt-primary">
                    {b === 'year'
                      ? t('plans.membership.yearlyPrice', { price: eur(price.year) })
                      : t('plans.membership.monthlyPrice', { price: eur(price.month) })}
                  </span>
                  {b === 'month' && <span className="text-[11.5px] font-semibold text-[#fbbf24]">{t('plans.membership.monthlyBadge')}</span>}
                </button>
              )
            })}
          </div>

          {/* ── Services ── */}
          <div className="flex flex-col gap-2">
            <span className="text-[12px] font-bold text-txt-primary">{t('plans.services.title')}</span>
            <p className="text-[12.5px] leading-relaxed text-txt-secondary">{t('plans.services.text', { price: eur(SERVICE_MONTH_EUR) })}</p>
            <label className="mt-1 flex cursor-pointer items-start gap-3 rounded-xl border border-line px-4 py-3 transition-colors duration-150 hover:border-white/20">
              <input type="checkbox" checked={m.services.includes('sync')} onChange={() => m.toggleService('sync')} className="mt-1 h-4 w-4 accent-[rgb(var(--accent))]" />
              <span className="flex min-w-0 flex-1 flex-col gap-0.5">
                <span className="flex items-baseline justify-between gap-3">
                  <span className="text-[13.5px] font-bold text-txt-primary">{t('plans.services.syncTitle')}</span>
                  <span className="shrink-0 text-[12.5px] font-semibold tabular-nums text-txt-secondary">{t('plans.services.perMonth', { price: eur(SERVICE_MONTH_EUR) })}</span>
                </span>
                <span className="text-[12.5px] leading-relaxed text-txt-secondary">{t('plans.services.syncText')}</span>
              </span>
            </label>
            <span className="text-[11.5px] text-txt-muted">{t('plans.services.more')}</span>
          </div>

          {/* ── Total et engagement ── */}
          <div className="flex flex-col gap-3 border-t border-white/[0.07] pt-4">
            <div className="flex items-baseline justify-between gap-4">
              <span className="text-[13px] font-semibold text-txt-secondary">{t('plans.total.label')}</span>
              <span className="text-right text-[14px] font-bold tabular-nums text-txt-primary">
                {m.billing === 'year'
                  ? t('plans.total.year', { total: eur(price.year) })
                  : t('plans.total.month', { month: eur(price.month), count: MONTHS, total: eur(price.year) })}
              </span>
            </div>

            {m.billing === 'month' ? (
              <div className="flex flex-col gap-2 rounded-xl border border-[rgba(251,191,36,0.45)] bg-[rgba(251,191,36,0.08)] px-4 py-3">
                <span className="text-[13px] font-bold text-[#fbbf24]">{t('plans.membership.commitmentTitle')}</span>
                <span className="text-[12.5px] leading-relaxed text-txt-primary">
                  {t('plans.membership.commitmentText', { month: eur(price.month), count: MONTHS, total: eur(price.year) })}
                </span>
                <label className="flex cursor-pointer items-start gap-2.5 pt-1">
                  <input type="checkbox" checked={m.committed} onChange={(e) => m.setCommitted(e.target.checked)} className="mt-0.5 h-4 w-4 accent-[#fbbf24]" />
                  <span className="text-[12.5px] font-semibold text-txt-primary">
                    {t('plans.membership.commitmentCheck', { month: eur(price.month), count: MONTHS })}
                  </span>
                </label>
              </div>
            ) : (
              <span className="text-[12px] text-txt-secondary">{t('plans.membership.yearNote')}</span>
            )}

            {yuyuSignedIn ? (
              <button
                onClick={m.openCheckout}
                disabled={!m.canPay}
                className="h-11 rounded-xl bg-accent text-[14px] font-bold text-white transition-[background-color,transform,opacity] duration-150 hover:bg-accent-hover active:scale-[0.98] disabled:cursor-not-allowed disabled:opacity-40"
              >
                {member ? t('plans.total.ctaRenew') : t('plans.total.cta')}
              </button>
            ) : (
              <button
                onClick={() => navigate('/yuyu')}
                className="h-11 rounded-xl bg-accent text-[14px] font-bold text-white transition-[background-color,transform] duration-150 hover:bg-accent-hover active:scale-[0.98]"
              >
                {t('plans.loginToJoin')}
              </button>
            )}
            {member && until && <span className="text-center text-[11.5px] text-txt-muted">{t('plans.total.already', { date: until })}</span>}
          </div>
        </section>

        {/* ── Don ── */}
        <div ref={donateRef} className="flex scroll-mt-4 flex-col">
          <DonationCard />
        </div>
      </div>

      {/* ── Ce que l'association prépare ── */}
      <FutureSection compact={compact} />

      {/* ── Questions ── */}
      <section className="flex flex-col gap-1">
        <h2 className="pb-2 text-[18px] font-black tracking-[-0.01em] text-txt-primary">{t('plans.faq.title')}</h2>
        {(['why', 'commit', 'yearWhy', 'services', 'donate'] as const).map((k) => (
          <details key={k} className="group border-b border-white/[0.07] py-3">
            <summary className="flex cursor-pointer list-none items-center justify-between gap-4 text-[13.5px] font-semibold text-txt-primary">
              {t(`plans.faq.${k}Q`, {
                year: eur(MEMBERSHIP_YEAR_EUR), month: eur(MEMBERSHIP_MONTH_EUR), count: MONTHS,
              })}
              <span className="text-txt-muted transition-transform duration-200 group-open:rotate-45">+</span>
            </summary>
            <p className="pt-2 text-[13px] leading-relaxed text-txt-secondary">
              {t(`plans.faq.${k}A`, { year: eur(MEMBERSHIP_YEAR_EUR), month: eur(MEMBERSHIP_MONTH_EUR), count: MONTHS })}
            </p>
          </details>
        ))}
      </section>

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
 *  paiement dans le navigateur. Rien n'est lié au compte. */
function DonationCard() {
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
    <section className="flex flex-1 flex-col gap-5 rounded-2xl border border-line bg-surface-2 p-6">
      <div className="flex flex-col gap-1.5">
        <span className="text-[11px] font-bold uppercase tracking-[0.16em] text-accent-text">{t('plans.donate.kicker')}</span>
        <h2 className="text-[20px] font-black tracking-[-0.01em] text-txt-primary">{t('plans.donate.title')}</h2>
        <p className="text-[13px] leading-relaxed text-txt-secondary">{t('plans.donate.text')}</p>
      </div>

      <div className="grid grid-cols-2 gap-1 rounded-xl bg-white/[0.04] p-1">
        {[false, true].map((mo) => (
          <button
            key={String(mo)}
            onClick={() => setMonthly(mo)}
            aria-pressed={monthly === mo}
            className={`h-9 rounded-lg text-[13px] font-semibold transition-colors duration-150 ${monthly === mo ? 'bg-white/[0.1] text-txt-primary' : 'text-txt-secondary hover:text-txt-primary'}`}
          >
            {mo ? t('plans.donate.monthly') : t('plans.donate.once')}
          </button>
        ))}
      </div>

      <div className="grid grid-cols-4 gap-2">
        {DONATION_PRESETS.map((a) => {
          const on = !custom && amount === a
          return (
            <button
              key={a}
              onClick={() => { setAmount(a); setCustom('') }}
              aria-pressed={on}
              className={`h-11 rounded-xl border text-[14px] font-bold tabular-nums transition-colors duration-150 active:scale-[0.97] ${
                on ? 'border-[rgb(var(--accent)/0.7)] bg-[rgb(var(--accent)/0.12)] text-txt-primary' : 'border-line text-txt-secondary hover:border-white/20'
              }`}
            >
              {eur(a)} €
            </button>
          )
        })}
      </div>
      <label className="flex items-center gap-3">
        <span className="shrink-0 text-[12.5px] text-txt-secondary">{t('plans.donate.custom')}</span>
        <input
          inputMode="numeric"
          value={custom}
          onChange={(e) => setCustom(e.target.value.replace(/[^0-9]/g, '').slice(0, 3))}
          placeholder={`${DONATION_MIN}–${DONATION_MAX}`}
          className="h-10 w-full min-w-0 rounded-xl border border-line bg-transparent px-3 text-[14px] tabular-nums text-txt-primary outline-none transition-colors duration-150 focus:border-[rgb(var(--accent)/0.7)]"
        />
        <span className="shrink-0 text-[14px] text-txt-secondary">€</span>
      </label>
      {custom && !ok && <span className="-mt-3 text-[12px] text-[#fca5a5]">{t('plans.donate.invalid', { min: DONATION_MIN, max: DONATION_MAX })}</span>}
      {monthly && <span className="-mt-2 text-[12px] text-txt-secondary">{t('plans.donate.monthlyNote')}</span>}

      <button
        onClick={give}
        disabled={!ok}
        className="mt-auto h-11 rounded-xl bg-white/[0.08] text-[14px] font-bold text-txt-primary transition-[background-color,transform,opacity] duration-150 hover:bg-white/[0.12] active:scale-[0.98] disabled:opacity-40"
      >
        {monthly ? t('plans.donate.ctaMonthly', { amount: eur(ok ? value : 0) }) : t('plans.donate.cta', { amount: eur(ok ? value : 0) })}
      </button>
      <span className="-mt-2 text-center text-[11.5px] text-txt-muted">{t('plans.donate.noAccount')}</span>
    </section>
  )
}
