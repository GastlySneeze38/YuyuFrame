import { useEffect, useRef, useState } from 'react'
import { animate, motion, useMotionValue, useMotionValueEvent, useScroll, useTransform } from 'framer-motion'
import { bannerBackground } from '@/lib/profileBanners'

/** Hauteur de l'en-tête déplié : le bandeau (96) et ce qui dépasse de la tête. */
const OPEN = 144
/** Bandeau replié. */
const BANNER_OPEN = 96
const BANNER_SHUT = 60
/** Place gardée sous l'en-tête replié : le bandeau et un peu d'air. */
const SHUT_SPACE = BANNER_SHUT + 10
/** Défilement au-delà duquel l'en-tête se replie (en entier). */
const COLLAPSE_AT = 6
/** …et en deçà duquel il se déplie de nouveau. */
const COLLAPSE_BACK = 1
/** Durée du repli ou du dépli. */
const ANIM_MS = 320
/** Sans événement de molette ou de doigt depuis ce délai, le suivant est un
 *  nouveau geste (un cran de souris, ou un glissé qui recommence). */
const GESTURE_QUIET_MS = 250

/**
 * La mise en page d'une fiche de profil (celle d'un ami, la mienne) : un
 * en-tête qui reste en haut et se replie quand on fait défiler.
 *
 * Déplié : la bannière, la tête à cheval dessus, la bulle de statut à côté,
 * le pseudo en grand dessous. Dès qu'on défile, d'un seul mouvement, la bannière rapetisse, la tête
 * rétrécit et remonte dans la bannière, la bulle s'efface dès les premiers
 * pixels, et le pseudo réapparaît à droite de la petite tête — le grand, lui,
 * passe sous l'en-tête avec le reste.
 *
 * L'en-tête est posé PAR-DESSUS la zone qui défile (et non au-dessus d'elle) :
 * sa hauteur change pendant qu'on défile, et s'il poussait le contenu, chaque
 * pixel de défilement redimensionnerait la zone qui défile — elle tremblerait.
 */
export function ProfileLayout({ banner, accent, color, corner, avatar, bubble, name, nameExtra, beforeName, loading = false, children }: {
  banner: string | null
  accent: string | null
  /** Couleur du bandeau sans bannière (celle du statut). */
  color: string
  /** En haut à droite : le menu « … », le bouton de bannière. */
  corner?: React.ReactNode
  /** La tête, à 72 px. */
  avatar: React.ReactNode
  /** La bulle de statut (ou le champ pour l'écrire). */
  bubble?: React.ReactNode
  name: string
  /** À côté du grand pseudo (mon code ami…). */
  nameExtra?: React.ReactNode
  /** Entre l'en-tête et le pseudo (le choix de bannière, déplié). */
  beforeName?: React.ReactNode
  /**
   * La fiche n'est pas encore arrivée : le bandeau est un squelette, et la
   * vraie bannière arrivera en fondu. Un squelette qui se voit comme tel —
   * en retrait des bords, coins arrondis, onde qui passe : une bannière,
   * elle, va toujours d'un bord à l'autre. Sans ça, la couleur du statut
   * passait pour la bannière, puis changeait sous les yeux.
   */
  loading?: boolean
  children: React.ReactNode
}) {
  // Fondu seulement quand la bannière remplace le squelette sous nos yeux :
  // une fiche déjà connue (gardée pour la session) s'affiche d'un coup.
  const [fadeBanner, setFadeBanner] = useState(false)
  const wasLoading = useRef(loading)
  useEffect(() => {
    if (wasLoading.current && !loading) setFadeBanner(true)
    wasLoading.current = loading
  }, [loading])
  const scroller = useRef<HTMLDivElement>(null)
  const { scrollY } = useScroll({ container: scroller })
  // L'en-tête n'a que deux états (2026-12-04) : dès qu'on descend de quelques
  // pixels il se replie en entier, revenu tout en haut il se déplie en entier.
  // Suivre le défilement pixel par pixel laissait un en-tête à moitié replié
  // quand la fiche ne défilait pas assez pour aller au bout.
  // Le seuil de retour est plus bas que celui de départ : sans cet écart,
  // un défilement qui hésite autour du seuil ferait battre l'en-tête.
  const progress = useMotionValue(0)
  const collapsed = useRef(false)
  const setCollapsed = (next: boolean) => {
    if (next === collapsed.current) return
    collapsed.current = next
    animate(progress, next ? 1 : 0, { duration: ANIM_MS / 1000, ease: [0.23, 1, 0.32, 1] })
  }
  // Barre de défilement, clavier : on suit la position. Pas après un geste de
  // molette ou de doigt : arrivé en haut par lui, c'est le geste SUIVANT qui
  // redéplie (sinon le contenu redescendrait pendant qu'on le fait remonter,
  // le même double mouvement qu'à la descente).
  const lastGesture = useRef(0)
  /** Le dernier geste était-il une molette ou un doigt (et pas le clavier ou
   *  la barre de défilement) ? Le défilement doux du navigateur arrive en
   *  haut bien après le cran : un délai ne suffit pas à le reconnaître. */
  const byGesture = useRef(false)
  useMotionValueEvent(scrollY, 'change', (y) => {
    if (y > COLLAPSE_AT) setCollapsed(true)
    else if (y <= COLLAPSE_BACK && !byGesture.current) setCollapsed(false)
  })
  // Molette et doigt : tout en haut, le premier geste vers le bas ne fait QUE
  // replier l'en-tête (le contenu remonte déjà avec lui ; défiler en plus
  // l'emmenait deux fois plus loin), et replié tout en haut, un NOUVEAU geste
  // vers le haut le redéplie — celui qui vient d'y ramener s'arrête là.
  // Un geste de pavé tactile ou de doigt est une rafale d'événements : ce qui
  // en reste pendant l'animation est avalé, sinon il défilerait en même temps.
  useEffect(() => {
    const el = scroller.current
    if (!el) return
    const atTop = () => el.scrollTop <= COLLAPSE_BACK
    let swallowUntil = 0
    const onOther = () => { byGesture.current = false }
    const onWheel = (e: WheelEvent) => {
      byGesture.current = true
      const now = performance.now()
      const newGesture = now - lastGesture.current > GESTURE_QUIET_MS
      lastGesture.current = now
      if (now < swallowUntil) {
        e.preventDefault()
        return
      }
      if (e.deltaY > 0 && !collapsed.current && atTop()) {
        e.preventDefault()
        setCollapsed(true)
        swallowUntil = now + ANIM_MS
      } else if (e.deltaY < 0 && collapsed.current && atTop()) {
        e.preventDefault()
        if (newGesture) {
          setCollapsed(false)
          swallowUntil = now + ANIM_MS
        }
      }
    }
    let touchY: number | null = null
    let startedAtTop = false
    let swallowTouch = false
    const onTouchStart = (e: TouchEvent) => {
      touchY = e.touches[0]?.clientY ?? null
      startedAtTop = atTop()
      swallowTouch = false
    }
    const onTouchMove = (e: TouchEvent) => {
      byGesture.current = true
      lastGesture.current = performance.now()
      if (swallowTouch) {
        e.preventDefault()
        return
      }
      const y = e.touches[0]?.clientY
      if (touchY === null || y === undefined || !atTop()) return
      const dy = touchY - y
      if (dy > 4 && !collapsed.current) {
        e.preventDefault()
        setCollapsed(true)
        swallowTouch = true
      } else if (dy < -4 && collapsed.current && startedAtTop) {
        e.preventDefault()
        setCollapsed(false)
        swallowTouch = true
      }
    }
    el.addEventListener('wheel', onWheel, { passive: false })
    el.addEventListener('touchstart', onTouchStart, { passive: true })
    el.addEventListener('touchmove', onTouchMove, { passive: false })
    // Clavier, barre de défilement (souris) : on suit de nouveau la position.
    el.addEventListener('keydown', onOther)
    el.addEventListener('mousedown', onOther)
    return () => {
      el.removeEventListener('wheel', onWheel)
      el.removeEventListener('touchstart', onTouchStart)
      el.removeEventListener('touchmove', onTouchMove)
      el.removeEventListener('keydown', onOther)
      el.removeEventListener('mousedown', onOther)
    }
  }, []) // eslint-disable-line react-hooks/exhaustive-deps
  const bannerHeight = useTransform(progress, [0, 1], [BANNER_OPEN, BANNER_SHUT])
  const avatarTop = useTransform(progress, [0, 1], [56, 9])
  const avatarLeft = useTransform(progress, [0, 1], [16, 12])
  const avatarScale = useTransform(progress, [0, 1], [1, 0.5])
  const bubbleOpacity = useTransform(progress, [0, 0.35], [1, 0])
  const bubbleEvents = useTransform(progress, (p) => (p > 0.2 ? 'none' : 'auto'))
  const nameOpacity = useTransform(progress, [0.55, 1], [0, 1])
  const nameX = useTransform(progress, [0.55, 1], [-10, 0])
  // Le grand pseudo part pendant que le petit arrive : un seul à la fois.
  const bigNameOpacity = useTransform(progress, [0, 0.5], [1, 0])
  const bigNameEvents = useTransform(progress, (p) => (p > 0.5 ? 'none' : 'auto'))
  const shadow = useTransform(progress, [0.85, 1], [0, 1])
  // Le contenu remonte sous l'en-tête replié : la place réservée passe de
  // l'en-tête déplié au replié, et la ligne du grand pseudo se referme. Sa
  // hauteur est mesurée (elle dépend de ce qu'on met à côté du pseudo).
  const bigNameRow = useRef<HTMLDivElement>(null)
  const bigNameH = useRef(0)
  useEffect(() => {
    const row = bigNameRow.current
    if (!row) return
    const measure = () => { bigNameH.current = row.offsetHeight }
    measure()
    const observer = new ResizeObserver(measure)
    observer.observe(row)
    return () => observer.disconnect()
  }, [])
  const topSpace = useTransform(progress, (p) => OPEN - (OPEN - SHUT_SPACE) * p)
  const bigNameHeight = useTransform(progress, (p) => (p === 0 ? 'auto' : bigNameH.current * (1 - p)))
  const bottomSpace = useTransform(progress, (p) => (OPEN - SHUT_SPACE + bigNameH.current) * p)

  return (
    <div className="relative h-full">
      {/* `overflow-anchor: none` : quand la place du haut rétrécit, le
          navigateur corrigerait le défilement pour garder le contenu en vue,
          le ramènerait à 0, et l'en-tête se redéplierait aussitôt. */}
      <div ref={scroller} className="h-full overflow-y-auto [overflow-anchor:none]">
        <div className="flex min-h-full flex-col">
          {/* La place de l'en-tête : celle du déplié, celle du replié une
              fois replié — le contenu remonte avec lui. */}
          <motion.div className="shrink-0" style={{ height: topSpace }} />
          {beforeName}
          {/* Replié, le pseudo est dans l'en-tête : le grand s'efface et sa
              ligne se referme, plutôt que de se répéter juste dessous. */}
          <motion.div className="shrink-0 overflow-hidden" style={{ height: bigNameHeight }}>
            <motion.div
              ref={bigNameRow}
              className="flex items-center gap-2 px-4 pt-1"
              style={{ opacity: bigNameOpacity, pointerEvents: bigNameEvents }}
            >
              <p className="min-w-0 truncate text-[20px] font-black leading-tight">{name}</p>
              {nameExtra}
            </motion.div>
          </motion.div>
          {children}
          {/* Ce que le contenu a gagné en remontant, rendu en bas : la hauteur
              totale ne change pas, donc la position de défilement non plus.
              Sans ça, une fiche à peine plus haute que l'écran ne défilerait
              plus une fois repliée, reviendrait en haut, et l'en-tête se
              redéplierait de lui-même. */}
          <motion.div className="shrink-0" style={{ height: bottomSpace }} />
        </div>
      </div>

      {/* L'en-tête, par-dessus. Seuls ses éléments actifs captent la souris. */}
      <div className="pointer-events-none absolute inset-x-0 top-0 z-20" style={{ height: OPEN }}>
        <motion.div className="absolute inset-x-0 top-0 overflow-hidden" style={{ height: bannerHeight }}>
          {loading ? (
            <div className="skeleton skeleton-strong absolute inset-x-2 bottom-1 top-2 !rounded-xl" />
          ) : (
            <>
              <div className={`absolute inset-0 ${fadeBanner ? 'banner-in' : ''}`} style={{ background: bannerBackground(banner, color) }} />
              <div className="absolute inset-0 bg-[radial-gradient(70%_100%_at_85%_0%,rgba(255,255,255,0.14),transparent)]" />
            </>
          )}
          {/* Replié, un voile sombre pour lire le pseudo sur n'importe quelle bannière. */}
          <motion.div className="absolute inset-0 bg-gradient-to-r from-black/55 via-black/25 to-transparent" style={{ opacity: shadow }} />
          {accent && <div className="absolute inset-x-0 bottom-0 h-[3px]" style={{ background: accent }} />}
        </motion.div>
        <motion.div className="absolute inset-x-0 top-0 shadow-[0_10px_24px_rgba(0,0,0,0.45)]" style={{ height: bannerHeight, opacity: shadow }} />

        {bubble && (
          <motion.div className="absolute left-[100px] right-4 top-[80px] flex" style={{ opacity: bubbleOpacity, pointerEvents: bubbleEvents }}>
            {bubble}
          </motion.div>
        )}

        <motion.div
          className="pointer-events-auto absolute rounded-[30%] bg-[rgb(var(--bg-card))] p-1.5"
          style={{ top: avatarTop, left: avatarLeft, scale: avatarScale, transformOrigin: 'top left' }}
        >
          {avatar}
        </motion.div>

        <motion.div className="absolute left-[64px] right-14 top-0 flex items-center" style={{ height: BANNER_SHUT, opacity: nameOpacity, x: nameX }}>
          <span className="truncate text-[16px] font-black text-white [text-shadow:0_1px_6px_rgba(0,0,0,0.6)]">{name}</span>
        </motion.div>

        {corner && <div className="pointer-events-auto absolute right-2 top-2 z-30">{corner}</div>}
      </div>
    </div>
  )
}
