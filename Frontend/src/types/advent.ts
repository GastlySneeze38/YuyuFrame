/**
 * Le calendrier de l'avent (LauncherAPI `GET /v1/advent`, `src/launcher/advent.rs`).
 * Le serveur décide de tout : quelle case s'ouvre, ce qu'elle contient.
 */

/** `banner` : bannière de profil ; `accent` : couleur de profil (`#rrggbb`) ;
 *  `theme` : couleur de l'interface du launcher (`red`…, écran Apparence). */
export type CosmeticKind = 'banner' | 'accent' | 'theme'

export interface AdventReward {
  kind: CosmeticKind
  code: string
  /** Son nom dans la bibliothèque (back-office, pas traduit). */
  label: string
}

/** Au jour le jour : `locked` : pas encore son jour ; `ready` : c'est son
 *  jour ; `opened` ; `missed` : son jour est passé — un joker peut encore la
 *  rattraper (`jokers_left`). */
export type AdventBoxState = 'locked' | 'ready' | 'opened' | 'missed'

export interface AdventBox {
  day: number
  /** `AAAA-MM-JJ`. */
  date: string
  state: AdventBoxState
  /** Ouverte avec un joker. */
  joker: boolean
  /** Ce qu'elle contient : seulement une fois ouverte. */
  reward: AdventReward | null
}

export interface AdventCalendar {
  year: number
  title: string
  /** `AAAA-MM-JJ`, à l'heure de Paris. */
  starts_on: string
  closes_on: string
  today: string
  /** Jokers du calendrier, et ceux qui me restent (0 une fois fermé). */
  jokers: number
  jokers_left: number
  boxes: AdventBox[]
}

export interface AdventStateResponse {
  calendar: AdventCalendar | null
}

export interface AdventOpened {
  reward: AdventReward
  calendar: AdventCalendar
}
