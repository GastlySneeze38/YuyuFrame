/**
 * La cotisation, les services et les dons (passage à l'association, 2026-12-01 —
 * docs/produit/cotisation-services-dons.md). Les montants ne vivent qu'ici dans
 * le launcher ; les mêmes sont réglés chez Lemon Squeezy (quatre produits de
 * cotisation, deux de don) et sur le site (`Server/Website`, page Soutenir) :
 * un montant qui change se change aux trois endroits.
 *
 * - **Cotisation** : 36 € par an, en une fois ou en 12 mensualités de 3 €.
 *   Payer par mois, c'est s'engager pour un an : l'écran le dit en clair et le
 *   fait cocher avant de payer. La cotisation ne donne rien en échange.
 * - **Services cloud** : 0,20 € par mois chacun, ajoutés à la cotisation.
 *   Un seul existe : la synchronisation.
 * - **Dons** : libres, une fois ou chaque mois, sans engagement ni compte.
 */

export const MEMBERSHIP_YEAR_EUR = 36
export const MONTHS = 12
export const MEMBERSHIP_MONTH_EUR = MEMBERSHIP_YEAR_EUR / MONTHS
export const SERVICE_MONTH_EUR = 0.2

/** Les services cloud qu'un membre peut ajouter. */
export const SERVICES = [{ id: 'sync' as const, available: true }]
export type ServiceId = (typeof SERVICES)[number]['id']

export type Billing = 'year' | 'month'

/** Code interne de la formule payée (`billing/entitlement.rs` de LauncherAPI). */
export function formulaOf(services: ServiceId[]): 'member' | 'premium' {
  return services.includes('sync') ? 'premium' : 'member'
}

/** Prix d'un mois et d'une année pour ces services. */
export function priceOf(services: ServiceId[]): { month: number; year: number } {
  const month = MEMBERSHIP_MONTH_EUR + services.length * SERVICE_MONTH_EUR
  return { month: round(month), year: round(month * MONTHS) }
}

/** Un montant en euros, à la française ou à l'anglaise selon la langue. */
export function euros(value: number, locale: string): string {
  return new Intl.NumberFormat(locale, { minimumFractionDigits: Number.isInteger(value) ? 0 : 2, maximumFractionDigits: 2 }).format(value)
}

function round(v: number): number {
  return Math.round(v * 100) / 100
}

// ── Objectif de l'année ─────────────────────────────────────────────────────

/** Ce que YuyuFrame coûte par an, dans l'ordre où la cagnotte les couvre :
 *  la barre de l'écran Soutenir se remplit dépense après dépense. La somme
 *  est l'objectif ; ce qui est collecté vient du serveur (`GET /v1/config`,
 *  `funding`, LauncherAPI `billing/funding.rs`). */
export const TOOLS_MONTH_EUR = 22
export const YEARLY_EXPENSES = [
  { id: 'server' as const, eur: 80, color: 'rgb(var(--accent))' },
  { id: 'domain' as const, eur: 10, color: '#38bdf8' },
  { id: 'apple' as const, eur: 100, color: '#e5e7eb' },
  { id: 'tools' as const, eur: TOOLS_MONTH_EUR * MONTHS, color: '#f472b6' },
]
export type ExpenseId = (typeof YEARLY_EXPENSES)[number]['id']
export const YEARLY_GOAL_EUR = YEARLY_EXPENSES.reduce((sum, e) => sum + e.eur, 0)

/** Part de chaque dépense couverte par `raised` euros, de 0 à 1. */
export function coverage(raised: number): Record<ExpenseId, number> {
  let left = Math.max(0, raised)
  const out = {} as Record<ExpenseId, number>
  for (const e of YEARLY_EXPENSES) {
    const part = Math.min(left, e.eur)
    out[e.id] = part / e.eur
    left -= part
  }
  return out
}

// ── Dons ────────────────────────────────────────────────────────────────────

/** Montants proposés d'un geste ; un autre montant se tape. */
export const DONATION_PRESETS = [2, 5, 10, 20]
export const DONATION_MIN = 1
export const DONATION_MAX = 500

/** L'adresse publique des dons (LauncherAPI `billing/donation.rs`) : elle crée
 *  la page de paiement au montant choisi et y renvoie. Sans compte ni jeton. */
export function donationUrl(amount: number, monthly: boolean): string {
  return `https://api.yuyuframe.eu/donate?amount=${amount}&monthly=${monthly ? 1 : 0}`
}

export function validDonation(amount: number): boolean {
  return Number.isInteger(amount) && amount >= DONATION_MIN && amount <= DONATION_MAX
}
