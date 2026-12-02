import { create } from 'zustand'
import { persist } from 'zustand/middleware'
import { api } from '@/api/client'
import { ACCENT_COLORS, DEFAULT_ACCENT, useStore, type AccentColor } from '@/stores/useStore'
import { isDemo } from '@/stores/useDevFlags'
import { demoAdvent } from '@/lib/adventDemo'
import type { AdventCalendar } from '@/types/advent'

/**
 * Ce que le compte a débloqué pour le launcher lui-même (2026-12-02) : les
 * couleurs de l'interface, et le calendrier de l'avent du moment.
 *
 * ── Les couleurs de l'interface ─────────────────────────────────────────
 * Seul le violet (`DEFAULT_ACCENT`) est à tout le monde. Les autres se
 * débloquent (calendrier de l'avent, cadeau de l'équipe) et c'est le serveur
 * qui dit lesquelles (`GET /v1/me/cosmetics`, sorte `theme`). Gardées d'un
 * lancement à l'autre : hors ligne, on garde ce qu'on savait.
 *
 * `themes` à `null` : on ne sait pas (pas de compte, jamais lu, API trop
 * ancienne). Dans ce cas on ne retire rien : seule une réponse du serveur
 * ramène une couleur non débloquée au violet (`startCosmeticsGuard`), jamais
 * une panne de réseau.
 *
 * ── Le calendrier ───────────────────────────────────────────────────────
 * Gardé ici pour que la barre de navigation sache s'il faut le montrer sans
 * appel de plus ; la page le relit en entrant.
 */

interface CosmeticsStore {
  themes: AccentColor[] | null
  advent: AdventCalendar | null
  /** Relit la bibliothèque et le calendrier. Silencieux en cas d'échec. */
  refresh: () => Promise<void>
  setAdvent: (calendar: AdventCalendar | null) => void
  /** Une couleur vient d'être débloquée (case ouverte) : sans attendre la relecture. */
  grantTheme: (code: string) => void
  /** À la déconnexion : on ne sait plus rien du compte. */
  clear: () => void
}

const isAccent = (code: string): code is AccentColor => (ACCENT_COLORS as string[]).includes(code)

export const useCosmetics = create<CosmeticsStore>()(
  persist(
    (set, get) => ({
      themes: null,
      advent: null,

      refresh: async () => {
        if (isDemo()) {
          set({ themes: ['red', 'ice'], advent: get().advent ?? demoAdvent() })
          return
        }
        const [library, advent] = await Promise.allSettled([api.cosmetics.mine(), api.advent.state()])
        if (library.status === 'fulfilled' && library.value.themes) {
          set({ themes: library.value.themes.filter((t) => t.owned).map((t) => t.code).filter(isAccent) })
        }
        if (advent.status === 'fulfilled') set({ advent: advent.value.calendar })
      },

      setAdvent: (advent) => set({ advent }),

      grantTheme: (code) => {
        if (!isAccent(code)) return
        const themes = get().themes ?? []
        if (!themes.includes(code)) set({ themes: [...themes, code] })
      },

      clear: () => set({ themes: null, advent: null }),
    }),
    { name: 'yuyu-cosmetics', partialize: (s) => ({ themes: s.themes, advent: s.advent }) },
  ),
)

/** Cette couleur de l'interface peut-elle être choisie ? Le violet toujours ;
 *  sans réponse du serveur, seulement celle déjà portée (on ne retire rien). */
export function accentAvailable(id: AccentColor, themes: AccentColor[] | null, current: AccentColor): boolean {
  if (id === DEFAULT_ACCENT) return true
  if (themes) return themes.includes(id)
  return id === current
}

function enforce() {
  const themes = useCosmetics.getState().themes
  if (!themes) return
  const { accentColor, setAccentColor } = useStore.getState()
  if (accentColor !== DEFAULT_ACCENT && !themes.includes(accentColor)) setAccentColor(DEFAULT_ACCENT)
}

/**
 * Une couleur non débloquée revient au violet, d'où qu'elle vienne : le
 * réglage, un lien de paramètres partagés, la synchronisation du profil
 * depuis un autre appareil. À appeler une fois au démarrage (`main.tsx`).
 */
export function startCosmeticsGuard() {
  enforce()
  useStore.subscribe((s, prev) => {
    if (s.accentColor !== prev.accentColor) enforce()
  })
  useCosmetics.subscribe((s, prev) => {
    if (s.themes !== prev.themes) enforce()
  })
}
