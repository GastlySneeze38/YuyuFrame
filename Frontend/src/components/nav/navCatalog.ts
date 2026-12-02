/**
 * Tout ce que la barre de navigation du PC peut montrer (2026-12-02) : chaque
 * écran du launcher, et sous lui ses raccourcis (un onglet, un sous-écran).
 *
 * Une seule source pour trois usages :
 * - la barre elle-même (`HomeRail`), qui n'affiche que ce que l'utilisateur
 *   y a mis (`stores/useNavLayout.ts`) ;
 * - le menu qui s'ouvre au survol d'un écran, qui liste ses raccourcis ;
 * - l'éditeur de la barre, qui propose tout le catalogue.
 *
 * Un raccourci peut aussi être épinglé seul dans la barre : c'est pour ça
 * qu'il a son identifiant, son icône et son adresse, comme un écran.
 *
 * Un écran nouveau : une entrée ici (et dans `NAV_TREE`), son libellé dans
 * `navbar.items` des huit langues. Un identifiant ne change jamais : il est
 * gardé dans la barre de chacun.
 */

/**
 * Icônes au trait, grille 24 px comme le reste du launcher. **Une icône par
 * entrée** : tout peut être épinglé dans la même barre, et deux lignes à la
 * même icône ne se distinguent plus une fois la barre fermée.
 */
const I = {
  home: 'M5 12H3l9-9 9 9h-2M5 12v7a2 2 0 002 2h10a2 2 0 002-2v-7M9 21v-6h6v6',
  instances: 'M12 3l8 4.5v9L12 21l-8-4.5v-9zM12 12l8-4.5M12 12v9M12 12L4 7.5',
  mods: 'M10 4a2 2 0 114 0v2h4v4h-2a2 2 0 100 4h2v4h-4v-2a2 2 0 10-4 0v2H6v-4h2a2 2 0 100-4H6V6h4z',
  jvm: 'M5 9h11v5a5 5 0 01-5 5h-1a5 5 0 01-5-5zM16 11h2a2 2 0 010 4h-2M8 3v3M11 3v3M14 3v3',
  servers: 'M4 4h16v6H4zM4 14h16v6H4zM8 7h.01M8 17h.01',
  compass: 'M12 21a9 9 0 100-18 9 9 0 000 18zM15.5 8.5l-2 5-5 2 2-5z',
  addBox: 'M4 4h16v16H4zM12 8v8M8 12h8',
  competitive: 'M8 21h8M12 17v4M7 4h10v5a5 5 0 01-10 0zM7 6H4a3 3 0 003 4M17 6h3a3 3 0 01-3 4',
  chart: 'M4 20V10M10 20V4M16 20v-7M22 20H2',
  calendar: 'M4 6h16v14H4zM4 10h16M8 3v4M16 3v4',
  podium: 'M3 21h18M5 21v-6h4v6M10 21V9h4v12M15 21v-9h4v9',
  missions: 'M5 21V4M5 4h12l-2 4 2 4H5',
  pass: 'M4 7a2 2 0 012-2h12a2 2 0 012 2v2a2 2 0 000 4v2a2 2 0 01-2 2H6a2 2 0 01-2-2v-2a2 2 0 000-4zM14 5v12',
  skins: 'M8 3l4 2 4-2 4 3-2.5 4H16v11H8V10H5.5L3 6z',
  gallery: 'M4 5h16v14H4zM4 15l4-4 4 4 3-3 5 5M15 9h.01',
  brush: 'M14 4l6 6-9 9H5v-6zM12 6l6 6',
  sync: 'M7 18a5 5 0 01-.5-9.97A6 6 0 0118 8.5 4.5 4.5 0 0117.5 18H7z',
  clock: 'M12 21a9 9 0 100-18 9 9 0 000 18zM12 7v5l3 2',
  tools: 'M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h6v6h-6z',
  support: 'M4 14v-3a8 8 0 0116 0v3M4 14a2 2 0 002 2h1v-5H6a2 2 0 00-2 2zM20 14a2 2 0 01-2 2h-1v-5h1a2 2 0 012 2zM17 16v1a3 3 0 01-3 3h-2',
  chat: 'M4 5h16v11H9l-5 4z',
  crash: 'M12 9v4M12 17h.01M10.3 4l-8 14a2 2 0 001.7 3h16a2 2 0 001.7-3l-8-14a2 2 0 00-3.4 0z',
  notes: 'M6 3h9l4 4v14H6zM14 3v5h5M9 13h7M9 17h5',
  video: 'M4 6h12v12H4zM16 10l5-3v10l-5-3',
  heart: 'M12 20s-7-4.4-7-10a4 4 0 017-2.6A4 4 0 0119 10c0 5.6-7 10-7 10z',
  accounts: 'M9 11a4 4 0 100-8 4 4 0 000 8zM3 21v-1a6 6 0 0112 0v1M16 3.1a4 4 0 010 7.8M21 21v-1a6 6 0 00-4-5.7',
  settings: 'M12 9a3 3 0 100 6 3 3 0 000-6zM19.4 15a1.7 1.7 0 00.3 1.8l.1.1a2 2 0 11-2.8 2.8l-.1-.1a1.7 1.7 0 00-1.8-.3 1.7 1.7 0 00-1 1.5V21a2 2 0 01-4 0v-.1a1.7 1.7 0 00-1.1-1.5 1.7 1.7 0 00-1.8.3l-.1.1a2 2 0 11-2.8-2.8l.1-.1a1.7 1.7 0 00.3-1.8 1.7 1.7 0 00-1.5-1H3a2 2 0 010-4h.1a1.7 1.7 0 001.5-1.1 1.7 1.7 0 00-.3-1.8l-.1-.1a2 2 0 112.8-2.8l.1.1a1.7 1.7 0 001.8.3H9a1.7 1.7 0 001-1.5V3a2 2 0 014 0v.1a1.7 1.7 0 001 1.5 1.7 1.7 0 001.8-.3l.1-.1a2 2 0 112.8 2.8l-.1.1a1.7 1.7 0 00-.3 1.8V9a1.7 1.7 0 001.5 1H21a2 2 0 010 4h-.1a1.7 1.7 0 00-1.5 1z',
  info: 'M12 21a9 9 0 100-18 9 9 0 000 18zM12 11v5M12 8h.01',
  legal: 'M12 3l8 3v6c0 4.5-3.4 8.3-8 9-4.6-.7-8-4.5-8-9V6z',
} as const

export interface NavDest {
  id: string
  icon: string
  /** Adresse, requête comprise (`/servers?tab=catalog`). */
  to: string
  /** Pastille rouge : ce qui attend une lecture. */
  badge?: 'support'
  /** Nombre affiché à droite du libellé. */
  count?: 'instances'
  /** Mis en avant dans la barre (dégradé, reflet) : Soutenir. */
  featured?: boolean
}

const d = (id: string, icon: string, to: string, extra: Partial<NavDest> = {}): NavDest => ({ id, icon, to, ...extra })

/** Les configurations Java vivent sous Instances et sous Outils : une seule entrée. */
const JVM = d('jvm', I.jvm, '/jvm')

/**
 * Les écrans, chacun suivi de ses raccourcis, dans l'ordre de l'éditeur.
 *
 * Un raccourci ne mène jamais là où l'écran mène déjà (l'onglet d'arrivée :
 * « Mes serveurs », « Historique », « Mes skins »…) — il ferait doublon avec
 * la ligne de tête du menu au survol.
 */
export const NAV_TREE: { dest: NavDest; children: NavDest[] }[] = [
  { dest: d('home', I.home, '/home'), children: [] },
  {
    dest: d('instances', I.instances, '/instances', { count: 'instances' }),
    children: [d('mods', I.mods, '/mods'), JVM],
  },
  {
    dest: d('servers', I.servers, '/servers'),
    children: [d('serversCatalog', I.compass, '/servers?tab=catalog'), d('serversAdd', I.addBox, '/servers?tab=add')],
  },
  {
    dest: d('competitive', I.competitive, '/competitive'),
    children: [
      d('compStats', I.chart, '/competitive?view=stats'),
      d('season', I.calendar, '/competitive?view=season'),
      d('leaderboard', I.podium, '/competitive?view=leaderboard'),
    ],
  },
  { dest: d('missions', I.missions, '/missions'), children: [d('pass', I.pass, '/missions/pass')] },
  {
    dest: d('skins', I.skins, '/skins'),
    children: [d('skinCatalog', I.gallery, '/skins/catalog'), d('skinEditor', I.brush, '/skins/editor')],
  },
  {
    dest: d('tools', I.tools, '/features'),
    children: [d('sync', I.sync, '/sync'), d('stats', I.clock, '/stats'), JVM],
  },
  {
    dest: d('support', I.support, '/support', { badge: 'support' }),
    children: [
      d('supportAsk', I.chat, '/support?new=question'),
      d('crashes', I.crash, '/support?tab=crashes'),
      d('patchNotes', I.notes, '/support?tab=patchNotes'),
      d('videos', I.video, '/support?tab=videos'),
    ],
  },
  { dest: d('plans', I.heart, '/plans', { featured: true }), children: [] },
  { dest: d('account', I.accounts, '/login'), children: [] },
  { dest: d('settings', I.settings, '/settings'), children: [d('information', I.info, '/information'), d('legal', I.legal, '/legal')] },
]

/** Tout le catalogue à plat, écrans et raccourcis. */
export const NAV: Record<string, NavDest> = Object.fromEntries(
  NAV_TREE.flatMap(({ dest, children }) => [dest, ...children]).map((x) => [x.id, x]),
)

/** Les raccourcis d'un écran (vide pour un raccourci ou un écran sans). */
export function childrenOf(id: string): NavDest[] {
  return NAV_TREE.find((n) => n.dest.id === id)?.children ?? []
}

/** L'écran sous lequel vit un raccourci. */
export function parentOf(id: string): NavDest | null {
  return NAV_TREE.find((n) => n.children.some((c) => c.id === id))?.dest ?? null
}

export const RAIL_ICONS = {
  expand: 'M4 4h16v16H4zM9 4v16M14 10l2 2-2 2',
  collapse: 'M4 4h16v16H4zM9 4v16M16 10l-2 2 2 2',
  edit: 'M4 20h4L19 9l-4-4L4 16zM13.5 6.5l4 4',
  pin: 'M9 4h6l-1 5 3 3H7l3-3zM12 15v5',
  grip: 'M9 6h.01M9 12h.01M9 18h.01M15 6h.01M15 12h.01M15 18h.01',
  close: 'M6 6l12 12M18 6L6 18',
  up: 'M12 19V5M6 11l6-6 6 6',
  down: 'M12 5v14M6 13l6 6 6-6',
  check: 'M5 12.5l4.5 4.5L19 7',
  plus: 'M12 5v14M5 12h14',
  arrow: 'M9 6l6 6-6 6',
} as const

/** Une adresse est l'écran courant : même chemin, et sa requête est dedans. */
export function isActive(to: string, pathname: string, search: string): boolean {
  const [path, query] = to.split('?')
  if (path !== pathname) return false
  return !query || new URLSearchParams(search).toString().includes(query)
}
