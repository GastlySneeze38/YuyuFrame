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

/** `locked` : pas encore son jour ; `ready` : à ouvrir (son jour ou un jour
 *  manqué, tant que le calendrier n'est pas fermé) ; `opened` ; `missed` :
 *  le calendrier a fermé avant. */
export type AdventBoxState = 'locked' | 'ready' | 'opened' | 'missed'

export interface AdventBox {
  day: number
  /** `AAAA-MM-JJ`. */
  date: string
  state: AdventBoxState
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
  boxes: AdventBox[]
}

export interface AdventStateResponse {
  calendar: AdventCalendar | null
}

export interface AdventOpened {
  reward: AdventReward
  calendar: AdventCalendar
}
