import { useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { createPortal } from 'react-dom'
import { useLocation, useNavigate } from 'react-router-dom'
import { useT } from '@/i18n'
// Les paysages de l'écran de premier démarrage, en petite version pour la
// ligne « Soutenir » (480 px de large, ~13 Ko les deux, contre 430 Ko pour
// les originaux) : la ligne fait 200 px, même sur un écran haute densité.
import sceneOverworld from '@/assets/rail/overworld.webp'
import sceneNether from '@/assets/rail/nether.webp'
import { NAV, RAIL_ICONS, childrenOf, isActive, type NavDest } from '@/components/nav/navCatalog'
import { FLYOUT_DELAY_MS, entryKey, hasItem, useNavLayout, type NavEntry } from '@/stores/useNavLayout'
import { useCosmetics } from '@/stores/useCosmetics'

/** Un cadeau, pour la ligne du calendrier de l'avent : aucune autre entrée ne l'a. */
const ADVENT_ICON = 'M4 10h16v10H4zM3 7h18v3H3zM12 7v13M12 7c-1.5-3-5-3.5-5-1.2C7 7 9 7 12 7zM12 7c1.5-3 5-3.5 5-1.2C17 7 15 7 12 7z'

/**
 * Rail de navigation de l'accueil PC (2026-11-21, à la place de la barre du
 * bas). Fermé : des icônes seules, 64 px. Ouvert : le nom de chaque écran,
 * rangé par groupe.
 *
 * Personnalisable (2026-12-02) : ce qu'il montre, dans quel ordre, en haut ou
 * dans le pied, et ses titres de groupe viennent de `stores/useNavLayout.ts`,
 * composé sur la page `/navbar` (`pages/NavbarSettings.tsx`, ouverte par le
 * crayon de l'en-tête ou un clic droit sur le rail, qui y affiche ce même rail
 * en direct). Le catalogue de tout ce qu'on peut y mettre est
 * `components/nav/navCatalog.ts`.
 *
 * Menu au survol : survoler un écran qui a des raccourcis (onglets,
 * sous-écrans) ouvre à côté du rail un panneau qui les liste, chacun
 * épinglable seul dans la barre. Il s'ouvre après une courte attente au
 * premier survol (réglable), puis passe d'un écran à l'autre sans attente ;
 * il reste ouvert le temps de déplacer la souris jusqu'à lui.
 *
 * Le bloc « instance prête à lancer » du bas a été retiré le 2026-12-02 : il
 * doublait le bouton Jouer de l'accueil, juste à côté.
 *
 * Petites fenêtres (2026-11-28) — la fenêtre descend à 900 × 560 :
 * - En hauteur, trois étages : le bouton d'ouverture en haut, le pied
 *   toujours visible, et le milieu qui défile sans barre, fondu aux deux
 *   bords. Sous 720 px de haut, les lignes se resserrent.
 * - En largeur, sous `WIDE`, le rail ouvert passe par-dessus le contenu
 *   (ombre, voile qui le referme au clic, Échap) et cette ouverture n'est
 *   pas gardée.
 */

const OPEN_KEY = 'yf.homeRail.open'

/** Largeur à partir de laquelle le rail ouvert pousse l'accueil au lieu de le recouvrir. */
const WIDE = '(min-width: 1180px)'

/** Temps laissé à la souris pour rejoindre le menu au survol. */
const CLOSE_GRACE_MS = 220

function readOpen(): boolean {
  try { return localStorage.getItem(OPEN_KEY) === '1' } catch { return false }
}

function useWide(): boolean {
  const [wide, setWide] = useState(() => window.matchMedia(WIDE).matches)
  useEffect(() => {
    const query = window.matchMedia(WIDE)
    const update = () => setWide(query.matches)
    query.addEventListener('change', update)
    return () => query.removeEventListener('change', update)
  }, [])
  return wide
}

function Icon({ d, small = false }: { d: string; small?: boolean }) {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.8} strokeLinecap="round" strokeLinejoin="round" className={`${small ? 'h-4 w-4' : 'h-5 w-5'} flex-shrink-0`}>
      <path d={d} />
    </svg>
  )
}

/** Masque du rail qui défile : efface les bords qui continuent. */
function railMask(above: boolean, below: boolean): string | undefined {
  if (!above && !below) return undefined
  const top = above ? 'transparent 0, black 28px' : 'black 0'
  const bottom = below ? 'black calc(100% - 56px), transparent calc(100% - 14px)' : 'black 100%'
  return `linear-gradient(to bottom, ${top}, ${bottom})`
}

/** Le menu au survol : quel écran, et où l'accrocher. */
interface Flyout {
  id: string
  top: number
  left: number
}

/**
 * L'intention de survol : une attente avant la première ouverture (passer
 * la souris sur le rail ne doit pas tout ouvrir), aucune ensuite d'un écran
 * à l'autre, et un délai de grâce à la sortie pour rejoindre le menu.
 */
function useFlyout(delayMs: number, enabled: boolean) {
  const [flyout, setFlyout] = useState<Flyout | null>(null)
  const openTimer = useRef<number | undefined>(undefined)
  const closeTimer = useRef<number | undefined>(undefined)
  const current = useRef<Flyout | null>(null)
  current.current = flyout

  const clear = () => {
    window.clearTimeout(openTimer.current)
    window.clearTimeout(closeTimer.current)
  }
  const close = useCallback(() => {
    clear()
    setFlyout(null)
  }, [])
  const closeSoon = () => {
    window.clearTimeout(closeTimer.current)
    closeTimer.current = window.setTimeout(() => setFlyout(null), CLOSE_GRACE_MS)
  }

  const enterItem = (id: string, el: HTMLElement, railRight: number) => {
    if (!enabled) return
    window.clearTimeout(openTimer.current)
    if (childrenOf(id).length === 0) {
      closeSoon()
      return
    }
    window.clearTimeout(closeTimer.current)
    const next = { id, top: el.getBoundingClientRect().top - 6, left: railRight + 8 }
    if (current.current) setFlyout(next)
    else openTimer.current = window.setTimeout(() => setFlyout(next), delayMs)
  }
  const leaveItem = () => {
    window.clearTimeout(openTimer.current)
    closeSoon()
  }
  const enterPanel = () => window.clearTimeout(closeTimer.current)

  useEffect(() => clear, [])
  useEffect(() => { if (!enabled) close() }, [enabled, close])

  return { flyout, enterItem, leaveItem, enterPanel, leavePanel: closeSoon, close }
}

export function HomeRail({ supportBadge, instanceCount }: {
  supportBadge: number
  instanceCount: number
}) {
  const t = useT()
  const navigate = useNavigate()
  const { pathname, search } = useLocation()
  const wide = useWide()
  const top = useNavLayout((s) => s.top)
  const bottom = useNavLayout((s) => s.bottom)
  const prefs = useNavLayout((s) => s.prefs)
  const advent = useCosmetics((s) => (s.advent && s.advent.today <= s.advent.closes_on ? s.advent : null))
  const adventReady = advent?.boxes.filter((b) => b.state === 'ready').length ?? 0
  const navRef = useRef<HTMLElement>(null)
  const scrollRef = useRef<HTMLDivElement>(null)

  // Reste-t-il de quoi descendre ? Relu au défilement, quand la fenêtre ou
  // la barre change de taille, et quand son contenu change.
  const [moreBelow, setMoreBelow] = useState(false)
  const [moreAbove, setMoreAbove] = useState(false)
  const measure = useCallback(() => {
    const el = scrollRef.current
    if (!el) return
    setMoreBelow(el.scrollTop + el.clientHeight < el.scrollHeight - 4)
    setMoreAbove(el.scrollTop > 4)
  }, [])
  useEffect(() => {
    const el = scrollRef.current
    if (!el) return
    measure()
    const ro = new ResizeObserver(measure)
    ro.observe(el)
    for (const child of Array.from(el.children)) ro.observe(child)
    return () => ro.disconnect()
  }, [measure, top, bottom, prefs.compact, prefs.subLinks])

  // Grand écran : le choix de l'utilisateur, gardé. Petit écran : une
  // ouverture d'un moment, par-dessus le contenu, jamais gardée.
  const [pinned, setPinned] = useState(readOpen)
  const [peek, setPeek] = useState(false)
  const open = wide ? pinned : peek
  const overlay = !wide && peek
  const fly = useFlyout(FLYOUT_DELAY_MS[prefs.delay], prefs.flyout)
  const customize = () => go('/navbar')

  // Au-dessus de l'accueil tant qu'il est ouvert par-dessus, et jusqu'à la
  // fin de sa fermeture : sinon les panneaux le traverseraient en se repliant.
  const [raised, setRaised] = useState(false)
  useEffect(() => { if (overlay) setRaised(true) }, [overlay])

  // Revenir en grand écran referme l'ouverture d'un moment.
  useEffect(() => { if (wide) { setPeek(false); setRaised(false) } }, [wide])
  useEffect(() => {
    if (!overlay && !fly.flyout) return
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== 'Escape') return
      if (fly.flyout) fly.close()
      else setPeek(false)
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [overlay, fly])

  const toggle = () => {
    fly.close()
    if (!wide) { setPeek((p) => !p); return }
    setPinned((o) => {
      try { localStorage.setItem(OPEN_KEY, o ? '0' : '1') } catch { /* stockage refusé : l'état reste pour la session */ }
      return !o
    })
  }
  const go = (to: string) => {
    fly.close()
    setPeek(false)
    navigate(to)
  }

  const badgeOf = (dest: NavDest) => (prefs.badges && dest.badge === 'support' ? supportBadge : 0)
  const countOf = (dest: NavDest) => (prefs.badges && dest.count === 'instances' ? instanceCount : undefined)

  const renderEntry = (entry: NavEntry, index: number) => {
    if (entry.kind === 'group') {
      const label = entry.label ?? (entry.key ? t(`navbar.groups.${entry.key}`) : '')
      return <Group key={entryKey(entry)} open={open} label={label} first={index === 0} compact={prefs.compact} />
    }
    const dest = NAV[entry.id]
    if (!dest) return null
    const subs = childrenOf(dest.id)
    return (
      <div key={entryKey(entry)} className="contents">
        <RailItem
          open={open}
          compact={prefs.compact}
          icon={dest.icon}
          label={t(`navbar.items.${dest.id}`)}
          active={isActive(dest.to, pathname, search)}
          hovered={fly.flyout?.id === dest.id}
          hasMenu={prefs.flyout && subs.length > 0}
          featured={dest.featured}
          badge={badgeOf(dest)}
          count={countOf(dest)}
          onClick={() => go(dest.to)}
          onEnter={(el) => fly.enterItem(dest.id, el, navRef.current?.getBoundingClientRect().right ?? 64)}
          onLeave={fly.leaveItem}
        />
        {prefs.subLinks && subs.length > 0 && (
          <SubLinks open={open} onGo={go} links={subs.map((s) => ({ label: t(`navbar.items.${s.id}`), to: s.to }))} />
        )}
      </div>
    )
  }

  return (
    // La place que le rail prend dans la page : 64 px, ou 232 px quand il
    // est ouvert sur grand écran. Sur petit écran elle reste à 64 px et le
    // rail ouvert déborde par-dessus l'accueil.
    // Ouvert par-dessus, il passe au-dessus de tout l'accueil : les
    // poignées des panneaux Mods et Packs (`shelf/shared.tsx`, z-50) le
    // traversaient. Fermé, il reste à plat, sous le voile des panneaux.
    <div className={`relative flex-shrink-0 transition-[width] duration-300 ease-[cubic-bezier(.2,.8,.2,1)] ${wide && open ? 'w-[232px]' : 'w-16'} ${overlay || raised ? 'z-[60]' : ''}`}>
      {/* Voile du rail ouvert par-dessus : un clic à côté le referme. */}
      <div
        aria-hidden
        onClick={() => setPeek(false)}
        className={`fixed inset-0 z-30 bg-black/40 transition-opacity duration-200 ${overlay ? 'opacity-100' : 'pointer-events-none opacity-0'}`}
      />
      <nav
        ref={navRef}
        onContextMenu={(e) => { e.preventDefault(); customize() }}
        onTransitionEnd={(e) => { if (e.target === e.currentTarget && e.propertyName === 'width' && !overlay) setRaised(false) }}
        className={`absolute inset-y-0 left-0 z-40 flex flex-col overflow-hidden border-r border-line-soft bg-bg-secondary transition-[width,box-shadow] duration-300 ease-[cubic-bezier(.2,.8,.2,1)] ${open ? 'w-[232px]' : 'w-16'} ${overlay ? 'shadow-[12px_0_40px_rgba(0,0,0,0.5)]' : ''}`}
      >
        {/* Toute la barre défile d'un seul tenant, sans barre de défilement :
            une petite flèche en bas dit qu'il reste de quoi descendre. */}
        <div
          ref={scrollRef}
          onScroll={() => { fly.close(); measure() }}
          // Fondu des bords qui continuent : la liste s'efface sur 56 px en
          // bas (et 28 px en haut une fois descendue) au lieu d'être coupée
          // net. Les 14 derniers pixels du bas sont vides : la flèche s'y
          // pose sans chevaucher une icône.
          style={{ maskImage: railMask(moreAbove, moreBelow), WebkitMaskImage: railMask(moreAbove, moreBelow) }}
          className="flex min-h-0 flex-1 flex-col overflow-y-auto overflow-x-hidden py-3 [scrollbar-width:none] [@media(max-height:720px)]:py-2 [&::-webkit-scrollbar]:hidden"
        >
        <div className="relative flex-shrink-0">
          <RailItem
            open={open}
            compact={prefs.compact}
            icon={RAIL_ICONS[open ? 'collapse' : 'expand']}
            label={open ? t('home.rail.collapse') : t('home.rail.expand')}
            onClick={toggle}
            onEnter={() => fly.leaveItem()}
          >
            <span className="font-semibold text-white">YuyuFrame</span>
          </RailItem>
          {/* Personnaliser : à droite de l'en-tête, rail ouvert. Fermé, le
              clic droit sur le rail ouvre le même éditeur. */}
          <button
            onClick={customize}
            title={t('navbar.customize')}
            aria-label={t('navbar.customize')}
            tabIndex={open ? 0 : -1}
            className={`absolute right-4 top-1/2 flex h-7 w-7 -translate-y-1/2 items-center justify-center rounded-lg text-[rgba(255,255,255,0.45)] transition-[opacity,background-color,color,transform] duration-150 hover:bg-[rgba(255,255,255,0.08)] hover:text-white active:scale-[0.94] ${open ? 'opacity-100 delay-100' : 'pointer-events-none opacity-0'}`}
          >
            <Icon d={RAIL_ICONS.edit} small />
          </button>
        </div>

        {/* Le calendrier de l'avent : une ligne de saison, posée d'office en
            tête tant qu'un calendrier est ouvert, hors de la barre de chacun
            (rien à ranger, et elle disparaît seule après les fêtes). Le
            chiffre : les cases à ouvrir. */}
        {advent && (
          <div className="flex flex-col pt-1.5">
            <RailItem
              open={open}
              compact={prefs.compact}
              icon={ADVENT_ICON}
              label={t('navbar.items.advent')}
              seasonal
              active={isActive('/advent', pathname, search)}
              count={prefs.badges ? adventReady : undefined}
              onClick={() => go('/advent')}
              onEnter={() => fly.leaveItem()}
            />
          </div>
        )}

        <div className="flex flex-col pt-1.5">{top.map(renderEntry)}</div>

        {/* Le pied (vide par défaut) : après un filet, et il défile avec le reste. */}
        {bottom.length > 0 && <div className="mx-4 my-2 h-px flex-shrink-0 bg-line-soft" />}
        {bottom.map((e, i) => renderEntry(e, i + 1))}
        </div>

        {/* Il reste de quoi descendre : une flèche à demi transparente, posée
            dans le bas déjà effacé de la liste, sans barre. Un clic descend
            d'un cran. */}
        {/* Le bas qui continue tombe dans le noir, plus sombre que le fond du
            rail : le contraste dit « ça descend », et la flèche s'y lit. */}
        <div
          aria-hidden
          className={`pointer-events-none absolute inset-x-0 bottom-0 h-16 bg-gradient-to-t from-black via-black/70 to-transparent transition-opacity duration-200 ${moreBelow ? 'opacity-100' : 'opacity-0'}`}
        />
        <button
          aria-hidden
          tabIndex={-1}
          onClick={() => scrollRef.current?.scrollBy({ top: 160, behavior: 'smooth' })}
          className={`absolute bottom-1.5 left-1/2 flex h-7 w-10 -translate-x-1/2 items-center justify-center rounded-full text-white transition-[opacity,transform] duration-200 active:scale-[0.92] ${moreBelow ? 'opacity-75 hover:opacity-100' : 'pointer-events-none opacity-0'}`}
        >
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2.4} strokeLinecap="round" strokeLinejoin="round" className="h-6 w-6 drop-shadow-[0_1px_2px_rgba(0,0,0,0.9)]">
            <path d="M6 9l6 6 6-6" />
          </svg>
        </button>
      </nav>

      {fly.flyout && (
        <FlyoutPanel
          key="flyout"
          flyout={fly.flyout}
          onEnter={fly.enterPanel}
          onLeave={fly.leavePanel}
          onGo={go}
        />
      )}
    </div>
  )
}

/**
 * Le menu au survol, accroché à droite du rail en face de l'écran survolé.
 * Il n'est animé qu'à son apparition : d'un écran à l'autre il glisse à sa
 * nouvelle place (transition de `transform`), sans rejouer l'entrée.
 */
function FlyoutPanel({ flyout, onEnter, onLeave, onGo }: {
  flyout: Flyout
  onEnter: () => void
  onLeave: () => void
  onGo: (to: string) => void
}) {
  const t = useT()
  const ref = useRef<HTMLDivElement>(null)
  const dest = NAV[flyout.id]
  const subs = childrenOf(flyout.id)
  const add = useNavLayout((s) => s.add)
  const layoutTop = useNavLayout((s) => s.top)
  const layoutBottom = useNavLayout((s) => s.bottom)
  const layout = { top: layoutTop, bottom: layoutBottom }
  const { pathname, search } = useLocation()
  const [y, setY] = useState(flyout.top)

  // Ne jamais sortir de la fenêtre par le bas.
  useLayoutEffect(() => {
    const h = ref.current?.offsetHeight ?? 0
    setY(Math.max(8, Math.min(flyout.top, window.innerHeight - h - 8)))
  }, [flyout.top, flyout.id])

  if (!dest) return null
  return createPortal(
    <div
      ref={ref}
      onPointerEnter={onEnter}
      onPointerLeave={onLeave}
      role="menu"
      style={{ transform: `translate3d(${flyout.left}px, ${y}px, 0)` }}
      className="rail-flyout fixed left-0 top-0 z-[70] w-[248px] rounded-2xl border border-line bg-bg-card p-1.5 shadow-[0_16px_48px_-12px_rgba(0,0,0,0.75)]"
    >
      {/* L'écran lui-même, en tête : le survol ne doit pas obliger à revenir
          au rail pour l'ouvrir. */}
      <button
        onClick={() => onGo(dest.to)}
        className="group flex w-full items-center gap-2.5 rounded-xl px-3 py-2 text-left transition-colors duration-150 hover:bg-[rgba(255,255,255,0.06)]"
      >
        <span className="text-[rgb(var(--accent-text))]"><Icon d={dest.icon} small /></span>
        <span className="flex-1 truncate text-[13.5px] font-bold text-white">{t(`navbar.items.${dest.id}`)}</span>
        <span className="text-[rgba(255,255,255,0.35)] transition-transform duration-150 group-hover:translate-x-0.5"><Icon d={RAIL_ICONS.arrow} small /></span>
      </button>
      <div className="mx-2 my-1 h-px bg-line-soft" />
      {subs.map((s) => {
        const pinned = hasItem(layout, s.id)
        const active = isActive(s.to, pathname, search)
        return (
          <div key={s.id} className="group relative flex items-center">
            <button
              role="menuitem"
              onClick={() => onGo(s.to)}
              className={`flex min-w-0 flex-1 items-center gap-2.5 rounded-xl px-3 py-2 pr-10 text-left text-[13px] transition-colors duration-150 ${
                active ? 'bg-[rgb(var(--accent)/0.16)] text-[rgb(var(--accent-text))]' : 'text-[rgba(255,255,255,0.7)] hover:bg-[rgba(255,255,255,0.06)] hover:text-white'
              }`}
            >
              <Icon d={s.icon} small />
              <span className="truncate">{t(`navbar.items.${s.id}`)}</span>
            </button>
            {/* Épingler ce raccourci seul dans la barre. */}
            <button
              onClick={() => add(s.id)}
              disabled={pinned}
              title={pinned ? t('navbar.flyout.pinned') : t('navbar.flyout.pin')}
              aria-label={pinned ? t('navbar.flyout.pinned') : t('navbar.flyout.pin')}
              className={`absolute right-1.5 flex h-7 w-7 items-center justify-center rounded-lg transition-[opacity,background-color,color,transform] duration-150 active:scale-[0.92] ${
                pinned
                  ? 'text-[rgb(var(--accent-text))] opacity-70'
                  : 'text-[rgba(255,255,255,0.45)] opacity-0 hover:bg-[rgba(255,255,255,0.08)] hover:text-white group-hover:opacity-100 focus-visible:opacity-100'
              }`}
            >
              <Icon d={pinned ? RAIL_ICONS.check : RAIL_ICONS.pin} small />
            </button>
          </div>
        )
      })}
    </div>,
    document.body,
  )
}

/**
 * Le titre d'un groupe, rail ouvert. Fermé, la même place porte un court
 * filet : avant, le titre devenait transparent et laissait un trou sans
 * raison entre les icônes.
 */
function Group({ open, label, first = false, compact }: { open: boolean; label: string; first?: boolean; compact: boolean }) {
  return (
    <div className={`relative mx-5 mb-0.5 h-3.5 flex-shrink-0 whitespace-nowrap ${first ? 'mt-0.5' : compact ? 'mt-2' : 'mt-3 [@media(max-height:720px)]:mt-2'}`}>
      <span className={`absolute inset-0 truncate text-[11px] font-semibold uppercase tracking-wider text-[rgba(255,255,255,0.3)] transition-opacity duration-150 ${open ? 'opacity-100 delay-100' : 'opacity-0'}`}>
        {label}
      </span>
      {!first && (
        <span className={`absolute left-0.5 top-1/2 h-px w-5 bg-line-soft transition-opacity duration-150 ${open ? 'opacity-0' : 'opacity-100'}`} />
      )}
    </div>
  )
}

function RailItem({ open, compact, icon, label, onClick, onEnter, onLeave, active, hovered, hasMenu, featured = false, seasonal = false, count, badge = 0, children }: {
  open: boolean
  compact: boolean
  icon: string
  label: string
  onClick: () => void
  onEnter?: (el: HTMLElement) => void
  onLeave?: () => void
  active?: boolean
  /** Son menu au survol est ouvert : la ligne reste éclairée. */
  hovered?: boolean
  /** A un menu au survol : une petite flèche, rail ouvert. */
  hasMenu?: boolean
  /** Mis en avant (Soutenir) : un paysage du jeu qui vit à droite, fondu vers
   *  la gauche, et un cœur plein (`.rail-featured`, index.css). */
  featured?: boolean
  /** Une ligne de saison (calendrier de l'avent) : une neige très fine à
   *  droite (`.rail-advent-snow`, index.css). */
  seasonal?: boolean
  /** Nombre affiché à droite du libellé, panneau ouvert. */
  count?: number
  /** Éléments en attente : pastille rouge. */
  badge?: number
  children?: ReactNode
}) {
  return (
    <button
      onClick={onClick}
      onPointerEnter={(e) => onEnter?.(e.currentTarget)}
      onPointerLeave={onLeave}
      // Le nom au survol quand le rail est fermé et que rien d'autre ne le
      // dit : un écran à menu montre déjà son nom en tête du menu.
      title={open || hasMenu ? undefined : label}
      aria-label={label}
      aria-haspopup={hasMenu ? 'menu' : undefined}
      className={`relative mx-2.5 my-px flex flex-shrink-0 items-center gap-3 overflow-hidden whitespace-nowrap rounded-[10px] px-[12px] text-left ${compact ? 'h-8' : 'h-10 [@media(max-height:720px)]:h-9'} ${
        featured
          ? `rail-featured text-white active:scale-[0.98] ${active ? 'ring-1 ring-white/20' : ''}`
          : `transition-colors duration-150 ${
            active
              ? 'bg-[rgb(var(--accent)/0.18)] text-[rgb(var(--accent-text))]'
              : hovered
                ? 'bg-[rgba(255,255,255,0.06)] text-white'
                : 'text-[rgba(255,255,255,0.55)] hover:bg-[rgba(255,255,255,0.06)] hover:text-white'
          }`
      }`}
    >
      {featured && (
        <span aria-hidden className="rail-scene pointer-events-none absolute inset-0 overflow-hidden rounded-[10px]">
          <img src={sceneOverworld} alt="" draggable={false} decoding="async" className="rail-scene-img rail-scene-a" />
          <img src={sceneNether} alt="" draggable={false} decoding="async" className="rail-scene-img rail-scene-b" />
        </span>
      )}
      {seasonal && <span aria-hidden className="rail-advent-snow pointer-events-none absolute inset-y-0 right-0 w-2/3 rounded-[10px]" />}
      {featured ? (
        <svg viewBox="0 0 24 24" fill="currentColor" className="relative h-5 w-5 flex-shrink-0 text-[#f9a8d4]">
          <path d={icon} />
        </svg>
      ) : (
        <Icon d={icon} />
      )}
      {badge > 0 && !open && (
        <span className="absolute left-[27px] top-[7px] h-2 w-2 rounded-full bg-danger shadow-[0_0_0_2px_rgb(var(--bg-secondary))]" />
      )}
      {/* `relative` : au-dessus du paysage de la ligne mise en avant. */}
      <span className={`relative flex min-w-0 flex-1 items-center gap-2 text-[13.5px] font-medium transition-opacity duration-150 ${open ? 'opacity-100 delay-100' : 'opacity-0'}`}>
        <span className="truncate">{children ?? label}</span>
        {badge > 0 ? (
          <span className="ml-auto rounded-full bg-danger px-1.5 text-[11px] font-bold leading-[18px] text-white">{badge > 9 ? '9+' : badge}</span>
        ) : count != null && count > 0 ? (
          <span className="ml-auto rounded-full bg-[rgb(var(--accent)/0.2)] px-1.5 text-[11px] font-semibold leading-[18px] text-[rgb(var(--accent-text))]">{count}</span>
        ) : hasMenu ? (
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2} strokeLinecap="round" strokeLinejoin="round" className="ml-auto h-3.5 w-3.5 opacity-40"><path d={RAIL_ICONS.arrow} /></svg>
        ) : null}
      </span>
    </button>
  )
}

/** Sous-écrans en étiquettes sous leur écran, panneau ouvert seulement (réglage). */
function SubLinks({ open, links, onGo }: { open: boolean; links: { label: string; to: string }[]; onGo: (to: string) => void }) {
  return (
    <div
      className={`ml-[54px] mr-2.5 flex flex-shrink-0 flex-wrap gap-1 overflow-hidden transition-[max-height,opacity,margin] duration-300 ${open ? 'mb-1.5 max-h-24 opacity-100' : 'mb-0 max-h-0 opacity-0'}`}
      aria-hidden={!open}
    >
      {links.map((l) => (
        <button
          key={l.to}
          tabIndex={open ? 0 : -1}
          onClick={() => onGo(l.to)}
          className="whitespace-nowrap rounded-md bg-[rgba(255,255,255,0.05)] px-2 py-0.5 text-[11.5px] text-[rgba(255,255,255,0.5)] transition-colors duration-150 hover:bg-[rgb(var(--accent)/0.18)] hover:text-[rgb(var(--accent-text))]"
        >
          {l.label}
        </button>
      ))}
    </div>
  )
}
