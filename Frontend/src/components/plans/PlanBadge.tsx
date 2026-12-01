import { useT } from '@/i18n'

/**
 * La pastille de la cotisation, à côté du compte YuyuFrame : « Membre », ou
 * « Membre · Sync » quand la synchronisation est prise avec. Rien sans
 * cotisation : il n'y a pas de niveau à afficher, tout le launcher est le même
 * pour tous. Codes internes dans `stores/useStore.ts` (`YuyuPlan`).
 */
export function PlanBadge({ plan }: { plan: string }) {
  const t = useT()
  if (plan === 'free') return null
  const sync = plan === 'premium' || plan === 'ultimate'
  return (
    <span className="rounded-full bg-[rgb(var(--accent)/0.2)] px-2 py-0.5 text-[10px] font-bold tracking-[0.05em] text-[rgb(var(--accent-text))]">
      {sync ? t('plans.badge.sync') : t('plans.badge.member')}
    </span>
  )
}
