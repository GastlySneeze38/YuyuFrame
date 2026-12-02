import { create } from 'zustand'
import { persist } from 'zustand/middleware'
import { NAV } from '@/components/nav/navCatalog'

/**
 * La barre de navigation du PC telle que l'utilisateur l'a composée
 * (2026-12-02) : ce qu'elle montre, dans quel ordre, en haut ou dans le pied,
 * avec ses titres de groupe, et comment elle se comporte.
 *
 * Gardée dans le stockage local, jamais envoyée au serveur. Une entrée dont
 * l'identifiant n'existe plus dans le catalogue (`navCatalog.ts`) est
 * ignorée à l'affichage et retirée au chargement suivant.
 */

export type GroupKey = 'main' | 'more' | 'play' | 'progress' | 'style'

export type NavEntry =
  | { kind: 'item'; id: string }
  /** Un titre de groupe : celui d'origine (`key`, traduit) ou un nom choisi (`label`). */
  | { kind: 'group'; uid: string; key?: GroupKey; label?: string }

export type Zone = 'top' | 'bottom'

export interface NavPrefs {
  /** Survoler un écran ouvre ses raccourcis à côté de la barre. */
  flyout: boolean
  /** Attente avant ce menu, au premier survol. */
  delay: 'instant' | 'normal' | 'slow'
  /** Barre ouverte : les raccourcis en étiquettes sous chaque écran. */
  subLinks: boolean
  /** Lignes serrées. */
  compact: boolean
  /** Pastilles (support) et compteurs (instances). */
  badges: boolean
}

export const FLYOUT_DELAY_MS: Record<NavPrefs['delay'], number> = { instant: 0, normal: 140, slow: 380 }

const item = (id: string): NavEntry => ({ kind: 'item', id })
const group = (key: GroupKey): NavEntry => ({ kind: 'group', uid: `g-${key}`, key })

/**
 * La barre d'origine (2026-12-02) : l'essentiel, puis outils et aide, puis la
 * progression. Rien n'est rangé dans le pied : toute la barre défile d'un
 * seul tenant.
 */
export function defaultLayout(): { top: NavEntry[]; bottom: NavEntry[] } {
  return {
    top: [
      group('main'), item('home'), item('plans'), item('instances'), item('account'), item('settings'),
      group('more'), item('tools'), item('servers'), item('support'),
      group('progress'), item('competitive'), item('missions'),
    ],
    bottom: [],
  }
}

const DEFAULT_PREFS: NavPrefs = { flyout: true, delay: 'normal', subLinks: false, compact: false, badges: true }

interface NavLayoutStore {
  top: NavEntry[]
  bottom: NavEntry[]
  prefs: NavPrefs
  setZone: (zone: Zone, entries: NavEntry[]) => void
  /** Ajoute un écran ou un raccourci à la fin d'une zone (une seule fois). */
  add: (id: string, zone?: Zone) => void
  remove: (entry: NavEntry) => void
  /**
   * Monte ou descend une entrée d'un cran. En passant un titre de groupe,
   * elle change de groupe ; au bout du haut, elle passe dans le pied (et
   * inversement).
   */
  step: (entry: NavEntry, dir: -1 | 1) => void
  /** Range un écran dans un autre groupe (glissé d'un groupe à l'autre) :
   *  `group` = l'identifiant du titre, `null` pour les écrans d'avant le
   *  premier titre ; `before` = la ligne devant laquelle le poser, `null` pour
   *  la fin du groupe. */
  place: (entry: NavEntry, zone: Zone, group: string | null, before: string | null) => void
  addGroup: (label: string) => void
  renameGroup: (uid: string, label: string) => void
  setPref: <K extends keyof NavPrefs>(key: K, value: NavPrefs[K]) => void
  reset: () => void
}

export function entryKey(e: NavEntry): string {
  return e.kind === 'item' ? `i:${e.id}` : `g:${e.uid}`
}

export function hasItem(s: { top: NavEntry[]; bottom: NavEntry[] }, id: string): boolean {
  return [...s.top, ...s.bottom].some((e) => e.kind === 'item' && e.id === id)
}

const known = (e: NavEntry) => e.kind === 'group' || !!NAV[e.id]

export const useNavLayout = create<NavLayoutStore>()(
  persist(
    (set, get) => ({
      ...defaultLayout(),
      prefs: DEFAULT_PREFS,
      setZone: (zone, entries) => set({ [zone]: entries } as Pick<NavLayoutStore, Zone>),
      add: (id, zone = 'top') => {
        if (!NAV[id] || hasItem(get(), id)) return
        set({ [zone]: [...get()[zone], item(id)] } as Pick<NavLayoutStore, Zone>)
      },
      remove: (entry) => {
        const k = entryKey(entry)
        set({ top: get().top.filter((e) => entryKey(e) !== k), bottom: get().bottom.filter((e) => entryKey(e) !== k) })
      },
      step: (entry, dir) => {
        const k = entryKey(entry)
        const top = [...get().top]
        const bottom = [...get().bottom]
        const ti = top.findIndex((e) => entryKey(e) === k)
        const bi = bottom.findIndex((e) => entryKey(e) === k)
        if (ti >= 0) {
          if (dir === -1 && ti > 0) [top[ti - 1], top[ti]] = [top[ti], top[ti - 1]]
          else if (dir === 1 && ti < top.length - 1) [top[ti + 1], top[ti]] = [top[ti], top[ti + 1]]
          else if (dir === 1) { top.splice(ti, 1); bottom.unshift(entry) }
          else return
        } else if (bi >= 0) {
          if (dir === 1 && bi < bottom.length - 1) [bottom[bi + 1], bottom[bi]] = [bottom[bi], bottom[bi + 1]]
          else if (dir === -1 && bi > 0) [bottom[bi - 1], bottom[bi]] = [bottom[bi], bottom[bi - 1]]
          else if (dir === -1) { bottom.splice(bi, 1); top.push(entry) }
          else return
        } else return
        set({ top, bottom })
      },
      place: (entry, zone, group, before) => {
        const k = entryKey(entry)
        const lists = {
          top: get().top.filter((e) => entryKey(e) !== k),
          bottom: get().bottom.filter((e) => entryKey(e) !== k),
        }
        const list = lists[zone]
        let at: number
        const beforeAt = before ? list.findIndex((e) => entryKey(e) === before) : -1
        if (beforeAt >= 0) {
          at = beforeAt
        } else {
          // La fin du groupe : juste avant le titre suivant (ou la fin de la zone).
          const head = group === null ? -1 : list.findIndex((e) => e.kind === 'group' && e.uid === group)
          if (group !== null && head < 0) return
          const next = list.findIndex((e, i) => i > head && e.kind === 'group')
          at = next < 0 ? list.length : next
        }
        list.splice(at, 0, entry)
        set(lists)
      },
      addGroup: (label) => {
        const uid = `g-${Date.now().toString(36)}`
        set({ top: [...get().top, { kind: 'group', uid, label }] })
      },
      renameGroup: (uid, label) => {
        const rename = (list: NavEntry[]) =>
          list.map((e) => (e.kind === 'group' && e.uid === uid ? { kind: 'group' as const, uid, label } : e))
        set({ top: rename(get().top), bottom: rename(get().bottom) })
      },
      setPref: (key, value) => set({ prefs: { ...get().prefs, [key]: value } }),
      reset: () => set({ ...defaultLayout(), prefs: DEFAULT_PREFS }),
    }),
    {
      name: 'yf.navLayout',
      // Version 2 : nouvelle barre d'origine. Une barre gardée en version 1
      // n'était que l'ancienne barre d'origine (essai du jour même) : elle
      // repart sur la nouvelle.
      // Version 3 : Soutenir passe juste sous Accueil. La barre gardée est
      // conservée telle quelle, seul Soutenir y est déplacé (s'il y est, et
      // Accueil aussi, en haut).
      version: 3,
      migrate: (persisted, version) => {
        if (version < 2) return { ...defaultLayout(), prefs: DEFAULT_PREFS } as NavLayoutStore
        const p = persisted as NavLayoutStore
        if (version < 3 && Array.isArray(p.top)) {
          const plans = p.top.findIndex((e) => e.kind === 'item' && e.id === 'plans')
          const home = p.top.findIndex((e) => e.kind === 'item' && e.id === 'home')
          if (plans >= 0 && home >= 0) {
            const top = p.top.filter((_, i) => i !== plans)
            top.splice(top.findIndex((e) => e.kind === 'item' && e.id === 'home') + 1, 0, p.top[plans])
            return { ...p, top }
          }
        }
        return p
      },
      // Un écran retiré du catalogue disparaît ; une préférence ajoutée
      // depuis prend sa valeur d'origine.
      merge: (persisted, current) => {
        const p = (persisted ?? {}) as Partial<NavLayoutStore>
        return {
          ...current,
          top: Array.isArray(p.top) ? p.top.filter(known) : current.top,
          bottom: Array.isArray(p.bottom) ? p.bottom.filter(known) : current.bottom,
          prefs: { ...DEFAULT_PREFS, ...(p.prefs ?? {}) },
        }
      },
      partialize: (s) => ({ top: s.top, bottom: s.bottom, prefs: s.prefs }),
    },
  ),
)
