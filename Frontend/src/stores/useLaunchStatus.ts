import { create } from 'zustand'
import { t } from '@/i18n'
import { useTauriEvent } from '@/hooks/useTauriEvent'

/**
 * Où en est le lancement de chaque instance, pour toute la session.
 *
 * Avant, l'étape vivait dans l'état de l'accueil (`Home.tsx`) : quitter l'accueil pendant un
 * lancement la perdait, et en revenant, l'instance étant marquée lancée, le bouton disait
 * « En jeu » alors que le launcher téléchargeait ou compilait encore (premier lancement d'un
 * build d'Horizon : plusieurs minutes sans fenêtre). Les événements sont maintenant écoutés
 * une fois pour toutes par `App.tsx` ([`useLaunchStatusEvents`]) et l'accueil ne fait que lire.
 *
 * Règle d'affichage (`LaunchProgress`) : une étape présente = « Préparation », avec son
 * libellé ; « En jeu » seulement quand il n'y en a plus, c'est-à-dire après `game_ready`
 * (la fenêtre du jeu est là). Un lancement Java sans client intégré n'envoie jamais
 * `game_ready` : il garde son étape « Lancement de Minecraft », comme avant.
 */
export interface LaunchStep {
  current: number
  total: number
  message: string
}

interface LaunchStatus {
  steps: Record<string, LaunchStep>
  set: (instanceId: string, step: LaunchStep | null) => void
}

export const useLaunchStatus = create<LaunchStatus>()((set) => ({
  steps: {},
  set: (instanceId, step) =>
    set((s) => {
      const steps = { ...s.steps }
      if (step) steps[instanceId] = step
      else delete steps[instanceId]
      return { steps }
    }),
}))

export function setLaunchStep(instanceId: string, step: LaunchStep | null) {
  useLaunchStatus.getState().set(instanceId, step)
}

/** Les écouteurs du lancement, posés une seule fois (`App.tsx`), quel que soit l'écran. */
export function useLaunchStatusEvents() {
  useTauriEvent<LaunchStep & { instance_id: string }>('download_progress', ({ instance_id, ...step }) => {
    setLaunchStep(instance_id, step)
  })
  useTauriEvent<{ instance_id: string }>('game_ready', ({ instance_id }) => {
    setLaunchStep(instance_id, { current: 100, total: 100, message: t('home.minecraftReady') })
    window.setTimeout(() => {
      // Pas si un nouveau lancement a déjà repris la main entre-temps.
      if (useLaunchStatus.getState().steps[instance_id]?.current === 100) setLaunchStep(instance_id, null)
    }, 900)
  })
  useTauriEvent<{ running: boolean; instance_id: string }>('game_state', ({ running, instance_id }) => {
    if (!running) setLaunchStep(instance_id, null)
  })
  useTauriEvent<{ instance_id: string }>('launch_error', ({ instance_id }) => setLaunchStep(instance_id, null))
  useTauriEvent<string>('launch_cancelled', (instanceId) => setLaunchStep(instanceId, null))
}
