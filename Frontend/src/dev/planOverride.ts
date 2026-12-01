/**
 * Plan imposé par l'atelier (Ctrl+Maj+M) : voir le launcher en gratuit, en
 * membre (cotisation seule) ou en membre avec la synchronisation, sans toucher
 * au compte.
 *
 * Le plan vit dans le magasin (`yuyuPlan`), lu par une trentaine d'écrans : on
 * le remplace là, plutôt que d'apprendre l'atelier à chacun. Le vrai plan est
 * gardé de côté (`useDevFlags.realPlan`) et remis quand on revient à « Réel ».
 * Si le serveur rafraîchit le plan pendant ce temps (`setYuyuPlan`), la valeur
 * qui arrive est la vraie : elle remplace celle gardée, puis le plan imposé
 * reprend sa place.
 *
 * Rien ne part au serveur : c'est l'interface seule qui change. Les routes
 * payantes répondent toujours selon le vrai plan.
 *
 * Installé par `main.tsx` en développement seulement, dans Tauri comme dans
 * l'aperçu navigateur ; en release le fichier n'est pas compilé.
 */
import { useStore } from '@/stores/useStore'
import { useDevFlags } from '@/stores/useDevFlags'

function apply() {
  const { plan, realPlan } = useDevFlags.getState()
  const { yuyuPlan, yuyuPlanExpiresAt } = useStore.getState()

  if (plan === 'real') {
    if (realPlan) {
      useDevFlags.setState({ realPlan: null })
      useStore.setState({ yuyuPlan: realPlan.plan, yuyuPlanExpiresAt: realPlan.expiresAt })
    }
    return
  }
  if (yuyuPlan === plan && yuyuPlanExpiresAt === null) return
  // Ce qui est dans le magasin et n'est pas le plan imposé est le vrai plan.
  // Le magasin d'abord : chaque `setState` rappelle `apply`, qui doit alors
  // trouver le plan imposé déjà en place et s'arrêter.
  useStore.setState({ yuyuPlan: plan, yuyuPlanExpiresAt: null })
  useDevFlags.setState({ realPlan: { plan: yuyuPlan, expiresAt: yuyuPlanExpiresAt } })
}

export function installPlanOverride(): void {
  apply()
  useDevFlags.subscribe(apply)
  useStore.subscribe((s, prev) => {
    if (s.yuyuPlan !== prev.yuyuPlan || s.yuyuPlanExpiresAt !== prev.yuyuPlanExpiresAt) apply()
  })
}
