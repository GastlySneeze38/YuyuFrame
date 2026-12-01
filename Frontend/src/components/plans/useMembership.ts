import { useState } from 'react'
import { openExternal as open } from '@/lib/openExternal'
import { api } from '@/api/client'
import { useStore } from '@/stores/useStore'
import type { YuyuPlan } from '@/stores/useStore'
import { showApiError } from '@/stores/useErrorToast'
import { errorMessage, isNetworkError } from '@/lib/apiError'
import { formulaOf, type Billing, type ServiceId } from '@/data/membership'
import { useT } from '@/i18n'

export type CheckoutState = 'idle' | 'loading' | 'waiting' | 'success' | 'timeout' | 'error'

/**
 * Le paiement de la cotisation, commun à l'écran du PC et à celui du
 * téléphone : ouverture de la page de paiement, attente du résultat,
 * relecture du droit. Un seul endroit, pour que les deux écrans ne divergent
 * jamais sur ce qui touche à l'argent.
 *
 * Le droit n'arrive QUE par le webhook signé, sur le serveur : ici on ne fait
 * qu'observer (sondage de 60 s, puis « Vérifier » à la main).
 */
export function useMembership() {
  const t = useT()
  const setYuyuPlan = useStore((s) => s.setYuyuPlan)
  const [services, setServices] = useState<ServiceId[]>(['sync'])
  const [billing, setBilling] = useState<Billing>('year')
  // Payer par mois engage pour un an : la case se coche à la main, à chaque
  // fois, et se décoche quand on change de formule.
  const [committed, setCommitted] = useState(false)
  const [open_, setOpen] = useState(false)
  const [state, setState] = useState<CheckoutState>('idle')
  const [error, setError] = useState<string | null>(null)
  const [refreshing, setRefreshing] = useState(false)

  const toggleService = (id: ServiceId) => {
    setServices((s) => (s.includes(id) ? s.filter((x) => x !== id) : [...s, id]))
    setCommitted(false)
  }
  const chooseBilling = (b: Billing) => {
    setBilling(b)
    setCommitted(false)
  }
  const canPay = billing === 'year' || committed

  const refresh = async () => {
    setRefreshing(true)
    try {
      const resp = await api.yuyu.refreshPlan()
      setYuyuPlan(resp.plan as YuyuPlan, resp.plan_expires_at)
      if (resp.plan !== 'free' && state === 'timeout') setState('success')
    } catch (e) {
      showApiError(e, t('common.serverUnreachable'))
    } finally {
      setRefreshing(false)
    }
  }

  const pay = async () => {
    if (!canPay) return
    const formula = formulaOf(services)
    setState('loading')
    setError(null)
    try {
      const before = useStore.getState().yuyuPlan
      const { checkout_url } = await api.yuyu.createCheckout(formula, billing)
      // N'ouvrir que du https : une réponse corrompue ne doit jamais faire
      // ouvrir un schéma arbitraire (file://, javascript:…).
      if (!checkout_url.startsWith('https://')) throw t('plans.invalidCheckoutUrl')
      await open(checkout_url)
      api.analytics.track('checkout_redirected', { plan: formula })
      setState('waiting')
      for (let i = 0; i < 20; i++) {
        await new Promise<void>((r) => setTimeout(r, 3000))
        const resp = await api.yuyu.refreshPlan()
        // Arrivé : la formule demandée, ou au moins un changement.
        if (resp.plan === formula || (resp.plan !== 'free' && resp.plan !== before)) {
          setYuyuPlan(resp.plan as YuyuPlan, resp.plan_expires_at)
          setState('success')
          setTimeout(() => { setOpen(false); setState('idle') }, 2500)
          return
        }
      }
      setState('timeout')
    } catch (e) {
      setError(isNetworkError(e) ? t('common.serverUnreachable') : errorMessage(e))
      setState('error')
    }
  }

  const close = () => { setOpen(false); setState('idle'); setError(null) }

  return {
    services, toggleService, billing, chooseBilling, committed, setCommitted, canPay,
    checkoutOpen: open_, openCheckout: () => setOpen(true), closeCheckout: close,
    state, error, pay, refresh, refreshing,
  }
}
