import { create } from 'zustand'
import { persist } from 'zustand/middleware'
import { api } from '@/api/client'
import { ACCENT_COLORS, DEFAULT_ACCENT, useStore, type AccentColor } from '@/stores/useStore'
import { isDemo } from '@/stores/useDevFlags'
import { demoAdvent } from '@/lib/adventDemo'
import { errorCode } from '@/lib/apiError'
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
  /** Ce qui est en mémoire vient des données de démonstration (atelier) : rien
   *  n'est gardé sur le disque, et tout est oublié quand la démo s'arrête. */
  demo: boolean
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
      demo: false,

      refresh: async () => {
        if (isDemo()) {
          // Le calendrier de démo garde ses cases ouvertes tant que la démo dure.
          set({ themes: ['red', 'ice'], advent: get().demo && get().advent ? get().advent : demoAdvent(), demo: true })
          return
        }
        // Sortie de la démo : rien de ce qu'elle a montré ne doit rester.
        if (get().demo) set({ themes: null, advent: null, demo: false })
        const [library, advent] = await Promise.allSettled([api.cosmetics.mine(), api.advent.state()])
        if (library.status === 'fulfilled' && library.value.themes) {
          set({ themes: library.value.themes.filter((t) => t.owned).map((t) => t.code).filter(isAccent) })
        }
        if (advent.status === 'fulfilled') {
          set({ advent: advent.value.calendar })
        } else if (errorCode(advent.reason) === 'not_found') {
          // Une API sans la route n'a pas de calendrier. Seule une panne de
          // réseau garde le dernier connu (hors ligne), et `liveAdvent` le
          // retire de toute façon passée sa date de fermeture.
          set({ advent: null })
        }
      },

      setAdvent: (advent) => set({ advent }),

      grantTheme: (code) => {
        if (!isAccent(code)) return
        const themes = get().themes ?? []
        if (!themes.includes(code)) set({ themes: [...themes, code] })
      },

      clear: () => set({ themes: null, advent: null, demo: false }),
    }),
    {
      name: 'yuyu-cosmetics',
      // La démo n'est jamais écrite sur le disque : relancé, le launcher ne
      // doit pas la prendre pour ce que le serveur a dit.
      partialize: (s) => (s.demo ? { themes: null, advent: null } : { themes: s.themes, advent: s.advent }),
    },
  ),
)

/** `AAAA-MM-JJ` d'aujourd'hui, à l'heure de la machine. */
function localToday(): string {
  const d = new Date()
  return `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`
}

/** Le lendemain d'un `AAAA-MM-JJ` : marge pour l'écart entre l'heure de Paris
 *  (celle du calendrier) et celle de la machine. */
function nextDay(date: string): string {
  const d = new Date(`${date}T12:00:00Z`)
  d.setUTCDate(d.getUTCDate() + 1)
  return d.toISOString().slice(0, 10)
}

/**
 * Le calendrier à montrer, ou rien. Le dernier connu peut être vieux (hors
 * ligne, serveur injoignable) : passé sa fermeture selon l'horloge de la
 * machine, il disparaît même sans nouvelle réponse — sinon un calendrier
 * resterait sur l'accueil jusqu'au prochain appel réussi.
 */
export function liveAdvent(calendar: AdventCalendar | null): AdventCalendar | null {
  if (!calendar) return null
  if (calendar.today > calendar.closes_on) return null
  if (localToday() > nextDay(calendar.closes_on)) return null
  return calendar
}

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
