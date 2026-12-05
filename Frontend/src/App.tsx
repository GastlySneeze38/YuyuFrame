import { lazy, Suspense, useEffect, useRef, useState, type ComponentType } from 'react'
import { Navigate, Route, Routes, useLocation, useNavigate } from 'react-router-dom'
import { getCurrentWindow } from '@tauri-apps/api/window'
import { TitleBar } from '@/components/TitleBar'
import { UpdateChecker } from '@/components/UpdateChecker'
import { ErrorToast } from '@/components/ui/ErrorToast'
import { FleetNotices } from '@/components/FleetNotices'
import { InviteStack } from '@/components/friends/InviteCards'
import { PasswordChangeModal } from '@/components/account/PasswordChangeModal'
import { EmailVerifyModal } from '@/components/account/EmailVerifyModal'
import { PageTransition } from '@/components/PageTransition'
import { ErrorBoundary } from '@/components/ErrorBoundary'
import { PlanGate } from '@/components/PlanGate'
import { ModalQueueHost } from '@/components/ModalQueueHost'
import { JoinServerModal, type JoinRequest } from '@/components/servers/JoinServerModal'
import { ShareImportModal } from '@/components/instances/ShareImportModal'
import { OptionsLinkModal } from '@/components/instances/OptionsShare'
import { SettingsLinkModal } from '@/components/settings/SettingsShare'
import { shareLinkKind, type ShareLinkKind } from '@/lib/shareLink'
import { pushPendingSkinLink } from '@/lib/skinLink'
import { useStore, type Lang } from '@/stores/useStore'
import { background, politeInterval } from '@/lib/netQueue'
import { ipLanguage, systemLanguage } from '@/i18n/detect'
import { useModalQueue } from '@/stores/useModalQueue'
import { accountPending, serverReachable, setAccountPending } from '@/lib/onboardingAccount'
import { useSupportWatch, POLL_MS as SUPPORT_POLL_MS } from '@/stores/useSupportWatch'
import { useCrashWatch } from '@/stores/useCrashWatch'
import { setLaunchStep, useLaunchStatusEvents } from '@/stores/useLaunchStatus'
import { useCosmetics } from '@/stores/useCosmetics'
import { listenFriendEvents, useFriends } from '@/stores/useFriends'
import { useDemo } from '@/stores/useDevFlags'
import { demoFriends } from '@/lib/friendsDemo'
import { demoData as competitiveDemo } from '@/lib/competitive'
import { api } from '@/api/client'
import { showError, showNotice } from '@/stores/useErrorToast'
import { t } from '@/i18n'
import { AUTH_SYSTEM_VERSION, YUYU_AUTH_VERSION } from '@/config/authVersion'
import { useTauriEvent } from '@/hooks/useTauriEvent'
import { parseFriendUrl, parseInviteUrl, parseJoinUrl } from '@/lib/joinLink'
import { inTauri } from '@/lib/platform'
import { startHeadPreload } from '@/lib/headPreload'
import { isLinkUrl, parseLinkCode, pushLinkCode } from '@/lib/deviceLink'
import { matches as isMobileNow, useIsMobile } from '@/mobile/useIsMobile'
import { finishSplash, splashActive, useSplashGone, useSplashRevealed } from '@/lib/bootSplash'
import { DRAWER_ROOTS, NavDrawer } from '@/mobile/ui/NavDrawer'
import { HorizonResourcesSheet } from '@/components/settings/HorizonIosResources'
import { launchInstance } from '@/mobile/home/useMobileLaunch'
import { KeptTabs } from '@/mobile/KeptTabs'
import { useProfileSync } from '@/lib/profileSync'
import { SyncNotice } from '@/components/sync/SyncNotice'

// Chargées à la demande — évite de tout regrouper dans un seul chunk JS au
// premier chargement (pages secondaires comme Legal/Information/Stats
// n'ont pas besoin d'être prêtes avant que l'utilisateur les visite).
//
// Chaque page garde son import dans `PAGE_IMPORTS` : une fois la première
// page à l'écran, on les charge toutes en tâche de fond (`preloadPages`).
// Sans ça, chaque première visite suspendait le rendu le temps d'aller
// chercher son morceau de JS, et l'écran d'attente clignotait 50 ms — assez
// pour se voir, pas assez pour vouloir le montrer.
const PAGE_IMPORTS = [
  () => import('@/pages/Login'),
  () => import('@/pages/Home'),
  () => import('@/pages/Instances'),
  () => import('@/pages/Mods'),
  () => import('@/pages/Settings'),
  () => import('@/pages/Information'),
  () => import('@/pages/Legal'),
  () => import('@/pages/YuyuLogin'),
  () => import('@/pages/Sync'),
  () => import('@/pages/SyncInstance'),
  () => import('@/pages/Features'),
  () => import('@/pages/Support'),
  () => import('@/pages/Plans'),
  () => import('@/pages/Stats'),
  () => import('@/pages/Backup'),
  () => import('@/pages/Competitive'),
  () => import('@/pages/Missions'),
  () => import('@/pages/Servers'),
  () => import('@/pages/SeasonPass'),
  () => import('@/pages/JvmProfiles'),
  () => import('@/pages/JvmProfileEditor'),
  () => import('@/pages/Skins'),
  () => import('@/pages/SkinCatalog'),
  () => import('@/pages/SkinEditor'),
]

/** Parties (sur trente jours) à partir desquelles on ose demander un avis. */
const REVIEW_MIN_SESSIONS = 10
/** Délai après un plantage pendant lequel on ne demande rien à personne. */
const REVIEW_CRASH_GRACE_MS = 20_000

// Sur téléphone, seulement les onglets de la barre du bas (`MOBILE_TABS`). Tout
// précharger, comme sur PC, demandait 64 fichiers d'un coup, dont l'éditeur de
// skin et la 3D : mesuré le 2026-11-08 sur un Galaxy A32, ils passaient avant
// l'écran d'accueil. Les autres pages se chargent à la première visite.
const MOBILE_PAGE_IMPORTS = [
  () => import('@/mobile/MobileInstances'),
  () => import('@/mobile/MobilePlans'),
  () => import('@/pages/Settings'),
  () => import('@/pages/Login'),
]

/** Pages par où le téléphone peut démarrer : attendues avant d'effacer Yuyu,
 *  pour que la première page s'affiche entière en arrivant. Une autre adresse
 *  ne fait pas attendre. */
const FIRST_SCREENS: Record<string, () => Promise<unknown>> = {
  // L'accueil, et la 3D de son personnage, créée d'avance (`prewarmSkinBust`).
  '/home': () => Promise.all([
    import('@/mobile/MobileHome'),
    import('@/components/home/SkinBust').then((m) => m.prewarmSkinBust()),
  ]),
  '/instances': () => import('@/mobile/MobileInstances'),
  '/plans': () => import('@/mobile/MobilePlans'),
  '/login': () => import('@/pages/Login'),
  '/yuyu': () => import('@/pages/YuyuLogin'),
}

/** Charge les pages restantes quand le navigateur n'a rien de mieux à faire. */
function preloadPages() {
  const run = isMobileNow()
    // Une à la fois : le téléphone sert chaque fichier par le Rust, et un écran
    // ouvert entre-temps passe devant au lieu d'attendre la file.
    ? () => void MOBILE_PAGE_IMPORTS.reduce<Promise<unknown>>((prev, load) => prev.then(() => load().catch(() => {})), Promise.resolve())
    : () => PAGE_IMPORTS.forEach((load) => void load().catch(() => {}))
  if ('requestIdleCallback' in window) window.requestIdleCallback(run, { timeout: 3000 })
  else setTimeout(run, 1500)
}

const Login = lazy(() => import('@/pages/Login'))
const Home = lazy(() => import('@/pages/Home'))
const Instances = lazy(() => import('@/pages/Instances'))
const Mods = lazy(() => import('@/pages/Mods'))
const Settings = lazy(() => import('@/pages/Settings'))
const Information = lazy(() => import('@/pages/Information'))
const Legal = lazy(() => import('@/pages/Legal'))
const YuyuLogin = lazy(() => import('@/pages/YuyuLogin'))
const Console = lazy(() => import('@/pages/Console'))
const Sync = lazy(() => import('@/pages/Sync'))
const Features = lazy(() => import('@/pages/Features'))
const Support = lazy(() => import('@/pages/Support'))
const Plans = lazy(() => import('@/pages/Plans'))
const NavbarSettings = lazy(() => import('@/pages/NavbarSettings'))
const Stats = lazy(() => import('@/pages/Stats'))
const Backup = lazy(() => import('@/pages/Backup'))
const SyncInstance = lazy(() => import('@/pages/SyncInstance'))
const Competitive = lazy(() => import('@/pages/Competitive'))
const Missions = lazy(() => import('@/pages/Missions'))
const Servers = lazy(() => import('@/pages/Servers'))
const SeasonPass = lazy(() => import('@/pages/SeasonPass'))
const Advent = lazy(() => import('@/pages/Advent'))
const JvmProfiles = lazy(() => import('@/pages/JvmProfiles'))
const JvmProfileEditor = lazy(() => import('@/pages/JvmProfileEditor'))
const Skins = lazy(() => import('@/pages/Skins'))
const SkinCatalog = lazy(() => import('@/pages/SkinCatalog'))
const SkinEditor = lazy(() => import('@/pages/SkinEditor'))
// Écrans du téléphone (`src/mobile/`), choisis par `useIsMobile`. Accueil et
// Instances pour l'instant ; les autres routes gardent l'écran du PC.
const MobileHome = lazy(() => import('@/mobile/MobileHome'))
const MobileInstances = lazy(() => import('@/mobile/MobileInstances'))
const MobileYuyuAccount = lazy(() => import('@/mobile/MobileYuyuAccount'))
const MobilePlans = lazy(() => import('@/mobile/MobilePlans'))
const MobileMissions = lazy(() => import('@/mobile/tools/MobileMissions').then((m) => ({ default: m.MobileMissions })))
const MobileSeasonPass = lazy(() => import('@/mobile/tools/MobileMissions').then((m) => ({ default: m.MobileSeasonPass })))
const MobileSync = lazy(() => import('@/mobile/tools/MobileSync'))
/** Onglets du téléphone gardés montés une fois visités (mobile/KeptTabs) : les
 *  destinations principales du menu, `MOBILE_TABS`. Mêmes pages que leurs
 *  routes plus bas. */
const MOBILE_KEPT_TABS: Record<string, ComponentType> = {
  '/home': MobileHome,
  '/instances': MobileInstances,
  '/plans': MobilePlans,
  '/settings': Settings,
  '/login': Login,
}
// Atelier des modales. Le `import()` est DANS la branche de développement,
// pas seulement la route : écrit dehors, Vite voyait un module importable et
// en sortait un morceau de JS livré à tout le monde — mort, mais livré.
// Ici, `import.meta.env.DEV` vaut `false` à la compilation, la branche
// disparaît, et le fichier avec elle.
const DevModals = import.meta.env.DEV ? lazy(() => import('@/pages/DevModals')) : null
// L'écran d'accueil du premier démarrage (components/onboarding/) : chargé
// seulement quand il sert, c'est-à-dire sans aucun compte sur ce PC.
const loadOnboarding = () => import('@/components/onboarding/Onboarding')
const Onboarding = lazy(loadOnboarding)

// Rien à montrer : une page qui n'est pas encore là laisse sa place vide le
// temps d'un souffle. Un aplat sombre, lui, se voyait passer.
const RouteFallback = null

// Lu au chargement du module, avant que l'aperçu navigateur n'ait posé sa
// fausse fenêtre : hors de Tauri, on est forcément la fenêtre principale.
const label = inTauri ? getCurrentWindow().label : 'main'
const isConsoleWindow = label.startsWith('mc-console-')

export default function App() {
  // Un sélecteur par champ, jamais `useStore()` entier : la racine se
  // redessinait à chaque changement du magasin, et toute l'application avec
  // elle (audit de performance, 2026-11-06). Les actions sont stables.
  const instanceSyncMode = useStore((s) => s.instanceSyncMode)
  const setInstances = useStore((s) => s.setInstances)
  const uuid = useStore((s) => s.uuid)
  const authSystemVersion = useStore((s) => s.authSystemVersion)
  const setAuthSystemVersion = useStore((s) => s.setAuthSystemVersion)
  const setUser = useStore((s) => s.setUser)
  const setInstanceRunning = useStore((s) => s.setInstanceRunning)
  const applyInstanceIdMigrations = useStore((s) => s.applyInstanceIdMigrations)
  const setApiOnline = useStore((s) => s.setApiOnline)
  const allowBackground = useStore((s) => s.allowBackground)
  const syncGameSettings = useStore((s) => s.syncGameSettings)
  // Mot de passe provisoire donné par le support : la modale s'impose tant
  // qu'il n'est pas changé (le serveur refuse tout le reste).
  const applyDetectedLanguage = useStore((s) => s.applyDetectedLanguage)
  const language = useStore((s) => s.language)
  const passwordResetRequired = useStore((s) => s.yuyuSignedIn && s.yuyuPasswordResetRequired)
  // « Plus tard » : la fenêtre ne s'ouvre plus d'office pour cette session ;
  // la bannière de l'accueil et l'écran Compte permettent d'y revenir.
  const passwordLater = useStore((s) => s.yuyuPasswordLater)
  const setPasswordLater = useStore((s) => s.setYuyuPasswordLater)
  const emailVerificationRequired = useStore((s) => s.yuyuSignedIn && s.yuyuEmailVerificationRequired)
  // « Plus tard » sur la fenêtre de confirmation : elle ne revient pas avant
  // le prochain démarrage ou la prochaine connexion. La page Compte garde
  // l'avertissement et le bouton pour confirmer.
  const [verifyLater, setVerifyLater] = useState(false)
  // Ni compte YuyuFrame ni compte Minecraft : l'écran d'accueil par étapes
  // prend toute la fenêtre jusqu'à ce qu'on en sorte. Décidé au démarrage
  // (le magasin est relu tel qu'il a été enregistré), puis tenu : se
  // connecter pendant l'accueil ne le referme pas, c'est lui qui finit.
  const [onboarding, setOnboarding] = useState(
    () => !isConsoleWindow && !useStore.getState().yuyuSignedIn && !useStore.getState().uuid,
  )
  // Ce lancement ouvre sur l'accueil : appli tout juste installée (ou plus
  // aucun compte). Les messages faits pour ceux qui avaient déjà l'appli —
  // notes de version, « reconnecte-toi » — n'ont rien à lui dire.
  const firstRunRef = useRef(onboarding)
  // Ouvert par Ctrl+Maj+O (développement) : toutes les étapes, même faites.
  const [onboardingPreview, setOnboardingPreview] = useState(false)
  // Sync du compte (réglages du launcher, comptes hors ligne, skins publiés),
  // pour un abonné seulement : `lib/profileSync.ts`.
  useProfileSync()
  useEffect(() => {
    if (!emailVerificationRequired) setVerifyLater(false)
  }, [emailVerificationRequired])
  // Les têtes de toute l'interface, préparées en arrière-plan dès le lancement.
  useEffect(() => startHeadPreload(), [])
  // Les trois modales de démarrage ne sont plus des drapeaux locaux : elles
  // sont déposées dans la file, qui décide de l'ordre et n'en montre qu'une
  // à la fois (voir stores/useModalQueue.ts).
  const pushModal = useModalQueue((s) => s.push)
  const navigate = useNavigate()
  const yuyuSignedIn = useStore((s) => s.yuyuSignedIn)

  // Compte YuyuFrame laissé en attente faute de serveur (`lib/onboardingAccount`) :
  // l'accueil revient le proposer dès que le serveur répond — au lancement,
  // puis toutes les deux minutes tant que l'appli tourne.
  useEffect(() => {
    if (isConsoleWindow || onboarding || yuyuSignedIn) return
    if (!accountPending()) return
    let stopped = false
    const probe = () => {
      void serverReachable().then((up) => {
        if (up && !stopped && !useStore.getState().yuyuSignedIn) setOnboarding(true)
      })
    }
    probe()
    const timer = window.setInterval(probe, 2 * 60_000)
    return () => {
      stopped = true
      window.clearInterval(timer)
    }
  }, [onboarding, yuyuSignedIn])
  useEffect(() => {
    if (yuyuSignedIn) setAccountPending(false)
  }, [yuyuSignedIn])

  const refreshSupportWatch = useSupportWatch((s) => s.refresh)
  const clearSupportWatch = useSupportWatch((s) => s.clear)
  const refreshCrashWatch = useCrashWatch((s) => s.refresh)
  const clearCrashWatch = useCrashWatch((s) => s.clear)
  const [joinRequest, setJoinRequest] = useState<JoinRequest | null>(null)
  /** Lien de partage cliqué (`lib/shareLink.ts`), par sorte. */
  const [shareLink, setShareLink] = useState<{ kind: ShareLinkKind; link: string } | null>(null)
  const addInstance = useStore((s) => s.addInstance)
  const setSelectedInstanceId = useStore((s) => s.setSelectedInstanceId)
  // Le même protocole porte rejoindre un ami (`join`) et tous les liens de
  // partage (`Backend/src/share_link/mod.rs`). Une sorte de lien nouvelle = une
  // branche dans le rendu plus bas.
  // Un lien long arrive en parties : une partie cliquée pendant que la
  // fenêtre de la même sorte est ouverte s'ajoute aux précédentes (le champ
  // `ShareLinkInput` compte ce qu'il a et ce qui manque).
  const handleDeepLink = (url: string) => {
    // Le QR code d'un appareil déjà connecté (`yuyuframe://link/…`) : sans
    // compte, l'écran d'accueil s'ouvre et s'en sert pour se connecter.
    if (isLinkUrl(url)) {
      const code = parseLinkCode(url)
      if (!code) return
      if (useStore.getState().yuyuSignedIn) showNotice(t('onboarding.link.alreadySignedIn'))
      else {
        setOnboarding(true)
        pushLinkCode(code)
      }
      return
    }
    const kind = shareLinkKind(url)
    // Un skin ne s'ouvre pas dans une fenêtre d'ici : il part dans l'éditeur,
    // qui le propose comme base de dessin (`lib/skinLink.ts`). Si l'éditeur
    // est déjà ouvert, on n'y renavigue pas — ça changerait de compte.
    if (kind === 'skin') {
      pushPendingSkinLink(url)
      if (!window.location.href.includes('/skins/editor')) navigate('/skins/editor')
    } else if (kind) setShareLink((prev) => (prev?.kind === kind ? { kind, link: `${prev.link}\n${url}` } : { kind, link: url }))
    else if (parseInviteUrl(url)) void openInvite(parseInviteUrl(url)!)
    else if (parseFriendUrl(url)) {
      // L'ajout d'ami vit dans le panneau des amis, ouvert depuis l'accueil.
      useFriends.getState().askAdd(parseFriendUrl(url)!)
      if (!window.location.href.includes('/home')) navigate('/home')
    } else setJoinRequest(parseJoinUrl(url))
  }
  /** Une invitation ouverte depuis son message privé Discord : relue sur le
   *  serveur (elle doit m'être adressée et vivre encore), puis la fenêtre
   *  « Rejoindre » sur la bonne adresse et la bonne instance. */
  const openInvite = async (invite: string) => {
    try {
      const found = await api.friends.getInvite(invite)
      useFriends.getState().dropInvite(invite)
      setJoinRequest({ ip: found.server, mcVersion: found.mc_version, loader: found.loader, inviter: found.username })
    } catch (e) {
      showError(e)
    }
  }
  // Calculé une seule fois au montage (avant tout re-render) — comparé puis
  // consommé dans les callbacks de démarrage ci-dessous, jamais relu après.
  const needsReconnectRef = useRef(authSystemVersion < AUTH_SYSTEM_VERSION)
  // Décidé une fois la liste des comptes chargée (voir plus bas).
  const offlineReminderRef = useRef(false)
  /** Horodatage du dernier plantage signalé — voir `considerReviewPrompt`. */
  const lastCrashAt = useRef(0)

  /**
   * Demande d'avis, après une partie terminée normalement.
   *
   * Le délai n'est pas cosmétique : `game_crashed` et `game_state(false)`
   * partent de la même fin de partie, dans un ordre que rien ne garantit. En
   * décidant tout de suite, on demanderait son avis à quelqu'un dont le jeu
   * vient de planter, une demi-seconde avant que le plantage ne soit connu.
   */
  const considerReviewPrompt = () => {
    if (isConsoleWindow) return
    window.setTimeout(() => {
      if (Date.now() - lastCrashAt.current < REVIEW_CRASH_GRACE_MS) return
      api.stats.get()
        .then((stats) => {
          // Le seuil porte sur les trente derniers jours : quelqu'un qui joue
          // régulièrement en ce moment a un avis, celui qui a lancé dix
          // parties il y a deux ans n'en a plus.
          if (stats.totals.sessions < REVIEW_MIN_SESSIONS) return
          pushModal({
            kind: 'review',
            // Clé fixe : la demande est posée une fois pour toutes, refus
            // compris. C'est une question, pas un rappel.
            key: 'review-prompt',
            // …sauf sans compte connecté : la fenêtre ne peut alors rien
            // proposer d'autre que d'aller se connecter (l'avis est signé du
            // compte YuyuFrame). La retenir comme « posée » brûlerait
            // l'unique demande sur une réponse qu'on n'a pas laissé donner.
            remember: useStore.getState().yuyuSignedIn,
            data: { sessions: stats.totals.sessions },
          })
        })
        .catch(() => {})
    }, 2500)
  }

  // Monté pour toute la durée de vie de la fenêtre principale — contrairement
  // à l'ancien listener posé uniquement dans Home.tsx, qui se désabonnait dès
  // qu'on naviguait ailleurs (Instances, Réglages...). Le jeu pouvait alors se
  // fermer pendant qu'on était sur une autre page : personne ne recevait
  // `game_state`, le store gardait `running: true` indéfiniment et le bouton
  // "EN JEU..." restait bloqué jusqu'à un F5 complet qui réinitialise le store.
  // Extraits des écouteurs pour être rejoués tels quels : une partie finie
  // pendant que la fenêtre était fermée arrive par la boîte aux lettres
  // plutôt que par un événement (voir `replayMissedEvents`). Deux chemins,
  // un seul traitement — sinon l'un des deux finit par oublier une étape.
  const onGameState = ({ running, instance_id }: { running: boolean; instance_id: string }) => {
    setInstanceRunning(instance_id, running)
    // Aussi par la boîte aux lettres (`replayMissedEvents`), où l'écouteur du magasin ne passe pas.
    if (!running) setLaunchStep(instance_id, null)
    // Le Rust remonte déjà la fenêtre à la fin d'une partie (voir
    // `restore_after_game`) : cet appel n'est qu'un filet pour les fenêtres
    // masquées autrement, et il ne coûte rien quand elle est déjà visible.
    if (!running) getCurrentWindow().show().catch(() => {})
    if (!running) considerReviewPrompt()
  }

  const onGameCrashed = ({ instance_id, report_id, title, kind, recovered }: {
    instance_id: string; report_id: string; title: string; kind: string
    /** Téléphone : plantage de la dernière session, retrouvé au démarrage
     *  (`play::phone_crashes`), et non une partie qui vient de se fermer. */
    recovered?: boolean
  }) => {
    lastCrashAt.current = Date.now()
    pushModal({
      kind: 'crash',
      // Un rapport donné ne se propose qu'une fois, même après un
      // redémarrage : la clé est celle du rapport.
      key: `crash-${report_id}`,
      data: { reportId: report_id, instanceId: instance_id, title, cause: kind, recovered: !!recovered },
    })
  }

  // Monté pour toute la durée de vie de la fenêtre principale — contrairement
  // à l'ancien listener posé uniquement dans Home.tsx, qui se désabonnait dès
  // qu'on naviguait ailleurs (Instances, Réglages...). Le jeu pouvait alors se
  // fermer pendant qu'on était sur une autre page : personne ne recevait
  // `game_state`, le store gardait `running: true` indéfiniment et le bouton
  // "EN JEU..." restait bloqué jusqu'à un F5 complet qui réinitialise le store.
  useTauriEvent<{ running: boolean; instance_id: string }>('game_state', onGameState)
  // L'étape de chaque lancement, gardée quel que soit l'écran (`stores/useLaunchStatus.ts`).
  useLaunchStatusEvents()

  // Le compte Minecraft a été changé depuis le jeu (liste déroulante du client
  // intégré) : c'est le même geste que sur l'écran Comptes, l'interface suit.
  useTauriEvent<{ mc_username: string; mc_uuid: string; is_offline: boolean }>(
    'mc_account_changed',
    (account) => setUser(account.mc_username, account.mc_uuid, account.is_offline),
  )

  // Le jeu s'est fermé tout seul. Le rapport est déjà écrit sur le disque
  // (voir minecraft::crash) : la modale ne fait que demander quoi en faire.
  //
  // Écouté ici et non dans Home : la fenêtre peut être sur n'importe quel
  // écran au moment du plantage — ou masquée, si « fermer au lancement » est
  // actif. La file garde alors la demande jusqu'à ce qu'on revienne.
  useTauriEvent<{ instance_id: string; report_id: string; title: string; kind: string }>(
    'game_crashed',
    onGameCrashed,
  )

  /**
   * Rattrapage au montage : parties en cours et événements manqués.
   *
   * Deux trous se refermaient ici, tous deux dus au même fait — « masquer au
   * lancement » ne cache pas la fenêtre, il la FERME, et la webview part avec
   * elle :
   *
   * - la liste des instances en cours ne vivait que dans le magasin de la
   *   page ; la fenêtre recréée repartait vide et proposait de relancer une
   *   instance déjà en train de tourner. Le Rust, lui, n'a rien oublié ;
   * - la fin de partie et le plantage étaient annoncés pendant que personne
   *   n'écoutait, donc ni la modale de plantage ni la demande d'avis
   *   n'arrivaient jamais. Le Rust les a mis de côté.
   *
   * L'ordre compte : les parties en cours d'abord, puis les événements, qui
   * peuvent justement dire qu'une partie s'est terminée.
   */
  useEffect(() => {
    if (isConsoleWindow) return
    api.launch.running()
      .then((ids) => ids.forEach((id) => setInstanceRunning(id, true)))
      .catch(() => {})
      .then(() => api.pending.take())
      .then((events) => {
        for (const event of events ?? []) {
          if (event.name === 'game_state') onGameState(event.payload as Parameters<typeof onGameState>[0])
          else if (event.name === 'game_crashed') onGameCrashed(event.payload as Parameters<typeof onGameCrashed>[0])
          else if (event.name === 'game_open_profile') openMyProfile()
          else if (event.name === 'game_open_friends') openFriendsPanel(event.payload as { target?: string; id?: string } | null)
        }
      })
      .catch(() => {})
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])

  /**
   * Langue du premier démarrage — voir `i18n/detect.ts`.
   *
   * Deux temps volontairement : la langue du système s'applique tout de
   * suite, puis le pays d'où l'on se connecte la corrige s'il dit autre
   * chose. Sans ce premier temps, l'interface s'afficherait en français le
   * temps d'un aller-retour réseau.
   *
   * Tourne à chaque démarrage tant que l'utilisateur n'a pas choisi sa langue
   * dans les réglages : un premier lancement hors ligne ne doit pas le figer
   * dans une langue qu'il n'a pas demandée.
   */
  useEffect(() => {
    if (isConsoleWindow || useStore.getState().languagePicked) return
    let alive = true
    const apply = (lang: Lang | null) => {
      // Une langue choisie entre-temps dans les réglages a toujours le
      // dernier mot : la détection arrive après, elle ne doit pas l'écraser.
      if (lang && alive && !useStore.getState().languagePicked) applyDetectedLanguage(lang)
    }
    apply(systemLanguage())
    ipLanguage().then(apply)
    return () => { alive = false }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])

  // La langue des e-mails du compte suit celle de l'interface : le Rust
  // l'envoie au serveur à la prochaine connexion ou au prochain
  // rafraîchissement de session (au plus 15 minutes).
  useEffect(() => {
    if (isConsoleWindow) return
    api.locale.setUiLanguage(language).catch(() => {})
  }, [language])

  // Lien yuyuframe://join?... — bouton "Rejoindre" de la Rich Presence
  // Discord d'un ami (voir discord.rs::build_join_url). Deux chemins
  // d'arrivée, voir commands::deep_link côté Rust :
  // - app pas encore ouverte : l'URL était dans les arguments de lancement,
  //   récupérée ici au montage via take_pending_deep_link (mailbox one-shot,
  //   pas un event, pour ne pas dépendre d'un timing de montage React) ;
  // - app déjà ouverte : `tauri_plugin_single_instance` réémet directement
  //   l'event `deep_link_join` (pas de risque de le perdre, ce listener est
  //   monté depuis longtemps).
  useEffect(() => {
    if (isConsoleWindow) return
    api.deepLink.takePending().then((url) => {
      if (url) handleDeepLink(url)
    }).catch(() => {})
  }, [])

  // Le réglage « continuer en arrière-plan » vit dans le magasin persisté,
  // mais c'est la boucle d'événements de Tauri qui décide de laisser ou non
  // le processus s'éteindre — elle est synchrone et ne peut rien lire. On le
  // lui pousse donc dès le démarrage, puis à chaque changement (Settings).
  useEffect(() => {
    if (isConsoleWindow) return
    api.window.setBackgroundAllowed(allowBackground).catch(() => {})
  }, [allowBackground])

  // Même raison pour « synchroniser les paramètres Minecraft » : c'est le
  // backend qui applique le modèle à chaque instance créée, quel que soit
  // l'écran d'où vient la création. Il lui faut donc sa propre copie du
  // réglage — avant, chaque appelant devait y penser, et celui de la
  // restauration cloud ne le faisait pas.
  useEffect(() => {
    if (isConsoleWindow) return
    api.instances.setSyncGameSettings(syncGameSettings).catch(() => {})
  }, [syncGameSettings])

  useTauriEvent<string>('deep_link_join', (url) => {
    handleDeepLink(url)
  })

  /** « Personnaliser » sur la carte de joueur du menu en jeu : mon profil,
   *  dans le panneau des amis de l'accueil (bannière, couleur, titre). */
  function openMyProfile() {
    useFriends.getState().askMyProfile()
    if (!window.location.href.includes('/home')) navigate('/home')
  }
  useTauriEvent('game_open_profile', () => openMyProfile())

  /** L'onglet Amis du menu en jeu : « Ajouter un ami » (`add`) ou la fiche
   *  d'un ami (`friend` + son identifiant public), dans le panneau des amis. */
  function openFriendsPanel(payload: { target?: string; id?: string } | null) {
    const target = payload?.target === 'friend' && payload.id ? 'friend' : 'add'
    useFriends.getState().askPanel(target, target === 'friend' ? payload?.id : undefined)
    if (!window.location.href.includes('/home')) navigate('/home')
  }
  useTauriEvent<{ target?: string; id?: string }>('game_open_friends', (payload) => openFriendsPanel(payload))

  // Les trois demandes de démarrage sont déposées sans se soucier les unes
  // des autres : l'ordre appartient à la file, plus à ce bloc. C'est le seul
  // changement de fond ici — avant, chaque branche devait connaître les
  // suivantes, et la chaîne se recopiait dans les `onClose`.
  //
  // `isOffline` du store est un instantané persisté (voir partialize dans
  // useStore.ts) qui n'est resynchronisé qu'en repassant par Login/YuyuLogin
  // — au démarrage normal, l'app route direct vers /home sans jamais
  // revalider ce flag. Un `isOffline: true` persisté un jour (test du
  // compte hors ligne, switch antérieur...) redéclenchait donc le rappel à
  // chaque lancement même une fois de retour sur un compte Microsoft en
  // ligne. On revalide contre le compte actif réel avant de décider.
  const queueStartupModals = (hasAccount: boolean) => {
    if (needsReconnectRef.current && hasAccount) {
      pushModal({ kind: 'reconnect', key: `reconnect-${AUTH_SYSTEM_VERSION}`, data: null })
    }
    if (offlineReminderRef.current) {
      // `remember: false` : ce n'est pas une nouvelle à annoncer une fois mais
      // un état à rappeler tant qu'il dure. Retenue pour toujours, la modale
      // ne serait vue qu'au tout premier lancement en compte hors ligne.
      pushModal({ kind: 'offlineReminder', key: 'offline-reminder', data: null, remember: false })
    }
  }

  useEffect(() => {
    if (isConsoleWindow) return
    // Marqué comme vu tout de suite (best-effort, comme pendingPatchNotes) —
    // un crash entre ce marquage et l'affichage effectif de la modale plus
    // bas ne redéclenchera pas ReconnectModal au prochain lancement, mais
    // évite surtout de la répéter à chaque démarrage une fois vue une fois.
    if (needsReconnectRef.current) setAuthSystemVersion(AUTH_SYSTEM_VERSION)
    // Première ouverture d'une version qui monte YUYU_AUTH_VERSION : le
    // serveur a fermé toutes les sessions YuyuFrame. On oublie la nôtre tout
    // de suite plutôt que d'attendre le premier appel refusé — sinon l'écran
    // se croit connecté le temps de s'en apercevoir, et la déconnexion
    // arriverait par un message d'erreur au lieu d'une explication. Marqué
    // avant le reste, pour la même raison que la ligne du dessus.
    const { yuyuAuthVersion, setYuyuAuthVersion, clearYuyuSession, yuyuSignedIn: hadSession } = useStore.getState()
    if (yuyuAuthVersion < YUYU_AUTH_VERSION) {
      setYuyuAuthVersion(YUYU_AUTH_VERSION)
      // Seulement pour qui AVAIT une session : une appli tout juste installée
      // part aussi de 0 et n'a jamais été connectée, lui dire « tu as été
      // déconnecté » serait faux (corrigé le 2026-11-28).
      if (hadSession) {
        clearYuyuSession()
        // Côté Rust : oublie le jeton (coffre du système compris). L'appel de
        // fermeture au serveur échouera sur une session déjà fermée, c'est prévu.
        api.yuyu.logout().catch(() => {})
        pushModal({ kind: 'yuyuReconnect', key: `yuyu-reconnect-${YUYU_AUTH_VERSION}`, data: null })
      }
    }
    api.mc.accounts()
      .then((accs) => {
        const active = accs.find((a) => a.is_active)
        if (active) setUser(active.mc_username, active.mc_uuid, active.is_offline)
        // Un seul compte Microsoft enregistré prouve que le jeu est acheté :
        // pas de rappel d'achat, même si le compte actif est hors ligne.
        offlineReminderRef.current = !!active?.is_offline && !accs.some((a) => !a.is_offline)
        queueStartupModals(!!active)
      })
      .catch((e) => {
        // Sans la liste des comptes, impossible de savoir si le jeu est
        // acheté : pas de rappel d'achat plutôt qu'un rappel à tort.
        console.error('[App] liste des comptes Minecraft :', e)
        queueStartupModals(!!uuid)
      })
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])

  useEffect(() => {
    if (isConsoleWindow) return
    // Migration one-shot des ids d'instance legacy → nouveau format lisible
    // (voir migrate_legacy_instance_ids côté backend, lib.rs) — remappe les
    // clés persistées ici (favoris, mods épinglés...) qui référencent encore
    // l'ancien id, AVANT de charger la liste d'instances : sans ça,
    // `selectedInstanceId` ne correspondrait plus à rien dans la liste
    // fraîchement rechargée et l'accueil se retrouverait sans instance
    // sélectionnée après la mise à jour. Best-effort : une erreur ici ne
    // bloque jamais le chargement des instances qui suit.
    api.instances.getIdMigrations()
      .then(applyInstanceIdMigrations)
      .catch(() => {})
      .finally(() => {
        api.instances.startupSync(instanceSyncMode)
          .then(() => api.instances.list())
          .then(setInstances)
          .catch(showError)
      })

    // Rafraîchit le token Minecraft au démarrage et périodiquement — sinon
    // le seul refresh qui se produisait était celui déclenché par
    // launch_game/mc_switch, donc un token expiré pouvait rester invalide
    // pendant toute une session passée sans lancer de jeu.
    api.auth.status().catch(() => {})
    const interval = setInterval(() => {
      api.auth.status().catch(() => {})
    }, 10 * 60 * 1000)
    return () => clearInterval(interval)
  }, [])

  // Connectivité LauncherAPI — purement indicative (petit badge dans la
  // TitleBar, voir apiOnline dans useStore), jamais de blocage ni de toast :
  // `yuyu_ping` ne rejette jamais (voir commands::account::yuyu::yuyu_ping),
  // donc pas de .catch() nécessaire ici.
  useEffect(() => {
    if (isConsoleWindow) return
    const ping = () => api.yuyu.ping().then(setApiOnline)
    ping()
    // En pause fenêtre cachée ou partie en cours (`lib/netQueue`). Toutes les
    // 5 minutes (45 s avant le 2026-12-02) : elle ne sert qu'à une pastille,
    // et le retour sur la fenêtre relit tout de suite.
    let lastFocus = Date.now()
    const onFocus = () => {
      if (Date.now() - lastFocus < 60_000) return
      lastFocus = Date.now()
      ping()
    }
    window.addEventListener('focus', onFocus)
    const stop = politeInterval(ping, 5 * 60 * 1000)
    return () => {
      stop()
      window.removeEventListener('focus', onFocus)
    }
  }, [])

  /**
   * Notes de version — celles du site (back-office → Contenu → Patch notes).
   *
   * Elles venaient d'une annonce de flotte à l'emplacement `modal`, créée
   * dans un tout autre écran : deux endroits nommés « notes de version », et
   * publier dans celui auquel on pense n'affichait rien dans le launcher.
   * Une seule source désormais — la même note part sur le site, sur Discord
   * et ici.
   *
   * La clé porte l'identifiant de la note : corrigée dans le back-office elle
   * garde le sien et ne réapparaît pas à ceux qui l'ont déjà lue, tandis
   * qu'une nouvelle note est une nouvelle clé. La file refuse d'elle-même ce
   * qui a déjà été vu.
   */
  useEffect(() => {
    if (isConsoleWindow) return
    // Après le premier affichage (`lib/netQueue`) : la modale n'est pas
    // l'écran, elle peut attendre que l'accueil ait reçu ses données.
    background(() =>
      api.patchNotes.latest()
        .then((note) => {
          if (!note) return
          // Appli tout juste installée : ces notes sont celles de la version
          // qu'on vient de télécharger. Retenues comme lues, sans les montrer ;
          // la suivante s'affichera normalement.
          if (firstRunRef.current) {
            useModalQueue.getState().markSeen(`patch-note-${note.id}`)
            return
          }
          pushModal({
            kind: 'patchNotes',
            key: `patch-note-${note.id}`,
            data: { title: note.title, version: note.version, body: note.body, publishedAt: note.published_at },
          })
        })
        .catch(() => {}),
    )
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])

  // Pastille du support et des rapports de plantage : sans cette veille, une
  // réponse de l'équipe — ou le statut donné à un plantage envoyé — n'était
  // visible qu'en allant soi-même sur l'écran Support. Relues au démarrage
  // puis périodiquement, et remises à zéro dès qu'il n'y a plus de compte :
  // une pastille qui survivrait à la déconnexion ne parlerait de personne.
  //
  // Les deux vont ensemble parce qu'elles éclairent la même entrée de la
  // barre de navigation, et qu'elles demandent la même chose au serveur au
  // même moment.
  useEffect(() => {
    if (isConsoleWindow) return
    if (!yuyuSignedIn) {
      clearSupportWatch()
      clearCrashWatch()
      return
    }
    const refresh = () => {
      refreshSupportWatch()
      refreshCrashWatch()
    }
    // Première lecture après le démarrage, sondage en pause quand personne
    // ne regarde (`lib/netQueue`) — le retour sur le launcher relit de
    // toute façon, juste en dessous.
    background(refresh)
    const stop = politeInterval(refresh, SUPPORT_POLL_MS)
    // Revenir sur le launcher (au retour d'une partie, d'un autre programme)
    // relit aussi, au plus une fois toutes les 15 s.
    let lastFocus = 0
    const onFocus = () => {
      if (Date.now() - lastFocus < 15_000) return
      lastFocus = Date.now()
      refresh()
    }
    window.addEventListener('focus', onFocus)
    return () => {
      stop()
      window.removeEventListener('focus', onFocus)
    }
  }, [yuyuSignedIn])

  // Mot de passe provisoire : le drapeau n'est pas gardé par l'interface d'un
  // lancement à l'autre, le Rust si (session enregistrée). Relu au démarrage,
  // sans quoi la fenêtre ne revenait qu'au premier refus du serveur.
  useEffect(() => {
    if (isConsoleWindow || !yuyuSignedIn) return
    api.yuyu.status()
      .then((s) => { if (s.password_reset_required) useStore.getState().setYuyuPasswordResetRequired(true) })
      .catch(() => {})
  }, [yuyuSignedIn])

  // Notifications Windows (envoyées par le Rust, qui ne voit pas le magasin) :
  // on lui donne les deux réglages au démarrage et à chaque changement.
  const osNotifications = useStore((s) => s.osNotifications)
  const friendOnlineNotify = useStore((s) => s.friendOnlineNotify)
  useEffect(() => {
    if (isConsoleWindow) return
    api.notifications.configure(osNotifications, friendOnlineNotify).catch(() => {})
  }, [osNotifications, friendOnlineNotify])

  // La pastille de l'icône dans la barre des tâches, comme Discord : demandes
  // d'ami et invitations en attente, réponses du support, rapports de
  // plantage mis à jour — la même somme que les pastilles de l'interface.
  const pendingRequests = useFriends((s) => (s.list?.incoming.length ?? 0) + s.invites.length)
  const supportUnread = useSupportWatch((s) => s.unread)
  const crashUpdates = useCrashWatch((s) => s.updates)
  useEffect(() => {
    if (isConsoleWindow) return
    api.notifications.setBadge(pendingRequests + supportUnread + crashUpdates).catch(() => {})
  }, [pendingRequests, supportUnread, crashUpdates])

  // Amis : le launcher relaie le flux temps réel du serveur (`friends_event`) ;
  // le magasin tient la liste et prévient (demande reçue, nouvel ami, ami en
  // ligne). Sans compte, la liste est oubliée. Le premier événement du flux
  // (`ready`) charge la liste : pas d'appel en plus ici.
  const clearFriends = useFriends((s) => s.clear)
  useEffect(() => {
    if (isConsoleWindow) return
    if (!yuyuSignedIn || emailVerificationRequired) {
      clearFriends()
      return
    }
    let stop: (() => void) | null = null
    let cancelled = false
    listenFriendEvents().then((unlisten) => {
      if (cancelled) unlisten()
      else stop = unlisten
    })
    // Le flux a pu s'ouvrir avant que l'interface n'écoute : on charge quand même une fois.
    void useFriends.getState().refresh()
    return () => {
      cancelled = true
      stop?.()
    }
  }, [yuyuSignedIn, emailVerificationRequired])

  // Le menu YuyuFrame en jeu demande ses amis au launcher par le canal du
  // jeu : avec l'interrupteur « données de démonstration » de l'atelier, il
  // reçoit les mêmes amis de démo que le panneau du launcher. Le Rust
  // l'ignore en build release.
  const demoData = useDemo()
  useEffect(() => {
    if (isConsoleWindow) return
    void api.friends.gameDemo(demoData ? demoFriends() : null).catch(() => {})
    // L'onglet Missions du menu en jeu, sur le même interrupteur.
    void api.pass.gameDemo(demoData ? competitiveDemo('Steve').challenges : null).catch(() => {})
  }, [demoData])

  // Ce que le compte a débloqué pour le launcher (couleurs de l'interface) et
  // le calendrier de l'avent du moment : lus au démarrage et au retour sur le
  // launcher (au plus une fois toutes les 10 min) ; oubliés sans compte.
  const clearCosmetics = useCosmetics((s) => s.clear)
  useEffect(() => {
    if (isConsoleWindow) return
    if (!yuyuSignedIn || emailVerificationRequired) {
      clearCosmetics()
      return
    }
    const refresh = () => void useCosmetics.getState().refresh()
    background(refresh)
    let last = Date.now()
    const onFocus = () => {
      if (Date.now() - last < 10 * 60_000) return
      last = Date.now()
      refresh()
    }
    window.addEventListener('focus', onFocus)
    return () => window.removeEventListener('focus', onFocus)
  }, [yuyuSignedIn, emailVerificationRequired, demoData])

  // Comptes Minecraft connus du serveur. L'envoi fait à la connexion ne
  // suffit pas : une session ouverte avant que la liste n'existe ne repasse
  // jamais par là, et il est sauté tant que l'e-mail n'est pas confirmé. On
  // le refait donc à chaque démarrage et dès que la confirmation tombe.
  useEffect(() => {
    if (isConsoleWindow || !yuyuSignedIn || emailVerificationRequired) return
    background(() => api.yuyu.syncMinecraftAccounts().catch(() => {}))
  }, [yuyuSignedIn, emailVerificationRequired])

  // Ctrl+Maj+M → atelier des modales. Une fenêtre Tauri n'a pas de barre
  // d'adresse : sans raccourci, une route de développement est inatteignable.
  // Compilé hors de la version publiée en même temps que la route.
  useEffect(() => {
    if (!import.meta.env.DEV || isConsoleWindow) return
    const onKey = (e: KeyboardEvent) => {
      if (e.ctrlKey && e.shiftKey && (e.key === 'M' || e.key === 'm')) navigate('/dev/modals')
      // Ctrl+Maj+O : l'écran d'accueil, pour le revoir sans tout déconnecter.
      if (e.ctrlKey && e.shiftKey && (e.key === 'O' || e.key === 'o')) {
        setOnboardingPreview(true)
        setOnboarding(true)
      }
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [navigate])

  // Les autres écrans se chargent en tâche de fond une fois le premier
  // affiché : la navigation n'a plus rien à attendre.
  useEffect(preloadPages, [])

  // Sert à remettre la barrière d'erreur à zéro d'une page à l'autre.
  const location = useLocation()
  const mobile = useIsMobile()

  // L'application est prête quand la première page est chargée : Yuyu peut
  // jouer sa fin et laisser place à l'entrée de la page (lib/bootSplash.ts).
  const splashGone = useSplashGone()
  const splashRevealed = useSplashRevealed()
  useEffect(() => {
    if (!splashActive()) return
    const path = location.pathname === '/' ? '/home' : location.pathname
    const load = onboarding ? loadOnboarding : FIRST_SCREENS[path]
    void (load ? load().then(() => {}, () => {}) : Promise.resolve()).then(finishSplash)
    // Une seule fois, au démarrage.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])

  if (isConsoleWindow) {
    return (
      <Suspense fallback={RouteFallback}>
        <ErrorToast />
        <Console />
      </Suspense>
    )
  }

  return (
    // `h-dvh` et non `h-screen` (100vh) : sur téléphone, 100vh est la hauteur
    // barre d'adresse repliée, et la barre du bas passait dessous. Dans la
    // fenêtre du PC les deux valent pareil.
    <div className="flex h-dvh flex-col overflow-hidden bg-bg-primary">
      <ErrorToast />
      {/* Pas de barre de titre sur téléphone : il n'y a pas de fenêtre à
          déplacer, réduire ou fermer. */}
      {!mobile && <TitleBar />}
      <UpdateChecker />
      {/* Une seule modale de communication à la fois, dans l'ordre décidé par
          la file. Les invitations à rejoindre et le mot de passe imposé
          restent en dehors : la première répond à un geste immédiat (un clic
          sur le lien d'un ami), le second bloque tout le reste. */}
      {/* Pendant l'écran d'accueil, les modales de démarrage attendent dans
          leur file : rien ne passe devant la première impression. */}
      {!onboarding && <ModalQueueHost />}
      {joinRequest && (
        <JoinServerModal request={joinRequest} onClose={() => setJoinRequest(null)} />
      )}
      {shareLink?.kind === 'options' && (
        <OptionsLinkModal link={shareLink.link} onClose={() => setShareLink(null)} />
      )}
      {shareLink?.kind === 'settings' && (
        <SettingsLinkModal link={shareLink.link} onClose={() => setShareLink(null)} />
      )}
      {shareLink?.kind === 'instance' && (
        <ShareImportModal
          initialLink={shareLink.link}
          onClose={() => setShareLink(null)}
          onImported={(inst) => {
            addInstance(inst)
            setSelectedInstanceId(inst.id)
            setShareLink(null)
            navigate('/instances')
          }}
        />
      )}
      {!onboarding && <FleetNotices />}
      {!onboarding && <InviteStack />}
      {/* « Mis à jour depuis un autre appareil » : discret, se ferme seul. */}
      {!onboarding && <SyncNotice />}
      {passwordResetRequired && !passwordLater && (
        <PasswordChangeModal forced onClose={() => {}} onLater={() => setPasswordLater(true)} />
      )}
      {/* Après le mot de passe provisoire, jamais en même temps : le serveur
          les réclame dans cet ordre. */}
      {/* L'écran d'accueil demande le code lui-même, à son étape. */}
      {emailVerificationRequired && !passwordResetRequired && !verifyLater && !onboarding && (
        <EmailVerifyModal forced onClose={() => setVerifyLater(true)} />
      )}
      {/* Plus de `filter: brightness()` ici (2026-11-06) : remplacé par les
          thèmes d'Apparence, qui ne changent que des variables CSS. */}
      <div className="flex-1 overflow-hidden">
        {/* Suspense À L'INTÉRIEUR de la transition, jamais au-dessus : une
            page chargée à la demande suspend le rendu, et un Suspense placé
            au-dessus remplacerait tout l'arbre — AnimatePresence compris —
            par son écran d'attente, en plein milieu d'une sortie de page. Au
            retour, la présence reprenait avec une sortie qu'elle attendait
            toujours, et plus rien ne s'affichait jusqu'au rechargement.
            C'est le bug de la page blanche quand on enchaîne vite les
            écrans. */}
        {/* Rien tant que Yuyu (l'écran de démarrage du téléphone,
            lib/bootSplash.ts) attend l'application. Puis la page monte sous
            lui, retenue à son état de départ (`hold`), et fait son entrée
            quand il s'efface. Sur PC il n'y en a pas : les deux valent vrai
            d'emblée. */}
        {/* Téléphone : les onglets visités restent montés et ne font que se
            masquer (mobile/KeptTabs). La transition ci-dessous ne sert
            alors qu'aux autres pages. */}
        {onboarding && splashGone && (
          <Suspense fallback={RouteFallback}>
            <Onboarding
              ready={splashRevealed}
              preview={onboardingPreview}
              onFinished={() => {
                setOnboarding(false)
                setOnboardingPreview(false)
                navigate('/home', { replace: true })
              }}
            />
          </Suspense>
        )}
        {!onboarding && splashGone && mobile && <KeptTabs tabs={MOBILE_KEPT_TABS} hold={!splashRevealed} />}
        {!onboarding && splashGone && !(mobile && MOBILE_KEPT_TABS[location.pathname]) && (
        <PageTransition instantBetween={mobile ? DRAWER_ROOTS : undefined} hold={!splashRevealed}>
          <ErrorBoundary resetKey={location.pathname}>
          <Suspense fallback={RouteFallback}>
          <Routes>
            <Route path="/yuyu" element={<YuyuLogin />} />
            <Route path="/" element={<Navigate to="/home" replace />} />
            <Route path="/home" element={mobile ? <MobileHome /> : <Home />} />
            <Route path="/login" element={<Login />} />
            {/* Compte YuyuFrame seul, pour le téléphone ; sur PC il est dans Compte. */}
            <Route path="/yuyu-account" element={mobile ? <MobileYuyuAccount /> : <Navigate to="/login" replace />} />
            <Route path="/instances" element={mobile ? <MobileInstances /> : <Instances />} />
            <Route path="/mods" element={<Mods />} />
            <Route path="/settings" element={<Settings />} />
            <Route path="/information" element={<Information />} />
            <Route path="/legal" element={<Legal />} />
            {/* Sync et Stats restent accessibles par leur URL : elles ne
                sont plus dans la barre de l'accueil, mais dans /features. */}
            {/* La sync est payante : c'est le Rust qui tranche (PlanGate),
                pas le plan affiché par le store. */}
            <Route path="/sync" element={<PlanGate feature="sync">{mobile ? <MobileSync /> : <Sync />}</PlanGate>} />
            <Route path="/features" element={<Features />} />
            {/* Skins : pas de garde de plan, et pas d'écran séparé par type de
                compte — Microsoft et hors ligne se gèrent au même endroit,
                seule l'action d'« appliquer » diffère (voir Skins.tsx). */}
            <Route path="/skins" element={<Skins />} />
            {/* Le catalogue ne modifie jamais un compte : il désigne un skin
                et renvoie à /skins avec lui en main, où l'on confirme. */}
            <Route path="/skins/catalog" element={<SkinCatalog />} />
            {/* L'éditeur non plus ne modifie aucun compte : il dessine, et
                repasse par /skins avec son résultat en candidat. */}
            <Route path="/skins/editor" element={<SkinEditor />} />
            <Route path="/support" element={<Support />} />
            <Route path="/plans" element={mobile ? <MobilePlans /> : <Plans />} />
            {/* La barre personnalisable n'existe que sur PC. */}
            <Route path="/navbar" element={mobile ? <Navigate to="/home" replace /> : <NavbarSettings />} />
            <Route path="/stats" element={<Stats />} />
            {/* Les sauvegardes sont payantes, au même titre que la sync : le
                Rust le déclarait déjà (`plan_guard`, clé « backup ») mais
                cette route ne le lui demandait pas — l'écran s'ouvrait donc
                pour tout le monde. */}
            <Route path="/backup" element={<PlanGate feature="backup"><Backup /></PlanGate>} />
            <Route path="/sync/:syncId" element={<SyncInstance />} />
            {/* L'onglet Compétitif a pris la place de « Serveur » (tableau de
                bord du P2P, abandonné) dans la barre de l'accueil. */}
            <Route path="/competitive" element={<Competitive />} />
            {/* Missions et passe de saison, ouverts depuis Outils. */}
            <Route path="/missions" element={mobile ? <MobileMissions /> : <Missions />} />
            <Route path="/servers" element={<Servers />} />
            <Route path="/missions/pass" element={mobile ? <MobileSeasonPass /> : <SeasonPass />} />
            {/* Calendrier de l'avent : ouvert par sa ligne de saison dans le rail. */}
            <Route path="/advent" element={<Advent />} />
            <Route path="/jvm" element={<JvmProfiles />} />
            <Route path="/jvm/:profileId" element={<JvmProfileEditor />} />
            {/* Atelier des modales, uniquement en développement (Ctrl+Maj+M). */}
            {DevModals && <Route path="/dev/modals" element={<DevModals />} />}
          </Routes>
          </Suspense>
          </ErrorBoundary>
        </PageTransition>
        )}
      </div>
      {/* Le menu latéral du téléphone (remplace la barre d'onglets du bas) :
          posé une fois ici, hors de la transition de page, et ouvert par le
          bouton ☰ des en-têtes. */}
      {mobile && !onboarding && <NavDrawer />}
      {/* iPhone : télécharger les fichiers du jeu d'Horizon au lancement
          d'une instance qui n'en a pas, puis la lancer. */}
      {mobile && !onboarding && <HorizonResourcesSheet onReady={(id, server) => void launchInstance(id, server)} />}
    </div>
  )
}
