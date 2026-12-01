import { ButtonSpinner } from '@/components/ui/ButtonSpinner'
import { CloseButton } from '@/components/ui/CloseButton'
import { useStorePick } from '@/stores/useStore'
import { MONTHS, euros, type Billing } from '@/data/membership'
import { useIsMobile } from '@/mobile/useIsMobile'
import { Sheet } from '@/mobile/ui/Sheet'
import type { CheckoutState } from './useMembership'
import { useT } from '@/i18n'

/**
 * Le dernier écran avant de payer la cotisation : la formule, le montant et
 * l'engagement redits en une ligne, puis la page de paiement dans le
 * navigateur et l'attente de sa confirmation. Feuille du bas sur téléphone,
 * fenêtre sur PC ; pendant un paiement elle ne se ferme pas.
 */
export function MembershipCheckout({ formula, billing, price, state, error, refreshing, onPay, onRefresh, onClose }: {
  formula: 'member' | 'premium'
  billing: Billing
  price: { month: number; year: number }
  state: CheckoutState
  error: string | null
  refreshing: boolean
  onPay: () => Promise<void>
  onRefresh: () => Promise<void>
  onClose: () => void
}) {
  const t = useT()
  const mobile = useIsMobile()
  const { language } = useStorePick('language')
  const eur = (v: number) => euros(v, language)
  const busy = state === 'loading' || state === 'waiting'

  const content = (
    <div className="flex flex-col gap-5">
      <div className="flex flex-col gap-1">
        <h2 className="text-[19px] font-black tracking-[-0.01em] text-txt-primary">
          {state === 'success' ? t('plans.checkout.thanks') : t('plans.checkout.title')}
        </h2>
        <span className="text-[13px] text-txt-secondary">
          {formula === 'premium' ? t('plans.checkout.formulaSync') : t('plans.checkout.formulaMember')}
        </span>
      </div>

      {/* Ce qu'on va payer, engagement compris, sans rien en petit. */}
      <div className="flex flex-col gap-1 rounded-xl bg-white/[0.04] px-4 py-3">
        <span className="text-[16px] font-bold tabular-nums text-txt-primary">
          {billing === 'year'
            ? t('plans.total.year', { total: eur(price.year) })
            : t('plans.total.month', { month: eur(price.month), count: MONTHS, total: eur(price.year) })}
        </span>
        {billing === 'month' && (
          <span className="text-[12.5px] font-semibold text-[#fbbf24]">{t('plans.checkout.commitment', { count: MONTHS })}</span>
        )}
      </div>

      {state === 'idle' && <p className="text-[12.5px] leading-relaxed text-txt-secondary">{t('plans.checkout.redirect')}</p>}

      {busy && (
        <div className="flex items-center gap-3 py-1">
          <ButtonSpinner size={18} />
          <span className="text-[13px] text-txt-secondary">{state === 'loading' ? t('plans.checkout.creating') : t('plans.checkout.waiting')}</span>
        </div>
      )}

      {state === 'success' && <p className="text-[13px] text-[rgb(134,239,172)]">{t('plans.checkout.done')}</p>}

      {state === 'timeout' && (
        <p className="text-[12.5px] leading-relaxed text-txt-secondary">
          <span className="font-semibold text-[#fbbf24]">{t('plans.checkout.notDetected')}</span> {t('plans.checkout.timeoutHint')}
        </p>
      )}

      {state === 'error' && <p className="break-words text-[12.5px] text-[#fca5a5]">{error ?? t('plans.checkout.unexpected')}</p>}

      {state === 'idle' && (
        <button
          onClick={() => void onPay()}
          className="h-11 rounded-xl bg-accent text-[14px] font-bold text-white transition-[background-color,transform] duration-150 hover:bg-accent-hover active:scale-[0.98] max-sm:h-12 max-sm:rounded-2xl max-sm:text-[16px]"
        >
          {t('plans.checkout.pay')}
        </button>
      )}
      {(state === 'timeout' || state === 'error') && (
        <div className="flex flex-col gap-2">
          <button
            onClick={() => void onRefresh()}
            disabled={refreshing}
            className="flex h-11 items-center justify-center gap-2 rounded-xl bg-accent text-[14px] font-bold text-white transition-[background-color,transform] duration-150 hover:bg-accent-hover active:scale-[0.98] disabled:opacity-50"
          >
            {refreshing && <ButtonSpinner size={14} />}
            {t('plans.checkout.check')}
          </button>
          {state === 'error' && (
            <button onClick={() => void onPay()} className="h-10 rounded-xl text-[13px] font-semibold text-txt-secondary transition-colors duration-150 hover:text-txt-primary">
              {t('plans.checkout.retry')}
            </button>
          )}
        </div>
      )}
      <span className="text-center text-[11.5px] text-txt-muted">{t('plans.checkout.secure')}</span>
    </div>
  )

  if (mobile) {
    return (
      <Sheet open onClose={onClose} dismissible={!busy} label={t('plans.checkout.title')} bodyClassName="px-5 pb-5">
        {content}
      </Sheet>
    )
  }

  return (
    <div className="fixed inset-0 z-50 flex items-center justify-center bg-[rgba(0,0,0,0.7)] backdrop-blur-[6px]" onClick={busy ? undefined : onClose}>
      <div className="relative w-full max-w-sm rounded-2xl border border-line bg-[rgb(var(--bg-card))] p-7 shadow-[0_24px_48px_rgba(0,0,0,0.6)]" onClick={(e) => e.stopPropagation()}>
        {!busy && <CloseButton onClick={onClose} className="absolute right-4 top-4" />}
        {content}
      </div>
    </div>
  )
}
