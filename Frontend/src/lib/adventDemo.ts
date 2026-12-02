import type { AdventCalendar, AdventOpened, AdventReward } from '@/types/advent'

/**
 * Un calendrier de démonstration, pour l'interrupteur « données de
 * démonstration » de l'atelier (Ctrl+Maj+M, dev seulement) : le 10 décembre,
 * quelques cases déjà ouvertes, trois manquées et un joker pour en rattraper une.
 */

const REWARDS: AdventReward[] = [
  { kind: 'theme', code: 'red', label: 'Houx' },
  { kind: 'banner', code: 'snowfall', label: 'Neige' },
  { kind: 'accent', code: '#d6303f', label: 'Houx' },
  { kind: 'banner', code: 'pine', label: 'Sapin' },
  { kind: 'theme', code: 'ice', label: 'Givre' },
  { kind: 'accent', code: '#a8e6ff', label: 'Givre' },
  { kind: 'banner', code: 'hearth', label: 'Coin du feu' },
  { kind: 'theme', code: 'gold', label: 'Or' },
  { kind: 'banner', code: 'gingerbread', label: 'Pain d’épice' },
  { kind: 'accent', code: '#e6b422', label: 'Étoile' },
  { kind: 'banner', code: 'frost', label: 'Givre' },
  { kind: 'theme', code: 'mint', label: 'Menthe' },
  { kind: 'banner', code: 'candycane', label: 'Sucre d’orge' },
  { kind: 'accent', code: '#1f8a5b', label: 'Sapin' },
  { kind: 'banner', code: 'polar', label: 'Nuit polaire' },
  { kind: 'theme', code: 'plum', label: 'Prune' },
  { kind: 'accent', code: '#c8783c', label: 'Pain d’épice' },
  { kind: 'banner', code: 'garland', label: 'Guirlande' },
  { kind: 'theme', code: 'blue', label: 'Bleu' },
  { kind: 'accent', code: '#9b1b42', label: 'Canneberge' },
  { kind: 'theme', code: 'teal', label: 'Sarcelle' },
  { kind: 'theme', code: 'pink', label: 'Rose' },
  { kind: 'theme', code: 'orange', label: 'Orange' },
  { kind: 'theme', code: 'green', label: 'Vert' },
]

const TODAY = 10
/** Cases déjà ouvertes avant aujourd'hui ; les autres sont manquées. */
const OPENED = [1, 2, 3, 5, 6, 7, 9]

export function demoAdvent(): AdventCalendar {
  const year = new Date().getFullYear()
  const date = (day: number) => `${year}-12-${String(day).padStart(2, '0')}`
  return {
    year,
    title: `Calendrier de l’avent ${year}`,
    starts_on: date(1),
    closes_on: date(24),
    today: date(TODAY),
    jokers: 1,
    jokers_left: 1,
    boxes: REWARDS.map((reward, i) => {
      const day = i + 1
      const opened = OPENED.includes(day)
      const state = opened ? 'opened' : day === TODAY ? 'ready' : day < TODAY ? 'missed' : 'locked'
      return { day, date: date(day), state, joker: false, reward: opened ? reward : null }
    }),
  }
}

/** Ouvrir une case du calendrier de démonstration, sans serveur. Une case
 *  manquée prend le joker. */
export function demoOpen(calendar: AdventCalendar, day: number): AdventOpened {
  const reward = REWARDS[day - 1]
  const joker = calendar.boxes.find((b) => b.day === day)?.state === 'missed'
  return {
    reward,
    calendar: {
      ...calendar,
      jokers_left: joker ? calendar.jokers_left - 1 : calendar.jokers_left,
      boxes: calendar.boxes.map((b) => (b.day === day ? { ...b, state: 'opened', joker, reward } : b)),
    },
  }
}
