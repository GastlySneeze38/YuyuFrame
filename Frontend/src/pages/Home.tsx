import { useEffect, useMemo, useRef, useState } from 'react'
import { useNavigate } from 'react-router-dom'
import { AnimatePresence, motion } from 'framer-motion'
import type { Variants } from 'framer-motion'
import { EASE_OUT, SNAP, press, pressIf } from '@/lib/motion'
import { P2P_ENABLED } from '@/config/features'
import { api } from '@/api/client'
import { skinPreview } from '@/lib/skinCache'
import { useStore, useStorePick } from '@/stores/useStore'
import { setLaunchStep, useLaunchStatus } from '@/stores/useLaunchStatus'
import { useSupportWatch } from '@/stores/useSupportWatch'
import { useCrashWatch } from '@/stores/useCrashWatch'
import { loaderColor } from '@/lib/loader'
import { useTauriEvent } from '@/hooks/useTauriEvent'
import { showError, showNotice } from '@/stores/useErrorToast'
import { InstanceSwitchModal } from '@/components/instances/InstanceSwitchModal'
import { WelcomeSequence } from '@/components/home/WelcomeSequence'
import { homeGreeting } from '@/lib/greeting'
import { AccountNotice, HomeBanner, Confetti, useHomeBanner } from '@/components/home/HomeBanner'
import { AdventCard } from '@/components/home/AdventCard'
import { liveAdvent, useCosmetics } from '@/stores/useCosmetics'
import { HomeRail } from '@/components/home/HomeRail'
import { InstanceShelf } from '@/components/home/shelf/InstanceShelf'
import { SyncMark } from '@/components/sync/SyncMark'
import { LaunchTips } from '@/components/home/LaunchTips'
import { LaunchProgress } from '@/components/home/LaunchProgress'
import { HomeShortcuts } from '@/components/home/ChallengeShortcuts'
import { HalloweenButtonFx, HalloweenGround, HalloweenLaunchBurst, HalloweenSky, playHalloweenLaunchSound } from '@/components/home/Halloween'
import { ProCard } from '@/components/home/ProCard'
import { LaunchSweep } from '@/components/home/LaunchSweep'
import { AgentModal, WarningIcon } from '@/components/home/AgentModal'
import { Skyline } from '@/components/home/Skyline'
import { GhastFlight } from '@/components/home/GhastFlight'
import { ServerCard } from '@/components/servers/ServerCard'
import { ServerConfirmModal } from '@/components/servers/ServerConfirmModal'
import { useT } from '@/i18n'
import type { CatalogServer, SavedServer } from '@/api/client'
import { JoinServerModal, type JoinRequest } from '@/components/servers/JoinServerModal'
import { acceptsVersion, homeSuggestions } from '@/lib/homeSuggestions'

// ── Animations d'entrée de l'accueil ────────────────────────────────────────
// Le bloc de lancement monte sous la bannière, puis ses éléments se posent
// l'un après l'autre. Les cartes du pied de page font de même.
//
// Il glissait depuis le bord droit quand il était une colonne latérale ;
// empilé sous la bannière, un mouvement horizontal irait contre la
// disposition et ferait déborder la page le temps de l'animation.

const panelVariants: Variants = {
  initial: { opacity: 0, y: 16 },
  animate: {
    opacity: 1,
    y: 0,
    transition: { duration: 0.4, ease: EASE_OUT, staggerChildren: 0.07, delayChildren: 0.08 },
  },
}

const panelItem: Variants = {
  initial: { opacity: 0, y: 10 },
  animate: { opacity: 1, y: 0, transition: { duration: 0.32, ease: EASE_OUT } },
}

const cardsVariants: Variants = {
  initial: {},
  animate: { transition: { staggerChildren: 0.06, delayChildren: 0.2 } },
}

const cardItem: Variants = {
  initial: { opacity: 0, y: 10 },
  animate: { opacity: 1, y: 0, transition: { duration: 0.34, ease: EASE_OUT } },
}

interface LaunchProgress {
  current: number
  total: number
  message: string
}

/// Plusieurs instances peuvent se lancer en parallèle : chaque événement de
/// lancement porte l'id de son instance, et l'accueil n'affiche que l'état de
/// celle sélectionnée.
interface DownloadProgress extends LaunchProgress {
  instance_id: string
}

/// Ajoute (`value` non nul) ou retire l'entrée d'une instance.
function withEntry<T>(map: Record<string, T>, id: string, value: T | null): Record<string, T> {
  const next = { ...map }
  if (value === null) delete next[id]
  else next[id] = value
  return next
}

/**
 * Les trois cartes montrées à la place des serveurs épinglés, quand il n'y en
 * a aucun.
 *
 * La première annonçait « Sync P2P — en connexion directe, aucun cloud, aucun
 * serveur tiers », et menait à l'écran de synchronisation. Deux problèmes :
 * elle décrivait une technique dont on ne parle pas. Elle dit la même chose
 * que la page des outils ; une carte sans `path` n'emmène nulle part.
 */
function useFeatures(t: ReturnType<typeof useT>) {
  return [
    {
      title: t('home.features.syncTitle'),
      desc: t('home.features.syncDesc'),
      icon: <svg viewBox="0 0 24 24" fill="currentColor" width="1em" height="1em"><path d="M12 4V1L8 5l4 4V6c3.31 0 6 2.69 6 6 0 1.01-.25 1.97-.7 2.8l1.46 1.46C19.54 15.03 20 13.57 20 12c0-4.42-3.58-8-8-8zm0 14c-3.31 0-6-2.69-6-6 0-1.01.25-1.97.7-2.8L5.24 7.74C4.46 8.97 4 10.43 4 12c0 4.42 3.58 8 8 8v3l4-4-4-4v3z" /></svg>,
      path: '/sync',
    },
    {
      title: t('home.features.statsTitle'),
      desc: t('home.features.statsDesc'),
      icon: <svg viewBox="0 0 24 24" fill="currentColor" width="1em" height="1em"><path d="M19 3H5c-1.1 0-2 .9-2 2v14c0 1.1.9 2 2 2h14c1.1 0 2-.9 2-2V5c0-1.1-.9-2-2-2zM9 17H7v-7h2v7zm4 0h-2V7h2v10zm4 0h-2v-4h2v4z" /></svg>,
      path: '/stats',
    },
    {
      title: t('home.features.proTitle'),
      desc: t('home.features.proDesc'),
      icon: <svg viewBox="0 0 24 24" fill="currentColor" width="1em" height="1em"><path d="M12 1L3 5v6c0 5.55 3.84 10.74 9 12 5.16-1.26 9-6.45 9-12V5l-9-4zm0 4l5 2.18V11c0 3.5-2.33 6.79-5 7.93-2.67-1.14-5-4.43-5-7.93V7.18L12 5z" /></svg>,
      // L'association : mène à « Soutenir » (cotisation et dons).
      path: '/plans',
    },
  ] as const
}

/**
 * Ombre décalée du bouton de lancement, au survol.
 *
 * Deux couches pleines posées en biais, façon impression mal calée — mais
 * dans le violet de l'application, pas dans le rose et le mauve de l'exemple
 * qui jureraient avec le reste des écrans. Le décalage reste court (3 puis
 * 6 px) : le bouton est large, une ombre portée plus franche le ferait
 * flotter au-dessus du pied de page.
 *
 * La lueur diffuse du repos est conservée en troisième couche, sinon le
 * bouton perdrait son halo à l'instant où on le survole.
 */
const LAUNCH_HOVER_SHADOW = [
  '3px 3px 0 rgba(139,92,246,0.55)',
  '6px 6px 0 rgb(var(--accent)/0.45)',
  '0 6px 32px rgb(var(--accent)/0.55)',
].join(', ')

/** La même ombre en habillage Halloween : orange puis violet. */
const LAUNCH_HOVER_SHADOW_HALLOWEEN = [
  '3px 3px 0 rgba(255,138,31,0.6)',
  '6px 6px 0 rgba(109,29,92,0.55)',
  '0 6px 32px rgba(255,110,20,0.5)',
].join(', ')

/** Pourcentage à partir duquel on efface le launcher, faute d'agent. */
const HIDE_AT_PERCENT = 90

/** Marges latérales communes à la zone principale et au pied de page. */
const HOME_GUTTER = 'px-[clamp(12px,1.5vw,28px)]'
/** Largeur maximale du contenu : au-delà, sur un écran très large, cartes et
 *  bannière s'étireraient sans rien montrer de plus. */
const HOME_MAX_W = 'max-w-[1680px]'

const STARS = Array.from({ length: 55 }, (_, i) => ({
  x: (i * 37 + ((i * 7 + 13) % 100) * 1.7) % 100,
  y: (i * 23 + ((i * 7 + 13) % 100) * 2.3) % 62,
  r: i % 4 === 0 ? 2 : 1,
  o: 0.15 + (i % 5) * 0.08,
}))

export default function Home() {
  const navigate = useNavigate()
  const t = useT()
  const FEATURES = useFeatures(t)
  const {
    username, uuid,
    instances, setInstances,
    selectedInstanceId, setSelectedInstanceId, selectedInstance,
    isInstanceRunning, setInstanceRunning,
    setLastSession,
    closeOnLaunch,
    p2pEnabled, setP2pEnabled,
    avoidBetaDependencies,
    showConsole,
    recordLaunchPhaseDuration,
    showHomeServers,
    confirmServerLaunch,
    favoriteServers,
    isAgentEnabled, setAgentEnabled,
    yuyuPlan,
  } = useStorePick(
    'username', 'uuid',
    'instances', 'setInstances',
    'selectedInstanceId', 'setSelectedInstanceId', 'selectedInstance',
    'isInstanceRunning', 'setInstanceRunning',
    'setLastSession',
    'closeOnLaunch',
    'p2pEnabled', 'setP2pEnabled',
    'avoidBetaDependencies',
    'showConsole',
    'recordLaunchPhaseDuration',
    'showHomeServers',
    'confirmServerLaunch',
    'favoriteServers',
    'isAgentEnabled', 'setAgentEnabled',
    'yuyuPlan',
    // Lus par `isInstanceRunning` / `isAgentEnabled` : sans eux, la page ne
    // se redessinerait pas quand une partie démarre ou que l'agent change.
    'runningInstances', 'agentOptOut',
  )

  const gameRunning = !!selectedInstanceId && isInstanceRunning(selectedInstanceId)

  // L'étape de chaque lancement vit dans un magasin global, alimenté par `App.tsx` : quitter
  // l'accueil pendant un lancement ne la perd plus (voir `stores/useLaunchStatus.ts`).
  const progressByInstance = useLaunchStatus((s) => s.steps)
  const [cancellingByInstance, setCancellingByInstance] = useState<Record<string, true>>({})
  const progress = selectedInstanceId ? progressByInstance[selectedInstanceId] ?? null : null
  const cancelling = !!selectedInstanceId && !!cancellingByInstance[selectedInstanceId]
  const setProgress = (id: string, value: LaunchProgress | null) => setLaunchStep(id, value)
  const setCancelling = (id: string, value: boolean) =>
    setCancellingByInstance((prev) => withEntry(prev, id, value ? true : null))
  const [showInstanceSwitch, setShowInstanceSwitch] = useState(false)
  const [bannerPulse, setBannerPulse] = useState(false)
  /** Easter egg : un ghast traverse la bannière (Maj + clic sur le titre).
   *  Voir `GhastFlight.tsx` et docs/product/easter-eggs.md. */
  const [ghastFlying, setGhastFlying] = useState(false)
  /** Survol du bouton de lancement — pilote la comète (voir LaunchSweep). */
  const [launchHover, setLaunchHover] = useState(false)
  /** Habillage Halloween : compteur des clics sur « Lancer », qui sert de
   *  `key` à l'envolée de chauves-souris pour la rejouer à chaque fois. */
  const [spookBurst, setSpookBurst] = useState(0)
  /** Rangée du bouton de lancement : l'envolée d'Halloween s'y mesure. */
  const launchRowRef = useRef<HTMLDivElement>(null)
  /** Pastille de l'entrée « Support » : les réponses de l'équipe non lues,
   *  plus les rapports de plantage dont le statut a changé sans qu'on soit
   *  allé le lire. Les deux mènent au même écran, donc au même point. */
  const supportUnread = useSupportWatch((s) => s.unread)
  const crashUpdates = useCrashWatch((s) => s.updates)
  const [savedServers, setSavedServers] = useState<SavedServer[]>([])
  const [pendingServer, setPendingServer] = useState<SavedServer | null>(null)
  const [suggestions, setSuggestions] = useState<CatalogServer[]>([])
  const [joinRequest, setJoinRequest] = useState<JoinRequest | null>(null)
  /** Texture complète du skin d'un compte hors ligne, pour le rendu 3D. */
  const [customSkinUri, setCustomSkinUri] = useState<string | null>(null)
  const [skinKnown, setSkinKnown] = useState(false)
  const [showAgentModal, setShowAgentModal] = useState(false)
  /** `true` quand le client intégré ne peut pas se charger sur l'instance
   *  choisie — pastille d'attention sur son bouton. */
  const [agentBlocked, setAgentBlocked] = useState(false)
  /** `true` quand l'instance choisie est sur Horizon ET que le client Horizon
   *  peut s'y charger (aujourd'hui : builds de développement seulement, voir
   *  `agent_compat::horizon_client_available`). L'engrenage n'apparaît pour
   *  Horizon qu'à cette condition : ailleurs il n'y a rien à choisir, et le
   *  montrer avant la réponse le ferait clignoter. */
  const [horizonClient, setHorizonClient] = useState(false)

  const instance = selectedInstance()

  // Phrase d'accueil : tirée au sort une fois par lancement du launcher, pas
  // à chaque passage sur l'accueil (voir `lib/greeting.ts`). `playIntro` dit
  // s'il reste la séquence d'arrivée à jouer.
  const language = useStore((st) => st.language)
  //
  // Calculée PENDANT le rendu, pas dans un effet. Un effet ne s'exécute
  // qu'après la première peinture : le temps de celle-ci, `playIntro` valait
  // faux, donc la séquence se croyait déjà jouée et affichait le badge
  // terminé — cadre, pseudo, et un avatar encore en cours de chargement.
  // L'effet passait ensuite `playIntro` à vrai et tout repartait de zéro. On
  // voyait donc l'arrivée avant le départ, à chaque ouverture du launcher.
  //
  // `homeGreeting` retient déjà son tirage par langue et par pseudo : deux
  // appels de suite rendent la même phrase, elle est donc sûre à appeler
  // pendant le rendu.
  const welcome = useMemo(
    () => (username ? homeGreeting(language, username) : { phrase: '', playIntro: false }),
    [language, username],
  )

  // Bannière publiée depuis le back-office : c'est elle qui décide si le
  // panneau passe en habillage festif.
  const banner = useHomeBanner()
  // Un calendrier de l'avent ouvert : sa carte sous le titre (`AdventCard`).
  const adventOn = useCosmetics((s) => liveAdvent(s.advent) !== null)
  const festive = banner?.theme === 'festive'
  const halloween = banner?.theme === 'halloween'
  // La bannière attend la fin de la séquence — sauf quand il n'y a plus de
  // séquence à attendre, auquel cas elle est là tout de suite.
  const [bannerReady, setBannerReady] = useState(false)
  // Temps de la séquence d'accueil (`WelcomeSequence`) : le titre s'efface
  // tant que le salut occupe la bannière en grand, et revient quand il se range.
  const [introPhase, setIntroPhase] = useState(0)
  const titleHidden = welcome.playIntro && introPhase < 2
  // Arrivée des éléments de la bannière : un ressort qui dépasse un peu sa
  // place et revient, pour la position ; l'opacité et le flou en simple fondu,
  // un ressort les ferait clignoter en dépassant.
  const arrive = (delay: number) => ({
    default: { type: 'spring' as const, stiffness: 210, damping: 15, mass: 0.9, delay },
    opacity: { duration: 0.35, ease: EASE_OUT, delay },
    filter: { duration: 0.45, ease: EASE_OUT, delay },
  })
  useEffect(() => {
    if (!welcome.playIntro) {
      setBannerReady(true)
      return
    }
    setBannerReady(false)
    // Pendant que le salut se range (il part à 2 350 ms, pour 1,1 s) et non
    // après : les entrées se chevauchent, l'écran ne s'arrête jamais entre
    // deux mouvements.
    const timer = setTimeout(() => setBannerReady(true), 2650)
    return () => clearTimeout(timer)
  }, [welcome])

  // Skin enregistré du compte, pour la bannière — pour TOUS les comptes.
  //
  // Il était réservé aux comptes hors ligne, en supposant que le skin d'un
  // compte Microsoft serait de toute façon servi par mc-heads. C'est vrai, mais
  // avec le retard de leur cache : juste après un changement, la bannière
  // montrait encore l'ancien. Notre référence locale passe donc devant, et le
  // service reste le repli (voir SkinBust, qui rend l'apparence par défaut pour
  // un UUID inventé).
  //
  // La texture part telle quelle au rendu 3D. Elle était auparavant recadrée
  // ici sur la zone « visage » du gabarit pour en tirer une vignette carrée ;
  // ce découpage n'a plus d'objet depuis que l'accueil montre le skin entier,
  // et un rendu 3D veut de toute façon la texture complète.
  useEffect(() => {
    //
    // `skinKnown` retient le buste tant que la réponse n'est pas là : le
    // montrer avant, c'était demander l'apparence par défaut au service — par
    // le réseau, donc lentement — puis le skin enregistré, et le premier
    // finissait parfois après le second : un compte hors ligne repassait en
    // Steve (voir aussi `lib/skinLoad.ts`, le filet).
    setSkinKnown(false)
    if (!uuid) { setCustomSkinUri(null); return }
    let cancelled = false
    skinPreview(uuid)
      .then((dataUri) => { if (!cancelled) { setCustomSkinUri(dataUri ?? null); setSkinKnown(true) } })
      .catch(() => { if (!cancelled) { setCustomSkinUri(null); setSkinKnown(true) } })
    return () => { cancelled = true }
  }, [uuid])

  // Le client intégré ne sait pas se charger sur toutes les versions (voir
  // `agent_compat.rs`, côté Rust, qui reste seul juge). L'accueil le demande
  // pour l'instance choisie afin de poser — ou non — la pastille d'attention
  // sur son bouton : sans elle, on ne découvrirait l'absence du client qu'une
  // fois en jeu, en cherchant un menu qui n'existe pas.
  useEffect(() => {
    setHorizonClient(false)
    if (!instance) { setAgentBlocked(false); return }
    let cancelled = false
    const horizon = instance.loader === 'horizon'
    api.launch.agentStatus(instance.mc_version, instance.loader)
      .then((s) => {
        if (cancelled) return
        setAgentBlocked(!s.available)
        setHorizonClient(horizon && s.available)
      })
      .catch(() => { if (!cancelled) setAgentBlocked(false) })
    return () => { cancelled = true }
  }, [instance?.mc_version, instance?.loader])

  // Phase 2 ("lancement", 60-100%) — les téléchargements (backend) s'arrêtent
  // pile à 60%, le reste (démarrage JVM + chargement interne Minecraft
  // jusqu'au menu principal, voir game_ready) n'a pas de progression réelle
  // connue. On mesure la durée réelle à chaque lancement (voir game_ready
  // ci-dessous) et on la réutilise pour animer la barre les fois suivantes,
  // au lieu de la laisser figée à 60% pendant tout ce temps.
  // Un départ et un minuteur par instance en cours de lancement.
  const phase2StartRef = useRef<Record<string, number>>({})
  const phase2TimerRef = useRef<Record<string, ReturnType<typeof setInterval>>>({})

  // ── Effacement du launcher au lancement ──────────────────────────────────
  //
  // Le réglage « masquer au lancement » s'appliquait au clic sur « Jouer ».
  // La fenêtre disparaissait donc alors que le téléchargement n'avait souvent
  // même pas commencé : on se retrouvait devant un bureau vide pendant une
  // minute, sans rien pour dire que quelque chose se passait.
  //
  // Elle attend maintenant que le jeu soit vraiment en train d'arriver. Le
  // bon signal dépend de l'agent :
  //
  // - **avec agent** — il annonce lui-même le menu principal (`game_ready`).
  //   C'est le signal exact : la fenêtre de Minecraft est là.
  // - **sans agent** — aucun signal ne viendra jamais du jeu. On se rabat sur
  //   la barre : à 90 %, la JVM tourne depuis un moment et la fenêtre du jeu
  //   est sur le point de paraître.
  //
  // `armed` retient qu'un masquage a été demandé pour ce lancement-là : le
  // réglage peut changer, la personne peut changer d'instance, et un
  // lancement qui échoue ne doit rien masquer du tout.
  const hideArmedRef = useRef<Record<string, boolean>>({})
  const agentActiveRef = useRef<Record<string, boolean>>({})

  /** Masque le launcher, une seule fois par lancement. */
  const hideForLaunch = (instanceId: string) => {
    if (!hideArmedRef.current[instanceId]) return
    delete hideArmedRef.current[instanceId]
    // Confié au Rust : il ferme la fenêtre quand l'arrière-plan est autorisé
    // — ce qui rend vraiment la mémoire de la webview — et se contente de la
    // réduire sinon, puisque fermer couperait la surveillance de la partie.
    api.window.hideForLaunch(true).catch(() => {})
  }

  const clearPhase2 = (instanceId: string) => {
    const timer = phase2TimerRef.current[instanceId]
    if (timer) clearInterval(timer)
    delete phase2TimerRef.current[instanceId]
    delete phase2StartRef.current[instanceId]
  }

  const startPhase2 = (instanceId: string) => {
    const start = Date.now()
    phase2StartRef.current[instanceId] = start
    // Lu dans le store au moment du démarrage : les listeners d'événements
    // ci-dessous sont posés une seule fois, leur closure serait périmée.
    const remembered = useStore.getState().launchPhaseDurations[instanceId]
    if (!remembered) {
      // Pas encore de mesure : la barre reste figée à 60 %, donc les 90 %
      // n'arriveront jamais. Sans agent pour dire « c'est prêt », le seul
      // repère qui reste est celui-ci — les téléchargements sont finis, la
      // JVM démarre. C'est plus tôt que voulu, mais très loin du clic.
      if (!agentActiveRef.current[instanceId]) hideForLaunch(instanceId)
      return
    }
    const previous = phase2TimerRef.current[instanceId]
    if (previous) clearInterval(previous)
    phase2TimerRef.current[instanceId] = setInterval(() => {
      const frac = Math.min(0.975, (Date.now() - start) / remembered)
      const percent = 60 + Math.round(frac * 40)
      setProgress(instanceId, { current: percent, total: 100, message: t('home.startingMinecraft') })
      // Sans agent, c'est ici — et nulle part ailleurs — que le masquage se
      // décide : la barre est la seule chose qui avance.
      if (percent >= HIDE_AT_PERCENT && !agentActiveRef.current[instanceId]) hideForLaunch(instanceId)
    }, 250)
  }

  useEffect(() => () => {
    for (const timer of Object.values(phase2TimerRef.current)) clearInterval(timer)
  }, [])

  useEffect(() => {
    api.instances.list().then((list) => {
      setInstances(list)
      if (!selectedInstanceId && list.length > 0) {
        setSelectedInstanceId(list[0].id)
      }
    }).catch(showError)
  }, [])

  // Liste des serveurs enregistrés (servers.dat) de l'instance sélectionnée —
  // seulement si le réglage "afficher mes serveurs sur l'accueil" est actif,
  // pour ne pas faire cet appel IPC inutilement sinon (voir Settings.tsx).
  useEffect(() => {
    if (!showHomeServers || !selectedInstanceId) {
      setSavedServers([])
      return
    }
    let cancelled = false
    api.launch.listSavedServers(selectedInstanceId).then((list) => {
      if (!cancelled) setSavedServers(list)
    }).catch(() => { if (!cancelled) setSavedServers([]) })
    return () => { cancelled = true }
  }, [showHomeServers, selectedInstanceId])

  // Serveurs du catalogue pour compléter la rangée (voir `serverSlots`).
  const mcVersionForSuggestions = instance?.mc_version ?? null
  useEffect(() => {
    if (!showHomeServers) {
      setSuggestions([])
      return
    }
    let alive = true
    void homeSuggestions(mcVersionForSuggestions).then((list) => alive && setSuggestions(list))
    return () => {
      alive = false
    }
  }, [showHomeServers, mcVersionForSuggestions])

  useTauriEvent<DownloadProgress>('download_progress', ({ instance_id, ...value }) => {
    // L'étape elle-même est rangée par `useLaunchStatusEvents` (App.tsx). Palier exact émis par le backend une fois tous les téléchargements
    // finis (voir DOWNLOAD_PHASE_PERCENT côté Rust) — démarre la phase 2.
    if (value.current === 60 && value.total === 100 && !phase2StartRef.current[instance_id]) {
      startPhase2(instance_id)
    }
  })

  const resetLaunchUi = (instanceId: string) => {
    // Un lancement qui s'arrête — erreur, annulation, fin de partie — ne doit
    // rien masquer : la fenêtre est justement ce qu'on veut revoir.
    delete hideArmedRef.current[instanceId]
    delete agentActiveRef.current[instanceId]
    clearPhase2(instanceId)
    setProgress(instanceId, null)
    setCancelling(instanceId, false)
  }

  // La mise à jour du store (setInstanceRunning) et le show() de la fenêtre
  // sont gérés globalement dans App.tsx (survit à la navigation hors de cette
  // page) — ici on ne garde que les resets propres à l'UI de lancement de
  // cette page (barre de progression, bouton Annuler).
  useTauriEvent<{ running: boolean; instance_id: string }>('game_state', (payload) => {
    if (!payload.running) resetLaunchUi(payload.instance_id)
  })

  // Émis par le backend quand le hook TitleScreen.init() du LauncherAgent se
  // déclenche (voir TitleScreenMixin*.java) — Minecraft a fini son propre
  // chargement interne (splash + ressources) et affiche enfin le menu
  // principal. Avant ça, la barre restait figée à 60% pendant tout ce temps
  // mort (aucun signal entre la fin de nos téléchargements et le jeu
  // réellement visible). On mesure la durée réelle de cette phase pour
  // affiner l'animation des prochains lancements de cette instance.
  // Traité quelle que soit l'instance sélectionnée : ignorer celui d'une autre
  // instance laissait sa barre figée à ~97% pour toujours.
  // Émis par le backend une fois l'agent préparé, juste avant le démarrage de
  // la JVM : c'est ce qui dit à quel signal se fier pour masquer le launcher.
  useTauriEvent<{ instance_id: string; active: boolean }>('launch_agent', ({ instance_id, active }) => {
    agentActiveRef.current[instance_id] = active
  })

  useTauriEvent<{ instance_id: string }>('game_ready', ({ instance_id }) => {
    // Avec l'agent, c'est LE signal : le menu principal est à l'écran.
    hideForLaunch(instance_id)
    const start = phase2StartRef.current[instance_id]
    if (start) recordLaunchPhaseDuration(instance_id, Date.now() - start)
    clearPhase2(instance_id)
    // « Minecraft est prêt », puis « En jeu » : `useLaunchStatusEvents` (App.tsx).
  })

  useTauriEvent<{ instance_id: string; message: string }>('launch_error', ({ instance_id, message }) => {
    showError(message)
    resetLaunchUi(instance_id)
    // Une partie de plus qui échoue laisse la première tourner : le Rust dit
    // ce qui tourne encore, plutôt que de supposer l'instance arrêtée.
    api.launch.running()
      .then((ids) => setInstanceRunning(instance_id, ids.includes(instance_id)))
      .catch(() => setInstanceRunning(instance_id, false))
  })

  // `game_crashed` est écouté dans App.tsx, pas ici : il ouvre désormais une
  // modale qui propose d'envoyer le rapport, et cette modale doit s'afficher
  // même si on a quitté l'accueil entre-temps.

  // Mods natifs d'Horizon : ce que la compilation a laissé de côté se dit
  // tout de suite, sans arrêter la partie, avec un lien vers l'écran des mods.
  useTauriEvent<{ instance_id: string; left_out: unknown[]; not_allowed: boolean }>('horizon_native_report', (r) => {
    if (r.left_out.length === 0 && !r.not_allowed) return
    const name = instances.find((i) => i.id === r.instance_id)?.name ?? ''
    const text = r.not_allowed
      ? t('mods.horizon.reportNotAllowed')
      : t(r.left_out.length === 1 ? 'mods.horizon.launchNoticeOne' : 'mods.horizon.launchNoticeMany', { n: r.left_out.length, name })
    showNotice(text, { label: t('mods.horizon.see'), run: () => navigate('/instances?content=installed') })
  })
  useTauriEvent<{ instance_id: string; error: string }>('horizon_native_error', ({ error }) => {
    showError(t('mods.horizon.nativeError', { error }))
  })

  useTauriEvent<string>('launch_cancelled', (instanceId) => {
    showNotice(t('home.launchCancelled'))
    resetLaunchUi(instanceId)
  })

  const handleCancelLaunch = async () => {
    const instanceId = selectedInstanceId
    if (!instanceId || cancelling) return
    setCancelling(instanceId, true)
    try {
      await api.launch.cancel(instanceId)
    } catch (e) {
      showError(e)
      setCancelling(instanceId, false)
    }
  }

  // La déconnexion a quitté l'accueil avec la pastille de compte du pied de
  // page : elle vit désormais uniquement sur l'écran des comptes, où l'on
  // arrive par « Compte » dans la barre.

  const launch = async (connectServer?: string) => {
    // Figé ici : l'utilisateur peut changer d'instance pendant l'appel.
    const instanceId = selectedInstanceId
    if (!instanceId || gameRunning || !username) return
    setBannerPulse(true)
    setTimeout(() => setBannerPulse(false), 900)
    if (halloween) {
      playHalloweenLaunchSound()
      setSpookBurst((n) => n + 1)
    }
    // Une première étape tout de suite : sans elle, le bloc de progression
    // prendrait le lancement pour une partie déjà commencée le temps que le
    // premier message du launcher arrive.
    setProgress(instanceId, { current: 0, total: 100, message: t('home.preparingLaunch') })
    try {
      // Choix « avec / sans le client intégré », pris dans sa fenêtre et
      // retenu par instance. Le Rust l'ignore là où l'agent ne peut pas se
      // charger de toute façon.
      const useAgent = isAgentEnabled(instanceId)
      if (p2pEnabled && P2P_ENABLED) await api.launch.startP2p(instanceId, avoidBetaDependencies, showConsole, connectServer, useAgent)
      else await api.launch.start(instanceId, avoidBetaDependencies, showConsole, connectServer, useAgent)
      setInstanceRunning(instanceId, true)
      if (instance) setLastSession({ instanceName: instance.name, at: new Date().toISOString() })
      // On arme, on ne masque pas : l'effacement attend que le jeu soit
      // vraiment en train d'arriver (voir `hideForLaunch` plus haut). Le
      // réglage est lu maintenant et pas plus tard, pour que le changer en
      // cours de lancement n'ait pas d'effet rétroactif.
      if (closeOnLaunch) hideArmedRef.current[instanceId] = true
    } catch (e) {
      // invoke() de Tauri rejette avec une simple chaîne (pas un Error JS)
      // quand une commande Rust renvoie Err(String) — sans ce cas, le vrai
      // message d'erreur était masqué par un texte générique inutile pour
      // diagnostiquer le problème (cf. même bug corrigé sur Login.tsx).
      const message = e instanceof Error ? e.message : typeof e === 'string' ? e : t('home.launchError')
      showError(message)
      resetLaunchUi(instanceId)
    }
  }

  // Wrapper sans argument — passé tel quel à onClick du bouton principal, qui
  // lui injecterait sinon l'événement du clic à la place de `connectServer`.
  const handleLaunch = () => launch()

  // Un Minecraft de plus sur l'instance en jeu (même dossier, compte actif),
  // sans limite. Sa progression s'affiche sur le même bloc que la première.
  const [launchingExtra, setLaunchingExtra] = useState(false)
  const launchExtra = async () => {
    const instanceId = selectedInstanceId
    if (!instanceId || !username || launchingExtra) return
    setLaunchingExtra(true)
    setProgress(instanceId, { current: 0, total: 100, message: t('home.preparingLaunch') })
    try {
      await api.launch.startExtra(instanceId, avoidBetaDependencies, showConsole, isAgentEnabled(instanceId))
    } catch (e) {
      showError(e instanceof Error ? e.message : typeof e === 'string' ? e : t('home.launchError'))
      setProgress(instanceId, null)
    } finally {
      setLaunchingExtra(false)
    }
  }

  const handleServerClick = (server: SavedServer) => {
    if (confirmServerLaunch) setPendingServer(server)
    else launch(server.ip)
  }

  // Les serveurs s'épinglent depuis l'écran Serveurs (bouton « ⋮ »).
  const favoriteIps = selectedInstanceId ? favoriteServers[selectedInstanceId] ?? [] : []
  const displayedServers = savedServers.length <= 3
    ? savedServers
    : savedServers.filter((s) => favoriteIps.includes(s.ip))
  // Ce qui manque pour faire trois cartes est complété par les premiers
  // serveurs vanilla du catalogue (`lib/homeSuggestions.ts`), sans reprendre
  // un serveur déjà dans la liste de l'instance.
  const savedIps = new Set(savedServers.map((s) => s.ip.toLowerCase()))
  const fillers = suggestions.filter((s) => !savedIps.has(s.address.toLowerCase())).slice(0, Math.max(0, 3 - displayedServers.length))
  const serverSlots: ({ kind: 'saved'; server: SavedServer } | { kind: 'suggested'; server: CatalogServer } | null)[] = Array.from(
    { length: 3 },
    (_, i) =>
      i < displayedServers.length
        ? { kind: 'saved', server: displayedServers[i] }
        : fillers[i - displayedServers.length]
          ? { kind: 'suggested', server: fillers[i - displayedServers.length] }
          : null,
  )

  // Un serveur proposé qui accepte la version de l'instance se lance comme
  // les autres cartes ; sinon, la fenêtre « Rejoindre » propose une instance
  // compatible ou en crée une.
  const handleSuggestionClick = (server: CatalogServer) => {
    const version = instance?.mc_version ?? null
    if (acceptsVersion(server, version)) {
      handleServerClick({ name: server.name, ip: server.address })
      return
    }
    setJoinRequest({
      ip: server.address,
      mcVersion: server.recommended_version ?? server.game_versions[0],
      loader: 'vanilla',
      versions: server.game_versions,
      anyLoader: true,
      remember: server.name,
    })
  }

  const canLaunch = !!selectedInstanceId && !!username && !gameRunning
  const percent = progress && progress.total > 0
    ? Math.round(progress.current / progress.total * 100)
    : 0

  const launchBtnBg = canLaunch && halloween
    ? 'bg-[linear-gradient(135deg,#ff8a1f_0%,#d9480f_50%,#6d1d5c_100%)] hover:brightness-110'
    : canLaunch
    ? 'bg-[rgb(var(--accent))] hover:bg-[rgb(var(--accent-hover))]'
    : !username
      ? 'bg-[rgb(var(--accent)/0.45)] hover:bg-[rgb(var(--accent)/0.65)]'
      : 'bg-[rgba(40,38,65,0.7)]'

  const launchBtnShadow = canLaunch && halloween
    ? 'shadow-[0_4px_28px_rgba(255,110,20,0.42)] hover:shadow-[0_6px_32px_rgba(255,110,20,0.62)]'
    : canLaunch
    ? 'shadow-[0_4px_28px_rgb(var(--accent)/0.42)] hover:shadow-[0_6px_32px_rgb(var(--accent)/0.62)]'
    : 'shadow-none'

  return (
    <div className="flex h-full overflow-hidden bg-[rgb(var(--bg-primary))]">
    {/* Rail de navigation à gauche (essai) : remplace la barre du bas. */}
    <HomeRail
      supportBadge={supportUnread + crashUpdates}
      instanceCount={instances.length}
    />
    <div className="flex h-full min-w-0 flex-1 flex-col overflow-hidden">

      {/* ── Zone principale ──
          Une seule colonne, plus deux panneaux côte à côte. La bannière
          prenait la largeur, le lancement prenait le reste, et sur un écran
          étroit le second devenait une bande verticale où plus rien ne
          tenait. Empilés et centrés, les deux blocs gardent la même forme
          quelle que soit la largeur ; c'est la hauteur, elle, qui défile. */}
      {/* Mêmes marges latérales que le pied de page (`HOME_GUTTER`) : la
          bannière et les rangées du bas s'alignent au pixel. Le bloc est
          centré en hauteur par des marges automatiques (`mt-auto` sur la
          bannière, `mb-auto` sur le bloc de lancement) et non par `justify-center`,
          qui couperait le haut si la fenêtre devenait trop basse. */}
      <div className={`flex min-h-0 flex-[1_1_0] flex-col gap-[clamp(8px,1.8vh,20px)] overflow-y-auto pt-[clamp(10px,1.8vh,22px)] pb-[clamp(6px,1.2vh,14px)] ${HOME_GUTTER}`}>

        {/* Bannière — pleine largeur, hauteur bornée */}
        <motion.div
          // La bannière s'installe : elle arrive légèrement réduite puis se
          // pose, comme un écran qu'on allume.
          initial={{ opacity: 0, scale: 0.985 }}
          animate={{ opacity: 1, scale: 1 }}
          transition={{ duration: 0.45, ease: EASE_OUT }}
          // La bannière prend la hauteur que le reste lui laisse : elle
          // rétrécit sur un petit écran (plutôt que de faire défiler la page)
          // et grandit sur un grand, jusqu'à un plafond — au-delà, c'est le
          // bloc de lancement qui se centre dans ce qui reste.
          // Plafond à 40 % de la fenêtre : la bannière est un décor, la place
          // va à l'étagère de l'instance en dessous.
          className={`relative mx-auto mt-auto w-full min-h-[140px] max-h-[min(40vh,460px)] flex-[1_1_0] overflow-hidden rounded-[20px] border border-[rgba(200,200,220,0.08)] shadow-[0_8px_40px_rgba(0,0,0,0.7)] ${HOME_MAX_W}`}
        >
          <div className="absolute inset-0 bg-[linear-gradient(180deg,#020208_0%,#06041a_18%,#0e0932_40%,#1c1250_58%,#130d35_76%,#070512_100%)]" />
          <div className="absolute inset-0 bg-[radial-gradient(ellipse_at_38%_55%,rgb(var(--accent)/0.09)_0%,transparent_55%)]" />
          <div className="absolute inset-0 bg-[radial-gradient(ellipse_at_68%_58%,rgba(80,210,80,0.06)_0%,transparent_38%)]" />

          {/* Ciel de fête : le dégradé chaud se fond par-dessus la nuit plutôt
              que de la remplacer, sinon les étoiles et le relief sauteraient
              le temps de la bascule. */}
          <motion.div
            animate={{ opacity: festive ? 1 : 0 }}
            transition={{ duration: 1.1 }}
            className="absolute inset-0 bg-[linear-gradient(180deg,#160a14_0%,#3a1230_38%,#7a2340_72%,#c2543c_100%)]"
          />
          {festive && <Confetti />}

          {/* Nuit d'Halloween : même fondu par-dessus la nuit ordinaire, vers
              un ciel violet sombre qui rougeoie à l'horizon. */}
          <motion.div
            animate={{ opacity: halloween ? 1 : 0 }}
            transition={{ duration: 1.1 }}
            className="absolute inset-0 bg-[linear-gradient(180deg,#05020a_0%,#140822_30%,#2a0f2c_55%,#4a1620_78%,#7a2a10_100%)]"
          />
          {halloween && <HalloweenSky />}

          {/* Aurore et étoiles : le panneau respire en permanence. Il n'y a
              plus d'interrupteur — un fond vivant n'est pas une option qu'on
              va chercher, c'est l'état normal de l'écran.

              Animé en Motion plutôt qu'en @keyframes Tailwind : les réglages
              d'accessibilité du système sont respectés d'un seul endroit
              (`MotionConfig reducedMotion="user"` dans main.tsx), ce qu'une
              animation CSS ignorait.

              Les amplitudes visent un entre-deux : l'aurore montait jusqu'à
              l'opacité pleine toutes les 2 s et les étoiles passaient par un
              filtre de luminosité ×5, ce qui fatiguait les yeux pendant qu'on
              lit le reste de la page. Le pic reste sous l'ancien et le
              cycle est deux fois plus long : le mouvement se voit
              franchement, sans le clignotement qui piquait. */}
          <motion.div
            animate={{ opacity: [0.35, 0.95, 0.35] }}
            transition={{ duration: 4.5, repeat: Infinity, ease: 'easeInOut' }}
            className="pointer-events-none absolute inset-0 bg-[radial-gradient(ellipse_at_38%_60%,rgba(90,70,255,0.56)_0%,rgb(var(--accent)/0.28)_40%,transparent_70%)]"
          />

          <motion.div
            animate={{ opacity: [0.25, 1, 0.25], scale: [1, 1.015, 1] }}
            transition={{ duration: 3.4, repeat: Infinity, ease: 'easeInOut' }}
            className="absolute inset-0"
          >
            {STARS.map((s, i) => (
              <div key={i} className="absolute rounded-full" style={{ left: `${s.x}%`, top: `${s.y}%`, width: s.r, height: s.r, background: `rgba(255,255,255,${s.o})` }} />
            ))}
          </motion.div>

          {/* Flash violet au lancement */}
          {bannerPulse && (
            <div
              className={`absolute inset-0 pointer-events-none animate-banner-flash rounded-[20px] z-10 ${
                halloween
                  ? 'bg-[radial-gradient(ellipse_at_50%_50%,rgba(255,170,80,0.95)_0%,rgba(255,100,20,0.6)_35%,transparent_72%)]'
                  : 'bg-[radial-gradient(ellipse_at_50%_50%,rgba(160,130,255,0.95)_0%,rgba(90,70,255,0.6)_35%,transparent_72%)]'
              }`}
            />
          )}

          {/* Avant les arbres : il vole dans le ciel, donc derrière eux. */}
          {ghastFlying && <GhastFlight onDone={() => setGhastFlying(false)} />}

          <Skyline />

          <div className="absolute bottom-0 left-0 right-0 h-24 bg-[linear-gradient(to_top,rgba(9,9,13,0.95),transparent)]" />

          {/* Instance badge — bottom right. Change d'instance : l'ancien
              badge s'efface pendant que le nouveau monte. */}
          <AnimatePresence mode="wait">
            {instance && (
              <motion.div
                key={instance.id}
                initial={{ opacity: 0, y: 8 }}
                animate={{ opacity: 1, y: 0 }}
                exit={{ opacity: 0, y: -6 }}
                transition={{ duration: 0.22, ease: EASE_OUT }}
                className="absolute bottom-4 right-4 flex items-center gap-1.5"
              >
                <span className="text-[10px] font-semibold" style={{ color: loaderColor(instance.loader) }}>{instance.loader}</span>
                <span className="text-[11px] text-[rgba(255,255,255,0.18)] font-medium">{instance.mc_version}</span>
              </motion.div>
            )}
          </AnimatePresence>

          {/* Marque + information, en haut à gauche de la bannière.
              Le titre vivait dans le panneau de droite, où il mangeait la
              hauteur dont le bouton de lancement avait besoin. Posé sur la
              bannière, il ne coûte rien : cette place était vide. */}
          {/* La carte des annonces (Halloween…) passe sous le titre : le coin
              en haut à droite est au bouton Amis. */}
          <motion.div
            initial={false}
            animate={titleHidden ? { opacity: 0, y: -14, scale: 0.94, filter: 'blur(8px)' } : { opacity: 1, y: 0, scale: 1, filter: 'blur(0px)' }}
            transition={titleHidden ? { duration: 0.25, ease: EASE_OUT } : arrive(0.1)}
            style={{ transformOrigin: 'left center' }}
            className={`absolute left-[clamp(12px,2vw,22px)] top-[clamp(12px,2vw,22px)] z-10 flex items-center gap-2 ${titleHidden ? 'pointer-events-none' : ''}`}
          >
            {/* Le titre respire : sa lueur enfle et retombe lentement. */}
            <motion.h1
              animate={{
                textShadow: [
                  '0 0 30px rgb(var(--accent)/0.55)',
                  '0 0 44px rgb(var(--accent)/0.8)',
                  '0 0 30px rgb(var(--accent)/0.55)',
                ],
              }}
              transition={{ duration: 5, repeat: Infinity, ease: 'easeInOut' }}
              // Maj + clic : le ghast. Jamais pendant un lancement ni une
              // partie, et un seul à la fois. Aucun curseur ni survol : rien
              // ne doit l'annoncer.
              onClick={(e) => {
                if (!e.shiftKey || gameRunning || Object.keys(progressByInstance).length > 0) return
                setGhastFlying(true)
              }}
              className="select-none font-black leading-none tracking-[-0.015em] text-white text-[clamp(26px,6vh,58px)]"
            >
              YuyuFrame
            </motion.h1>
            <motion.button
              whileHover={{ scale: 1.12, rotate: 8 }}
              whileTap={{ scale: 0.92 }}
              transition={SNAP}
              onClick={() => navigate('/information')}
              title={t('information.title')}
              // Grandit avec le titre : posé à côté d'un mot devenu nettement
              // plus gros, un bouton resté à sa taille aurait l'air perdu.
              className="flex h-[clamp(22px,3.4vh,32px)] w-[clamp(22px,3.4vh,32px)] items-center justify-center rounded-lg bg-transparent text-[rgba(255,255,255,0.3)] transition-colors duration-150 hover:bg-[rgba(255,255,255,0.08)] hover:text-[rgba(255,255,255,0.8)]"
            >
              <svg viewBox="0 0 24 24" fill="currentColor" className="h-[70%] w-[70%]"><path d="M12 2C6.48 2 2 6.48 2 12s4.48 10 10 10 10-4.48 10-10S17.52 2 12 2zm1 15h-2v-6h2v6zm0-8h-2V7h2v2z" /></svg>
            </motion.button>
          </motion.div>

          {/* La carte d'annonce (Halloween…), centrée en hauteur sur la
              bannière — mais jamais plus haut que juste sous le titre, quand
              la bannière est basse. Le plancher reprend les tailles du titre
              (son écart au haut + sa taille de police, `leading-none`), plus
              un écart et la demi-hauteur de la carte (≈ 30 px), puisqu'elle
              est centrée sur ce point. La bannière attend que le badge soit
              posé : deux choses qui entrent en même temps, on ne regarde ni
              l'une ni l'autre. */}
          {/* Pendant le calendrier de l'avent, sa grande carte se pose juste
              sous le titre, et le bloc part de là au lieu d'être centré : centré,
              une carte de cette taille remonterait sur le titre. */}
          {/* Chorégraphie d'entrée : le salut d'abord (`WelcomeSequence`),
              seul au milieu de la bannière ; une fois rangé sous le pseudo
              (`bannerReady`), ce qui l'entoure arrive chacun de son côté — la
              carte du calendrier de la gauche, les raccourcis de la droite,
              puis les annonces. Sans séquence (déjà vue), la même entrée,
              tout de suite. */}
          {/* Le centrage en hauteur passe par `y` et non par une classe
              `-translate-y-1/2` : Motion écrit tout le `transform` de
              l'élément, une translation posée en CSS serait effacée. */}
          <motion.div
            initial={{ opacity: 0, x: -36, y: adventOn ? 0 : '-50%', filter: 'blur(6px)' }}
            animate={{
              opacity: bannerReady ? 1 : 0,
              x: bannerReady ? 0 : -36,
              y: adventOn ? 0 : '-50%',
              filter: bannerReady ? 'blur(0px)' : 'blur(6px)',
            }}
            transition={arrive(bannerReady ? 0.05 : 0)}
            className={`absolute left-[clamp(12px,2vw,22px)] z-10 ${bannerReady ? '' : 'pointer-events-none'}`}
            style={{
              top: adventOn
                ? 'calc(clamp(12px, 2vw, 22px) + clamp(26px, 6vh, 58px) + 14px)'
                : 'max(50%, calc(clamp(12px, 2vw, 22px) + clamp(26px, 6vh, 58px) + 14px + 30px))',
            }}
          >
            {/* L'annonce du compte (mot de passe provisoire) passe au-dessus
                de celle de la flotte : c'est un geste à faire. Pendant le
                calendrier, sa carte prend la place sous le titre et les
                annonces passent sous les raccourcis, à droite. */}
            <div className="flex flex-col gap-2">
              <AdventCard />
              {!adventOn && <AccountNotice />}
              {!adventOn && <HomeBanner banner={banner} visible={bannerReady} />}
            </div>
          </motion.div>

          {/* Les raccourcis en carré : missions, amis, passe, saison. Même
              écart avec le haut et avec la droite : le carré est calé dans le
              coin. */}
          <motion.div
            initial={{ opacity: 0, x: 36, filter: 'blur(6px)' }}
            animate={bannerReady ? { opacity: 1, x: 0, filter: 'blur(0px)' } : { opacity: 0, x: 36, filter: 'blur(6px)' }}
            transition={arrive(bannerReady ? 0.16 : 0)}
            className={`absolute right-[clamp(12px,2vw,22px)] top-[clamp(12px,2vw,22px)] z-10 flex flex-col items-end gap-2 ${bannerReady ? '' : 'pointer-events-none'}`}
          >
            <HomeShortcuts />
            {adventOn && <AccountNotice from="right" />}
            {adventOn && <HomeBanner banner={banner} visible={bannerReady} from="right" />}
          </motion.div>

          <WelcomeSequence
            username={username}
            // L'UUID sert à demander le rendu de la tête ; le skin local
            // prend le relais pour un compte hors ligne, dont l'UUID est
            // inventé et ne correspond à rien côté service.
            uuid={username && skinKnown ? uuid : null}
            localSkin={customSkinUri}
            greeting={username && welcome.phrase ? welcome.phrase : t('home.welcomeNew')}
            playIntro={welcome.playIntro}
            onPhase={setIntroPhase}
            onAvatarClick={() => navigate('/login')}
          />

          {/* Après la bande du pseudo : son dégradé couvre toute la largeur
              du bas et éteindrait les citrouilles posées dessous. */}
          {halloween && <HalloweenGround />}
        </motion.div>

        {/* Bloc de lancement — sous la bannière, centré, largeur bornée.
            Il ne s'étire plus sur toute la page : passé une certaine largeur,
            un sélecteur et un bouton qui s'allongent indéfiniment se lisent
            moins bien, pas mieux. */}
        <motion.div
          // Le bloc monte après la bannière, ses éléments se posant l'un
          // après l'autre (variantes `panelItem` ci-dessous).
          variants={panelVariants}
          initial="initial"
          animate="animate"
          // Seul et centré, largeur bornée : le vide de part et d'autre est
          // voulu, il donne au bouton Jouer toute la place du regard.
          className="mx-auto mb-auto flex w-full max-w-[clamp(440px,36vw,640px)] flex-shrink-0 flex-col"
        >

          {/* Le titre, le bouton d'information et l'avatar ont rejoint la
              bannière : ils y occupent une place qui était vide, au lieu de
              disputer sa hauteur au bouton de lancement. Ne reste ici que ce
              pour quoi on vient — choisir une instance et jouer. */}
          <motion.div variants={panelItem} className="w-full flex flex-shrink-0 flex-col gap-[clamp(6px,1.3vh,10px)]">

          {/* Instance selector */}
          <div className="w-full flex flex-col gap-[clamp(3px,1.05vh,8px)]">
            <div className="flex items-center justify-between">
              <label className="text-[clamp(8px,1.3vh,10px)] text-[rgba(255,255,255,0.4)] tracking-[0.1em] uppercase font-semibold">
                {t('home.instance')}
              </label>
              <button
                onClick={() => navigate('/instances')}
                className="flex items-center gap-1 transition-colors duration-150 text-[clamp(8px,1.3vh,10px)] text-[rgb(var(--accent)/0.7)] font-semibold hover:text-[rgb(var(--accent-hover))]"
              >
                <svg viewBox="0 0 24 24" fill="currentColor" width={10} height={10}><path d="M19 13h-6v6h-2v-6H5v-2h6V5h2v6h6v2z" /></svg>
                {t('home.manage')}
              </button>
            </div>

            {instances.length === 0 ? (
              <button
                onClick={() => navigate('/instances')}
                className="w-full flex items-center justify-center gap-2 rounded-xl transition-all duration-200 h-[clamp(30px,6vh,45px)] border-2 border-dashed border-[rgba(255,255,255,0.08)] text-[rgba(255,255,255,0.2)] text-[12px] hover:border-[rgb(var(--accent)/0.4)] hover:text-[rgb(var(--accent-hover)/0.6)]"
              >
                {t('home.createInstance')}
              </button>
            ) : (
              // Le sélecteur et l'engrenage sur la même ligne : choisir une
              // instance et aller la configurer sont deux gestes voisins, et
              // la pastille d'informations qui suivait ne disait rien que le
              // sélecteur ne dise déjà.
              <div className="flex w-full items-center gap-2">
                {/* Le sélecteur répond en deux temps : il se soulève d'un
                    pixel, et son chevron descend — le geste qu'on s'apprête à
                    faire, annoncé avant le clic.
                    Les états sont nommés (`rest` / `hover`) plutôt qu'écrits
                    en objet : seuls les noms de variantes descendent aux
                    enfants, et c'est ce qui permet au chevron de réagir au
                    survol du bouton sans écouteur à lui. */}
                {/* Le nuage de la sync est posé PAR-DESSUS le sélecteur, à
                    gauche du chevron, et non dedans : un bouton ne peut pas
                    en contenir un autre. */}
                <div className="relative flex min-w-0 flex-1">
                {instance && (
                  <span className="absolute right-8 top-1/2 z-10 -translate-y-1/2">
                    <SyncMark instance={instance} size={14} />
                  </span>
                )}
                <motion.button
                  onClick={() => setShowInstanceSwitch(true)}
                  initial="rest"
                  animate="rest"
                  whileHover="hover"
                  whileTap={{ scale: 0.99 }}
                  variants={{ rest: { y: 0 }, hover: { y: -1 } }}
                  transition={SNAP}
                  className="relative flex h-[clamp(34px,6.4vh,48px)] w-full min-w-0 items-center justify-between rounded-xl border border-[rgba(255,255,255,0.1)] bg-[rgba(0,0,0,0.45)] pl-3.5 pr-3.5 text-sm font-medium text-white outline-none transition-colors duration-150 hover:border-[rgb(var(--accent)/0.4)]"
                >
                  {/* `pr-7` : la place du nuage, posé par-dessus. */}
                  <span className="truncate pr-7">
                    {instance ? `${instance.name} — ${instance.mc_version} (${instance.loader})` : t('home.chooseInstance')}
                  </span>
                  <motion.svg
                    variants={{ rest: { y: 0, opacity: 0.45 }, hover: { y: 2, opacity: 0.95 } }}
                    transition={SNAP}
                    viewBox="0 0 10 6" fill="white" width={10} height={6} className="ml-2 flex-shrink-0"
                  >
                    <path d="M0 0l5 6 5-6z" />
                  </motion.svg>
                </motion.button>
                </div>

                {/* Cet engrenage menait à la page des mods — un raccourci qui
                    ne manquait à personne, la barre y mène déjà. Il ouvre
                    maintenant la fenêtre du client intégré : c'était la seule
                    fonctionnalité du launcher dont on ne parlait nulle part,
                    elle s'injectait au lancement sans jamais se présenter.
                    Pour Horizon, il ne paraît que si le client Horizon peut
                    s'y charger (`horizonClient`) : il choisit alors de le
                    compiler et de l'ajouter à la partie, ou non. */}
                {(instance?.loader !== 'horizon' || horizonClient) && (
                <motion.button {...press}
                  onClick={() => setShowAgentModal(true)}
                  disabled={!instance}
                  title={t('agent.title')}
                  className="relative flex h-[clamp(34px,6.4vh,48px)] w-[clamp(34px,6.4vh,48px)] flex-shrink-0 items-center justify-center rounded-xl border border-[rgba(255,255,255,0.1)] bg-[rgba(0,0,0,0.45)] text-[rgba(255,255,255,0.45)] transition-colors duration-150 hover:border-[rgb(var(--accent)/0.4)] hover:text-[rgba(255,255,255,0.85)] disabled:cursor-not-allowed disabled:opacity-40"
                >
                  <svg viewBox="0 0 24 24" fill="currentColor" className="h-[45%] w-[45%]">
                    <path d="M19.14 12.94c.04-.3.06-.61.06-.94 0-.32-.02-.64-.07-.94l2.03-1.58c.18-.14.23-.41.12-.61l-1.92-3.32c-.12-.22-.37-.29-.59-.22l-2.39.96c-.5-.38-1.03-.7-1.62-.94l-.36-2.54c-.04-.24-.24-.41-.48-.41h-3.84c-.24 0-.43.17-.47.41l-.36 2.54c-.59.24-1.13.57-1.62.94l-2.39-.96c-.22-.08-.47 0-.59.22L2.74 8.87c-.12.21-.08.47.12.61l2.03 1.58c-.05.3-.09.63-.09.94s.02.64.07.94l-2.03 1.58c-.18.14-.23.41-.12.61l1.92 3.32c.12.22.37.29.59.22l2.39-.96c.5.38 1.03.7 1.62.94l.36 2.54c.05.24.24.41.48.41h3.84c.24 0 .44-.17.47-.41l.36-2.54c.59-.24 1.13-.56 1.62-.94l2.39.96c.22.08.47 0 .59-.22l1.92-3.32c.12-.22.07-.47-.12-.61l-2.01-1.58zM12 15.6c-1.98 0-3.6-1.62-3.6-3.6s1.62-3.6 3.6-3.6 3.6 1.62 3.6 3.6-1.62 3.6-3.6 3.6z" />
                  </svg>
                  {/* Pastille d'attention : le client ne se chargera pas sur
                      cette version. Posée sur le bouton qui l'explique, pour
                      qu'il n'y ait qu'un geste à faire pour savoir pourquoi. */}
                  {agentBlocked && (
                    <span className="absolute -right-1 -top-1 flex h-[14px] w-[14px] items-center justify-center rounded-full bg-bg-primary">
                      <WarningIcon className="h-full w-full text-warning" />
                    </span>
                  )}
                </motion.button>
                )}
              </div>
            )}

          </div>

          {/* Bouton de lancement — l'annulation est une pastille « Annuler »
              intégrée sous le texte « EN JEU… » plutôt qu'un bouton rond
              séparé, pour ne pas casser la forme du bouton principal.
              Pleine largeur de la colonne : c'est le geste de l'écran, il n'a
              pas à se faire plus petit que ce qui le précède. */}
          {/* Plus de marge propre ici : le `gap` du groupe ci-dessus espaçait
              déjà le sélecteur du bouton, et les deux s'additionnaient — d'où
              un vide deux fois trop grand entre les deux. */}
          {/* L'envolée d'Halloween part d'ici et non du bouton : celui-ci
              est remplacé par l'état « en jeu » dès que le lancement part, et
              l'animation disparaîtrait avec lui. Elle se rend dans `body`
              (voir `HalloweenLaunchBurst`), la rangée ne sert qu'à la placer. */}
          <div ref={launchRowRef} className="flex w-full gap-2">
            {halloween && spookBurst > 0 && <HalloweenLaunchBurst key={spookBurst} anchor={launchRowRef} />}
            {gameRunning ? (
              // Même emplacement et même hauteur que le bouton Jouer : l'étape
              // en cours, le pourcentage, le temps écoulé, puis « En jeu ».
              <>
                <LaunchProgress
                  key={selectedInstanceId ?? ''}
                  progress={progress}
                  cancelling={cancelling}
                  onCancel={handleCancelLaunch}
                  toneClass={`${launchBtnBg} ${launchBtnShadow}`}
                />
                {/* Un Minecraft de plus sur la même instance. Toujours là
                    pendant une partie, grisé tant qu'un lancement est en
                    cours : on attend que le précédent ait démarré. */}
                {(() => {
                  const waiting = !!progress || launchingExtra
                  // La bulle sur un conteneur : un bouton désactivé ne reçoit
                  // pas le survol, et c'est justement là qu'il faut l'expliquer.
                  return (
                    <span className="flex flex-shrink-0" title={waiting ? t('home.launchAnotherWait') : t('home.launchAnother')}>
                    <motion.button
                      {...pressIf(!waiting)}
                      onClick={() => void launchExtra()}
                      disabled={waiting}
                      aria-label={waiting ? t('home.launchAnotherWait') : t('home.launchAnother')}
                      className="flex h-[clamp(38px,6.6vh,52px)] w-[clamp(38px,6.6vh,52px)] flex-shrink-0 items-center justify-center rounded-xl border border-[rgba(255,255,255,0.1)] bg-[rgba(0,0,0,0.45)] text-[rgba(255,255,255,0.6)] transition-[color,border-color,opacity] duration-150 enabled:hover:border-[rgb(var(--accent)/0.5)] enabled:hover:text-white disabled:cursor-not-allowed disabled:opacity-35"
                    >
                      <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2.2} strokeLinecap="round" className="h-[42%] w-[42%]">
                        <path d="M12 5v14M5 12h14" />
                      </svg>
                    </motion.button>
                    </span>
                  )
                })()}
              </>
            ) : (
              <span className="relative flex flex-1">

              {/* La respiration du repos, sortie du bouton.
                  Elle était jouée sur son `box-shadow` : une suite d'images
                  clés de 3,2 s en boucle. Sortir du survol renvoyait donc
                  l'ombre à cette boucle — et une suite d'images clés reprend
                  toujours du début, pour sa durée entière. L'ombre colorée
                  mettait trois secondes à s'effacer.
                  Ici c'est une lueur posée DERRIÈRE le bouton, qui pulse dans
                  son coin. Le `box-shadow` du bouton ne sert plus qu'au
                  survol, et rien ne lui dispute sa valeur. */}
              {canLaunch && !progress && (
                <motion.span
                  aria-hidden
                  animate={{ opacity: [0.25, 0.7, 0.25] }}
                  transition={{ duration: 3.2, repeat: Infinity, ease: 'easeInOut' }}
                  className={`pointer-events-none absolute inset-x-3 inset-y-1.5 rounded-xl blur-[16px] ${halloween ? 'bg-[#ff6a14]' : 'bg-[rgb(var(--accent))]'}`}
                />
              )}

              <motion.button
                onClick={username ? handleLaunch : () => navigate('/login')}
                disabled={!!username && !selectedInstanceId}
                // Le bouton le plus important de l'app : il se soulève au
                // survol et s'enfonce au clic.
                transition={{ scale: SNAP, skewX: SNAP, boxShadow: { duration: 0.18, ease: 'easeOut' } }}
                // Le penché de l'exemple, mais piloté par le ressort plutôt
                // que par une transition CSS : les deux se disputeraient la
                // même `transform` que l'échelle ci-dessus, et le survol
                // répondrait mou.
                whileHover={
                  canLaunch
                    ? { scale: 1.03, skewX: -8, boxShadow: halloween ? LAUNCH_HOVER_SHADOW_HALLOWEEN : LAUNCH_HOVER_SHADOW }
                    : { scale: 1.03, skewX: -8 }
                }
                whileTap={{ scale: 0.96, skewX: -8 }}
                onHoverStart={() => setLaunchHover(true)}
                onHoverEnd={() => setLaunchHover(false)}
                // `transition-colors`, surtout pas `transition-all` : celui-ci
                // faisait aussi transiter `transform` et `box-shadow` — les
                // deux propriétés que framer écrit en ligne à chaque image.
                // Le navigateur interpolait donc par-dessus l'interpolation,
                // avec 200 ms de retard sur chaque valeur : d'où le survol
                // qui traînait à l'aller comme au retour.
                className={`relative overflow-hidden font-bold text-white transition-colors duration-200 h-[clamp(38px,6.6vh,52px)] flex-1 flex-shrink-0 rounded-xl text-[clamp(12px,1.8vh,16px)] tracking-[0.05em] disabled:cursor-not-allowed cursor-pointer ${launchBtnBg} ${launchBtnShadow}`}
              >
                {/* Seulement quand le bouton lance vraiment : une comète sur
                    un bouton désactivé ou déjà en cours promettrait une
                    action qui n'arrivera pas. */}
                {canLaunch && !progress && <LaunchSweep active={launchHover} />}
                {canLaunch && !progress && halloween && <HalloweenButtonFx />}

                {progress && (
                  <span
                    className="absolute inset-y-0 left-0 z-0 bg-[rgba(255,255,255,0.22)] transition-all duration-300 ease-out"
                    style={{ width: `${percent}%` }}
                  />
                )}
                {progress ? (
                  <span className="relative z-10 flex items-center justify-center gap-2 px-3">
                    <span className="truncate">{progress.message}</span>
                    <span className="flex-shrink-0 opacity-80">{percent}%</span>
                  </span>
                ) : (
                  <span className="relative z-10">
                    {!username ? t('home.connect')
                      : !selectedInstanceId ? t('home.noInstance')
                      : t('home.launch', { name: instance?.name ?? '' })}
                  </span>
                )}
              </motion.button>
              </span>
            )}
          </div>

          </motion.div>
        </motion.div>
      </div>

      {/* ── Footer ── plus de scrollbar : hauteur dictée par son propre
          contenu (flex-shrink-0, pas de min-h/pourcentage forcé), qui
          rétrécit lui-même via les clamp() vh ci-dessous. C'est la zone
          principale (banner + panneau de lancement, au-dessus) qui absorbe
          l'espace restant et scrolle si besoin — jamais le footer. */}
      <motion.div
        // Le pied de page monte après la zone principale.
        initial={{ opacity: 0, y: 14 }}
        animate={{ opacity: 1, y: 0 }}
        transition={{ duration: 0.4, ease: EASE_OUT, delay: 0.12 }}
        className={`flex flex-shrink-0 flex-col py-[clamp(8px,1.6vh,16px)] bg-[rgb(var(--bg-primary))] border-t border-t-[rgba(255,255,255,0.06)] gap-[clamp(8px,1.4vh,14px)] ${HOME_GUTTER}`}
      >

        {/* Zone principale — sa hauteur est celle de son contenu.
            `flex-1` la faisait s'étirer sur la hauteur du pied de page, qui
            lui-même était dicté par les colonnes latérales et leurs pastilles
            à hauteur fixe : le résultat ne suivait plus rien. Chaque élément
            se met maintenant à l'échelle pour son compte, et le pied de page
            fait la somme. Même largeur maximale que la bannière. */}
        <div className={`mx-auto flex w-full flex-col gap-2 ${HOME_MAX_W}`}>

        {/* Feature cards — explicatif — remplacées par les raccourcis serveurs
            si l'utilisateur a activé "Afficher mes serveurs sur l'accueil"
            (voir Settings.tsx) : même gabarit (3 cartes flex-1), juste le
            contenu qui change. */}
        {/* Les trois cartes arrivent l'une après l'autre. */}
        <motion.div
          variants={cardsVariants}
          initial="initial"
          animate="animate"
          className="relative flex items-stretch gap-2"
        >
          {/* Pendant que l'instance choisie tourne, les astuces recouvrent la
              rangée : on ne relance pas, les serveurs n'ont rien à offrir. */}
          <LaunchTips
            visible={gameRunning}
            showPro={yuyuPlan === 'free'}
            showHorizon={instance?.loader !== 'horizon'}
            showMenu={!!instance && instance.loader !== 'horizon' && isAgentEnabled(instance.id) && !agentBlocked}
          />
          {/* L'offre ouvre la rangée, au format des cartes voisines. */}
          <motion.div variants={cardItem} className="flex flex-1">
            <ProCard onOpen={() => navigate('/plans')} />
          </motion.div>

          {showHomeServers ? (
            <>
              {serverSlots.map((slot, i) =>
                slot ? (
                  // Enveloppe animée : la carte garde son propre rendu, on
                  // ne fait qu'ajouter son entrée en cascade et le survol.
                  <motion.div
                    // La position en plus de l'adresse : une même adresse
                    // peut figurer deux fois dans la liste du jeu.
                    key={slot.kind === 'saved' ? `${i}:${slot.server.ip}` : `suggested:${slot.server.id}`}
                    variants={cardItem}
                    whileHover={{ y: -3 }}
                    transition={{ type: 'spring', stiffness: 420, damping: 26 }}
                    className="flex flex-1"
                  >
                    {slot.kind === 'saved' ? (
                      <ServerCard server={slot.server} className="flex-1" onClick={() => handleServerClick(slot.server)} />
                    ) : (
                      <ServerCard
                        server={{ name: slot.server.name, ip: slot.server.address }}
                        badge={t('home.suggestedServer')}
                        className="flex-1"
                        onClick={() => handleSuggestionClick(slot.server)}
                      />
                    )}
                  </motion.div>
                ) : (
                  <motion.div
                    key={`empty-${i}`}
                    variants={cardItem}
                    // Un emplacement vide mène à l'écran Serveurs : au
                    // catalogue quand l'instance n'en a aucun.
                    onClick={() => navigate(savedServers.length === 0 ? '/servers?tab=catalog' : '/servers')}
                    className="flex flex-1 cursor-pointer flex-col items-center justify-center gap-1 rounded-xl px-[clamp(8px,1.4vh,12px)] py-[clamp(6px,1.1vh,10px)] text-center border-2 border-dashed border-[rgba(255,255,255,0.08)] text-[rgba(255,255,255,0.2)] text-[clamp(8px,1.15vh,10px)] transition-all duration-200 hover:border-[rgb(var(--accent)/0.4)] hover:text-[rgb(var(--accent-hover)/0.6)]"
                  >
                    {savedServers.length === 0
                      ? t('home.noServerRegistered')
                      : savedServers.length > 3
                        ? t('home.noServerPinned')
                        : t('home.noOtherServer')}
                  </motion.div>
                )
              )}
              {/* Toujours là : c'est l'entrée de l'écran Serveurs (mes
                  serveurs, catalogue, ajout). Au-dessus, le nuage de la
                  sync : la liste des serveurs voyage avec l'instance. */}
              <div className="flex w-9 flex-shrink-0 flex-col gap-1.5">
                {instance && (
                  <span className="flex h-7 items-center justify-center rounded-xl border border-[rgba(255,255,255,0.05)] bg-[rgba(255,255,255,0.02)]">
                    <SyncMark instance={instance} size={13} />
                  </span>
                )}
                <button
                  onClick={() => navigate('/servers')}
                  title={t('home.allServers')}
                  className="flex min-h-0 flex-1 items-center justify-center rounded-xl bg-[rgba(255,255,255,0.02)] border border-[rgba(255,255,255,0.05)] text-[rgba(255,255,255,0.35)] transition-all duration-150 hover:bg-[rgb(var(--accent)/0.06)] hover:border-[rgb(var(--accent-hover)/0.25)] hover:text-white"
                >
                  <svg viewBox="0 0 24 24" fill="currentColor" width={13} height={13}>
                    <circle cx="12" cy="5" r="1.8" /><circle cx="12" cy="12" r="1.8" /><circle cx="12" cy="19" r="1.8" />
                  </svg>
                </button>
              </div>
            </>
          ) : (
            FEATURES.map((f, i) => (
              <motion.div
                key={i}
                variants={cardItem}
                whileHover={f.path ? { y: -3 } : undefined}
                transition={{ type: 'spring', stiffness: 420, damping: 26 }}
                onClick={f.path ? () => navigate(f.path!) : undefined}
                className={`flex flex-1 flex-col gap-1.5 rounded-xl px-[clamp(8px,1.4vh,12px)] py-[clamp(6px,1.1vh,10px)] transition-all duration-150 bg-[rgba(255,255,255,0.02)] border border-[rgba(255,255,255,0.05)] ${f.path ? 'cursor-pointer opacity-100' : 'cursor-default opacity-100'} ${f.path ? 'hover:bg-[rgb(var(--accent)/0.06)] hover:border-[rgb(var(--accent-hover)/0.25)]' : ''}`}
              >
                <div className="flex items-center gap-1.5 text-[rgba(255,255,255,0.35)]">
                  <span className="flex-shrink-0 text-[clamp(12px,1.6vh,16px)]">{f.icon}</span>
                  <span className="text-[clamp(9px,1.3vh,11px)] font-bold text-[rgba(255,255,255,0.6)] whitespace-nowrap">
                    {f.title}
                  </span>
                </div>
                <p className="text-[clamp(8px,1.15vh,10px)] text-[rgba(255,255,255,0.28)] leading-[1.55] m-0">
                  {f.desc}
                </p>
              </motion.div>
            ))
          )}
        </motion.div>

        {/* Les panneaux de l'instance, sous les serveurs : mods et packs,
            une ligne chacun, dépliables vers le haut. En opacité seule : un
            `transform` resté sur un ancêtre rendrait le voile `fixed` du
            panneau relatif à lui. */}
        <motion.div
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          transition={{ duration: 0.32, ease: EASE_OUT, delay: 0.28 }}
          className="min-w-0"
        >
          <InstanceShelf instance={instance} running={gameRunning} />
        </motion.div>

        </div>{/* fin zone principale */}

        {/* Copyright + legal — le trait du haut du pied de page suffit à
            séparer : celui qui était ici le doublait. */}
        <div className={`mx-auto flex w-full items-center justify-between ${HOME_MAX_W}`}>
          <span className="text-[clamp(9px,1.2vh,11px)] text-[rgba(255,255,255,0.15)] font-medium">
            {t('home.copyright')}
          </span>
          <div className="flex items-center gap-4">
            {[
              { lbl: t('home.legal.licence'), tab: 'licence' },
              { lbl: t('home.legal.confidentialite'), tab: 'confidentialite' },
              { lbl: t('home.legal.conditions'), tab: 'conditions' },
            ].map(({ lbl, tab }) => (
              <button
                key={lbl}
                onClick={() => navigate(`/legal?tab=${tab}`)}
                className="transition-colors duration-150 text-[clamp(9px,1.2vh,11px)] text-[rgba(255,255,255,0.18)] font-medium hover:text-[rgba(255,255,255,0.5)]"
              >
                {lbl}
              </button>
            ))}
          </div>
        </div>

      </motion.div>

      {showInstanceSwitch && (
        <InstanceSwitchModal
          instances={instances}
          selectedInstanceId={selectedInstanceId}
          onClose={() => setShowInstanceSwitch(false)}
          onSelect={setSelectedInstanceId}
        />
      )}

      {showAgentModal && instance && (
        <AgentModal
          mcVersion={instance.mc_version}
          loader={instance.loader}
          enabled={isAgentEnabled(instance.id)}
          onChange={(value) => setAgentEnabled(instance.id, value)}
          onClose={() => setShowAgentModal(false)}
        />
      )}

      {/* Serveur proposé qui n'accepte pas la version de l'instance choisie */}
      {joinRequest && <JoinServerModal request={joinRequest} onClose={() => setJoinRequest(null)} />}

      {pendingServer && (
        <ServerConfirmModal
          server={pendingServer}
          onClose={() => setPendingServer(null)}
          onConfirm={() => { launch(pendingServer.ip); setPendingServer(null) }}
        />
      )}
    </div>
    </div>
  )
}
