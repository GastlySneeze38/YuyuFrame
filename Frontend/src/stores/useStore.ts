import { create } from 'zustand'
import { persist } from 'zustand/middleware'
import { useShallow } from 'zustand/react/shallow'
import { clearPersistentCache } from '@/lib/persistentCache'
import type { Instance, JvmVendor, Version, Account } from '@/types'
import { AUTH_SYSTEM_VERSION } from '@/config/authVersion'
import { matches as isMobileScreen } from '@/mobile/useIsMobile'

/** Codes internes du droit, jamais affichés (LauncherAPI `billing/entitlement.rs`,
 *  2026-12-01) : `member` = cotisation seule (ne donne rien), `premium` =
 *  cotisation + service « Synchronisation cloud ». `ultimate` est un ancien
 *  code, lu comme `premium`. */
export type YuyuPlan = 'free' | 'member' | 'premium' | 'ultimate'

/** Cartes proposées en haut de la page Stats. */
export const STAT_CARD_IDS = [
  'time',
  'sessions',
  'average',
  'longest',
  'streak',
  'activeDays',
  'crashRate',
  'favorite',
] as const
export type StatCardId = (typeof STAT_CARD_IDS)[number]

/** Les quatre montrées à quelqu'un qui n'a rien choisi. */
export const DEFAULT_STAT_CARDS: StatCardId[] = ['time', 'sessions', 'average', 'streak']

export type StatsSort = 'time' | 'sessions' | 'recent' | 'crashes'
/** `sga` = l'alphabet galactique standard, l'écriture de la table
 *  d'enchantement : une langue à part entière, simplement cachée tant qu'on
 *  ne l'a pas trouvée (voir `sgaUnlocked`). */
export type Lang = 'fr' | 'en' | 'es' | 'de' | 'it' | 'pt' | 'pl' | 'ru' | 'sga'

export type AppearanceTheme = 'night' | 'oled' | 'graphite'
export type AccentColor = 'violet' | 'blue' | 'teal' | 'green' | 'pink' | 'orange' | 'red' | 'gold' | 'ice' | 'mint' | 'plum'
export const APPEARANCE_THEMES: AppearanceTheme[] = ['night', 'oled', 'graphite']
/** Toutes les couleurs que le launcher sait dessiner (`index.css`). Seule
 *  `DEFAULT_ACCENT` est à tout le monde : les autres se débloquent, et le
 *  serveur dit lesquelles (`stores/useCosmetics.ts`). */
export const ACCENT_COLORS: AccentColor[] = ['violet', 'blue', 'teal', 'green', 'pink', 'orange', 'red', 'gold', 'ice', 'mint', 'plum']
export const DEFAULT_ACCENT: AccentColor = 'violet'
export const UI_SCALE_MIN = 90
export const UI_SCALE_MAX = 125

interface Store {
  // ── Session YuyuFrame ──
  // Les jetons vivent côté Rust (base locale + mémoire) et ne passent plus
  // jamais par le frontend : depuis la refonte /v1, le jeton d'accès ne dure
  // que 15 minutes et se renouvelle tout seul. Ici on ne garde que de quoi
  // afficher. Une session fermée côté serveur est détectée au premier appel
  // et vidée automatiquement (voir showApiError/isSessionExpiredError).
  yuyuSignedIn: boolean
  yuyuUsername: string | null
  yuyuEmail: string | null
  yuyuPlan: YuyuPlan
  yuyuPlanExpiresAt: number | null
  /** Licence hors ligne : « grace » déclenche le bandeau d'information. */
  yuyuLicenseState: 'valid' | 'grace' | 'expired'
  /** Mot de passe provisoire donné par le support : changement imposé avant
   * toute autre action (le serveur refuse le reste). */
  yuyuPasswordResetRequired: boolean
  setYuyuPasswordResetRequired: (required: boolean) => void
  /** La fenêtre du mot de passe provisoire a été remise à plus tard : on ne
   *  la rouvre plus d'office pour cette session (bannière et Compte restent).
   *  Jamais gardé d'un lancement à l'autre. */
  yuyuPasswordLater: boolean
  setYuyuPasswordLater: (later: boolean) => void
  /** E-mail absent ou non confirmé : saisie du code imposée avant toute
   * autre action (le serveur refuse le reste). */
  yuyuEmailVerificationRequired: boolean
  /** Adresse à laquelle le code de confirmation a été envoyé. */
  yuyuPendingEmail: string | null
  setYuyuEmailVerification: (required: boolean, pendingEmail?: string | null) => void
  setYuyuSession: (session: {
    username: string
    email?: string | null
    plan: YuyuPlan
    planExpiresAt: number | null
    licenseState?: 'valid' | 'grace' | 'expired'
    passwordResetRequired?: boolean
    emailVerificationRequired?: boolean
    pendingEmail?: string | null
  }) => void
  setYuyuPlan: (plan: YuyuPlan, planExpiresAt: number | null) => void
  clearYuyuSession: () => void
  /** Le service « Synchronisation cloud » est-il dans la cotisation en cours ? */
  isPremium: () => boolean
  /** Une cotisation est-elle en cours, avec ou sans service ? */
  isMember: () => boolean

  // ── Connectivité LauncherAPI (jamais persistée — revérifiée à chaque
  // démarrage) — `null` tant qu'aucun check n'a encore abouti, pour ne pas
  // afficher le badge hors-ligne une fraction de seconde avant le tout
  // premier ping. Purement indicatif : ne bloque jamais rien (voir App.tsx).
  apiOnline: boolean | null
  setApiOnline: (v: boolean | null) => void

  // ── Active Minecraft account ───────────────────────────────────────────────
  username: string | null
  uuid: string | null
  isOffline: boolean
  setUser: (username: string, uuid: string, isOffline: boolean) => void
  clearUser: () => void

  // ── Minecraft account list ─────────────────────────────────────────────────
  accounts: Account[]
  setAccounts: (accounts: Account[]) => void
  addAccount: (username: string, uuid: string, isOffline: boolean) => void
  removeAccount: (uuid: string) => void
  switchAccount: (uuid: string) => void

  // ── Versions (for instance creation) ──────────────────────────────────────
  versions: Version[]
  setVersions: (v: Version[]) => void

  // ── Instances ─────────────────────────────────────────────────────────────
  instances: Instance[]
  setInstances: (instances: Instance[]) => void
  addInstance: (instance: Instance) => void
  updateInstance: (instance: Instance) => void
  removeInstance: (id: string) => void

  selectedInstanceId: string | null
  setSelectedInstanceId: (id: string | null) => void
  selectedInstance: () => Instance | null

  // ── Settings (persisted) ──────────────────────────────────────────────────
  defaultRam: number
  setDefaultRam: (r: number) => void

  /** RAM personnalisée (>8 Go) — remplace le palier "8 Go" dans RamPicker
   * quand définie. `null` = pas de custom, on garde le palier standard. */
  customRamMb: number | null
  setCustomRamMb: (mb: number | null) => void

  // ── JVM par défaut (P1-6, Phase 6) — valeurs de départ des nouvelles
  // instances (voir CreateInstanceModal), pas des valeurs appliquées
  // directement au lancement : chaque instance garde ensuite son propre
  // choix, ajustable depuis l'écran des configurations JVM. Ces trois
  // réglages ne sont plus saisis à la création, mais ils restent ce dont
  // l'instance hérite à sa naissance. ──
  defaultJvmVendor: JvmVendor
  setDefaultJvmVendor: (v: JvmVendor) => void
  defaultJvmCustomPath: string
  setDefaultJvmCustomPath: (p: string) => void
  defaultGcPolicy: string
  setDefaultGcPolicy: (p: string) => void

  closeOnLaunch: boolean
  setCloseOnLaunch: (v: boolean) => void

  p2pEnabled: boolean
  setP2pEnabled: (v: boolean) => void

  /** Apparence (2026-11-06, remplace `brightness`) — appliquée par `lib/appearance.ts`. */
  appearanceTheme: AppearanceTheme
  setAppearanceTheme: (v: AppearanceTheme) => void
  accentColor: AccentColor
  setAccentColor: (v: AccentColor) => void
  /** Taille de l'interface en %, de 90 à 125 (zoom de la fenêtre). */
  uiScale: number
  setUiScale: (v: number) => void
  /** Animations réduites même si le système ne le demande pas. */
  reduceMotion: boolean
  setReduceMotion: (v: boolean) => void
  /** Flou de verre (backdrop-filter) ; coupé = plus léger pour le GPU. */
  glassBlur: boolean
  setGlassBlur: (v: boolean) => void

  /** Volume des sons du launcher, de 0 (coupé) à 100. */
  soundVolume: number
  setSoundVolume: (v: number) => void

  instanceSyncMode: 'db_wins' | 'disk_wins'
  setInstanceSyncMode: (mode: 'db_wins' | 'disk_wins') => void

  avoidBetaDependencies: boolean
  setAvoidBetaDependencies: (v: boolean) => void

  syncGameSettings: boolean
  setSyncGameSettings: (v: boolean) => void

  showConsole: boolean
  setShowConsole: (v: boolean) => void

  showHomeServers: boolean
  setShowHomeServers: (v: boolean) => void

  confirmServerLaunch: boolean
  setConfirmServerLaunch: (v: boolean) => void

  /** Appli Android : à l'ouverture, lancer tout de suite l'instance Horizon
   *  choisie (le launcher reste derrière ; la ligne « Launcher » du menu pause
   *  du jeu y ramène). Voir `mobile/home/useMobileLaunch.ts`. */
  openGameOnStart: boolean
  setOpenGameOnStart: (v: boolean) => void

  /** Prévenir quand un ami se connecte (voir `stores/useFriends.ts`). */
  friendOnlineNotify: boolean
  setFriendOnlineNotify: (v: boolean) => void
  /** Notifications Windows quand le launcher n'est pas devant soi (amis,
   *  support) — envoyées par le Rust (`Backend/src/friends/notify.rs`). */
  osNotifications: boolean
  setOsNotifications: (v: boolean) => void

  language: Lang
  setLanguage: (l: Lang) => void
  /** Vrai dès que l'utilisateur a choisi sa langue lui-même. Tant qu'il ne
   *  l'a pas fait, le launcher la devine à chaque démarrage (voir
   *  `i18n/detect.ts`) : sans réseau au premier lancement, la détection
   *  retentera plus tard au lieu de figer une langue par défaut. */
  languagePicked: boolean
  /** Pose la langue devinée sans rien décider à la place de l'utilisateur. */
  applyDetectedLanguage: (l: Lang) => void
  /** L'écriture de la table d'enchantement (`sga`) est une langue comme une
   *  autre, mais sa carte n'apparaît dans les réglages qu'une fois trouvée —
   *  easter egg de la 0.1.0-27, voir `docs/product/easter-eggs.md`. Une fois
   *  découverte, elle le reste. */
  sgaUnlocked: boolean
  unlockSga: () => void

  /** Le launcher reste en vie sans fenêtre pendant une partie, pour compter
   *  la session et construire un rapport si le jeu plante. */
  allowBackground: boolean
  setAllowBackground: (v: boolean) => void

  // ── Page Stats (persisté) ─────────────────────────────────────────────────
  /** Période affichée, en jours. `0` = tout l'historique. */
  statsRangeDays: number
  setStatsRangeDays: (d: number) => void
  /** Cartes du haut, dans l'ordre choisi. Vide = les quatre par défaut. */
  statsCards: StatCardId[]
  setStatsCards: (cards: StatCardId[]) => void
  /** Critère de classement des instances. */
  statsInstanceSort: StatsSort
  setStatsInstanceSort: (s: StatsSort) => void

  // ── Game state (par instance) ─────────────────────────────────────────────
  runningInstances: string[]
  isInstanceRunning: (id: string) => boolean
  setInstanceRunning: (id: string, running: boolean) => void
  /** true si au moins une instance tourne (rétro-compat) */
  gameRunning: boolean
  setGameRunning: (r: boolean) => void

  // ── Last session ───────────────────────────────────────────────────────────
  lastSession: { instanceName: string; at: string } | null
  setLastSession: (s: { instanceName: string; at: string }) => void

  // ── Mods épinglés (persisté) — mod projectId pour lequel on a délibérément
  // basculé sur une version plus ancienne : on n'affiche plus le badge "mise
  // à jour disponible" pour ce mod tant que ce n'est pas désépinglé.
  pinnedMods: Record<string, boolean>
  isModPinned: (instanceId: string, projectId: string) => boolean
  setModPinned: (instanceId: string, projectId: string, pinned: boolean) => void

  // ── Durée de la phase "lancement" (JVM + chargement Minecraft, entre la fin
  // des téléchargements et game_ready) par instance — moyenne mobile en ms,
  // réutilisée pour animer la barre de progression sur les lancements suivants
  // au lieu de la laisser figée pendant cette phase (voir Home.tsx).
  launchPhaseDurations: Record<string, number>
  recordLaunchPhaseDuration: (instanceId: string, ms: number) => void

  // ── Serveurs épinglés sur l'accueil (persisté), par instance — épinglés
  // depuis l'écran Serveurs (« Mes serveurs »). Max 3 par instance (correspond aux 3 slots de la
  // rangée sur Home.tsx) : toggleFavoriteServer renvoie `false` sans rien
  // changer si on tente d'en épingler un 4ᵉ.
  favoriteServers: Record<string, string[]>
  isServerFavorite: (instanceId: string, ip: string) => boolean
  toggleFavoriteServer: (instanceId: string, ip: string) => boolean

  // ── Client intégré (LauncherAgent) par instance (persisté) ────────────────
  // On ne garde que les REFUS : jouer avec le client est l'état normal, et un
  // dictionnaire de « true » partout grossirait à chaque instance créée sans
  // jamais rien dire. Une instance absente d'ici joue donc avec.
  //
  // Par instance et non globalement : le choix suit la partie qu'on veut
  // faire — un serveur qui interdit les clients modifiés, une instance
  // laissée strictement vanilla — pas l'utilisateur.
  agentOptOut: Record<string, boolean>
  isAgentEnabled: (instanceId: string) => boolean
  setAgentEnabled: (instanceId: string, enabled: boolean) => void

  // Les notes de patch ne transitent plus par ici : elles venaient du
  // manifeste de mise à jour, mis de côté avant `relaunch()`. Elles sont
  // maintenant publiées depuis le back-office et arrivent par la
  // configuration de flotte (voir App.tsx), donc sans rien à faire survivre
  // au redémarrage.

  // ── Version du système de connexion vue par cet utilisateur (persisté) —
  // comparée à AUTH_SYSTEM_VERSION (config/authVersion.ts) au démarrage par
  // App.tsx : si en retard, ReconnectModal s'affiche une fois puis cette
  // valeur est remise à jour. Défaut = version actuelle (pas de faux
  // déclenchement pour les utilisateurs déjà installés au moment où ce champ
  // a été introduit) ; seule une future hausse de la constante déclenche.
  authSystemVersion: number
  setAuthSystemVersion: (v: number) => void
  /** Idem pour le compte YuyuFrame (YUYU_AUTH_VERSION). Part de 0. */
  yuyuAuthVersion: number
  setYuyuAuthVersion: (v: number) => void

  // ── Migration one-shot des ids d'instance (voir instance_id_migrations côté
  // backend, lib.rs) — remappe les clés persistées ci-dessus qui référencent
  // encore un ancien id d'instance renommé au nouveau format lisible.
  // Purement une histoire de confort perdu sinon (favoris, épingles, calibrage
  // de barre de progression) — jamais de fichier/mod/save touché.
  applyInstanceIdMigrations: (migrations: { oldId: string; newId: string }[]) => void
}

export const useStore = create<Store>()(
  persist(
    (set, get) => ({
      // YuyuFrame session
      yuyuSignedIn: false,
      yuyuUsername: null,
      yuyuEmail: null,
      yuyuPlan: 'free',
      yuyuPlanExpiresAt: null,
      yuyuLicenseState: 'valid',
      yuyuPasswordResetRequired: false,
      setYuyuPasswordResetRequired: (required) => set({ yuyuPasswordResetRequired: required }),
      yuyuPasswordLater: false,
      setYuyuPasswordLater: (later) => set({ yuyuPasswordLater: later }),
      yuyuEmailVerificationRequired: false,
      yuyuPendingEmail: null,
      // `pendingEmail` absent = on ne sait pas : l'adresse déjà connue reste.
      setYuyuEmailVerification: (required, pendingEmail) =>
        set((s) => ({
          yuyuEmailVerificationRequired: required,
          yuyuPendingEmail: pendingEmail === undefined ? s.yuyuPendingEmail : pendingEmail,
        })),
      setYuyuSession: (session) =>
        set({
          yuyuSignedIn: true,
          yuyuUsername: session.username,
          yuyuEmail: session.email ?? null,
          yuyuPlan: session.plan,
          yuyuPlanExpiresAt: session.planExpiresAt,
          yuyuLicenseState: session.licenseState ?? 'valid',
          yuyuPasswordResetRequired: session.passwordResetRequired ?? false,
          // Une connexion avec un mot de passe provisoire le fait changer tout de suite.
          yuyuPasswordLater: false,
          yuyuEmailVerificationRequired: session.emailVerificationRequired ?? false,
          yuyuPendingEmail: session.pendingEmail ?? null,
        }),
      setYuyuPlan: (plan, planExpiresAt) =>
        set({ yuyuPlan: plan, yuyuPlanExpiresAt: planExpiresAt }),
      // Les comptes Minecraft appartiennent au PC (voir db::mc_account côté
      // backend) : quitter YuyuFrame ne les retire pas.
      clearYuyuSession: () => {
        // Les dernières données personnelles gardées (rang, passe, amis…)
        // partent avec la session : le compte suivant ne doit pas les voir.
        clearPersistentCache('user:')
        set({
          yuyuSignedIn: false,
          yuyuUsername: null,
          yuyuEmail: null,
          yuyuPlan: 'free',
          yuyuPlanExpiresAt: null,
          yuyuLicenseState: 'valid',
          yuyuPasswordResetRequired: false,
          yuyuPasswordLater: false,
          yuyuEmailVerificationRequired: false,
          yuyuPendingEmail: null,
        })
      },
      isPremium: () => {
        const { yuyuPlan, yuyuPlanExpiresAt } = get()
        const active = yuyuPlan === 'premium' || yuyuPlan === 'ultimate'
        const notExpired = yuyuPlanExpiresAt === null || yuyuPlanExpiresAt > Date.now() / 1000
        return active && notExpired
      },
      isMember: () => {
        const { yuyuPlan, yuyuPlanExpiresAt } = get()
        const notExpired = yuyuPlanExpiresAt === null || yuyuPlanExpiresAt > Date.now() / 1000
        return yuyuPlan !== 'free' && notExpired
      },

      apiOnline: null,
      setApiOnline: (apiOnline) => set({ apiOnline }),

      // Active MC account
      username: null,
      uuid: null,
      isOffline: false,
      setUser: (username, uuid, isOffline) => set({ username, uuid, isOffline }),
      clearUser: () => set({ username: null, uuid: null, isOffline: false }),

      // MC account list
      accounts: [],
      setAccounts: (accounts) => set({ accounts }),
      addAccount: (username, uuid, isOffline) => {
        const accounts = get().accounts
        const idx = accounts.findIndex((a) => a.uuid === uuid)
        const next =
          idx >= 0
            ? accounts.map((a, i) => (i === idx ? { username, uuid, is_offline: isOffline } : a))
            : [...accounts, { username, uuid, is_offline: isOffline }]
        set({ accounts: next, username, uuid, isOffline })
      },
      removeAccount: (targetUuid) => {
        const accounts = get().accounts.filter((a) => a.uuid !== targetUuid)
        if (get().uuid === targetUuid) {
          const other = accounts[0] ?? null
          set({ accounts, username: other?.username ?? null, uuid: other?.uuid ?? null })
        } else {
          set({ accounts })
        }
      },
      switchAccount: (targetUuid) => {
        const account = get().accounts.find((a) => a.uuid === targetUuid)
        if (account) set({ username: account.username, uuid: account.uuid, isOffline: account.is_offline })
      },

      // Versions
      versions: [],
      setVersions: (versions) => set({ versions }),

      // Instances
      instances: [],
      setInstances: (instances) => set({ instances }),
      addInstance: (instance) => set((s) => ({ instances: [...s.instances, instance] })),
      updateInstance: (instance) =>
        set((s) => ({
          instances: s.instances.map((i) => (i.id === instance.id ? instance : i)),
        })),
      removeInstance: (id) =>
        set((s) => ({
          instances: s.instances.filter((i) => i.id !== id),
          selectedInstanceId: s.selectedInstanceId === id ? null : s.selectedInstanceId,
        })),

      selectedInstanceId: null,
      setSelectedInstanceId: (id) => set({ selectedInstanceId: id }),
      selectedInstance: () => {
        const { instances, selectedInstanceId } = get()
        return instances.find((i) => i.id === selectedInstanceId) ?? null
      },

      // Settings — valeurs par défaut de YuyuFrame (2026-11-30), celles du
      // lien de paramètres donné par le créateur : 6 Go, fermer au lancement,
      // pas de console, réglages du jeu partagés, dossiers du disque importés,
      // serveurs sur l'accueil, lancement sans confirmation. Elles ne valent
      // que pour une installation neuve : les réglages déjà enregistrés restent.
      defaultRam: 6144,
      setDefaultRam: (defaultRam) => set({ defaultRam }),

      customRamMb: null,
      setCustomRamMb: (customRamMb) => set({ customRamMb }),

      defaultJvmVendor: 'auto',
      setDefaultJvmVendor: (defaultJvmVendor) => set({ defaultJvmVendor }),
      defaultJvmCustomPath: '',
      setDefaultJvmCustomPath: (defaultJvmCustomPath) => set({ defaultJvmCustomPath }),
      defaultGcPolicy: 'auto',
      setDefaultGcPolicy: (defaultGcPolicy) => set({ defaultGcPolicy }),

      closeOnLaunch: true,
      setCloseOnLaunch: (closeOnLaunch) => set({ closeOnLaunch }),

      p2pEnabled: false,
      setP2pEnabled: (p2pEnabled) => set({ p2pEnabled }),

      appearanceTheme: 'night',
      setAppearanceTheme: (appearanceTheme) => set({ appearanceTheme }),
      accentColor: 'violet',
      setAccentColor: (accentColor) => set({ accentColor }),
      uiScale: 100,
      setUiScale: (v) => set({ uiScale: Math.min(UI_SCALE_MAX, Math.max(UI_SCALE_MIN, Math.round(v / 5) * 5)) }),
      reduceMotion: false,
      setReduceMotion: (reduceMotion) => set({ reduceMotion }),
      // Éteint par défaut sur téléphone (2026-11-10) : dans la WebView
      // Android, le flou d'arrière-plan est recalculé à chaque image où
      // quelque chose bouge dessous — l'un des effets les plus chers. Le
      // réglage reste, pour qui le veut.
      glassBlur: !isMobileScreen(),
      setGlassBlur: (glassBlur) => set({ glassBlur }),

      soundVolume: 80,
      setSoundVolume: (soundVolume) => set({ soundVolume: Math.min(100, Math.max(0, Math.round(soundVolume))) }),

      instanceSyncMode: 'disk_wins',
      setInstanceSyncMode: (instanceSyncMode) => set({ instanceSyncMode }),

      avoidBetaDependencies: true,
      setAvoidBetaDependencies: (avoidBetaDependencies) => set({ avoidBetaDependencies }),

      syncGameSettings: true,
      setSyncGameSettings: (syncGameSettings) => set({ syncGameSettings }),

      showConsole: false,
      setShowConsole: (showConsole) => set({ showConsole }),

      showHomeServers: true,
      setShowHomeServers: (showHomeServers) => set({ showHomeServers }),

      confirmServerLaunch: false,
      setConfirmServerLaunch: (confirmServerLaunch) => set({ confirmServerLaunch }),

      openGameOnStart: false,
      setOpenGameOnStart: (openGameOnStart) => set({ openGameOnStart }),

      friendOnlineNotify: true,
      setFriendOnlineNotify: (friendOnlineNotify) => set({ friendOnlineNotify }),
      osNotifications: true,
      setOsNotifications: (osNotifications) => set({ osNotifications }),

      language: 'fr',
      setLanguage: (language) => set({ language, languagePicked: true }),
      languagePicked: false,
      applyDetectedLanguage: (language) => set({ language }),
      sgaUnlocked: false,
      unlockSga: () => set({ sgaUnlocked: true }),

      allowBackground: true,
      setAllowBackground: (allowBackground) => set({ allowBackground }),

      statsRangeDays: 30,
      setStatsRangeDays: (statsRangeDays) => set({ statsRangeDays }),
      statsCards: DEFAULT_STAT_CARDS,
      setStatsCards: (statsCards) => set({ statsCards }),
      statsInstanceSort: 'time',
      setStatsInstanceSort: (statsInstanceSort) => set({ statsInstanceSort }),

      // Game (multi-instance)
      runningInstances: [],
      isInstanceRunning: (id) => get().runningInstances.includes(id),
      setInstanceRunning: (id, running) =>
        set((s) => ({
          runningInstances: running
            ? s.runningInstances.includes(id) ? s.runningInstances : [...s.runningInstances, id]
            : s.runningInstances.filter((x) => x !== id),
          gameRunning: running ? true : s.runningInstances.filter((x) => x !== id).length > 0,
        })),
      gameRunning: false,
      setGameRunning: (gameRunning) => set({ gameRunning }),

      // Last session
      lastSession: null,
      setLastSession: (lastSession) => set({ lastSession }),

      // Mods épinglés
      pinnedMods: {},
      isModPinned: (instanceId, projectId) => !!get().pinnedMods[`${instanceId}:${projectId}`],
      setModPinned: (instanceId, projectId, pinned) =>
        set((s) => {
          const key = `${instanceId}:${projectId}`
          const next = { ...s.pinnedMods }
          if (pinned) next[key] = true
          else delete next[key]
          return { pinnedMods: next }
        }),

      // Durée phase lancement
      launchPhaseDurations: {},
      recordLaunchPhaseDuration: (instanceId, ms) =>
        set((s) => {
          const prev = s.launchPhaseDurations[instanceId]
          // Moyenne mobile (70% historique / 30% dernière mesure) — lisse les
          // écarts ponctuels (ex: premier démarrage JVM après reboot) sans
          // garder un historique complet.
          const next = prev ? Math.round(prev * 0.7 + ms * 0.3) : ms
          return { launchPhaseDurations: { ...s.launchPhaseDurations, [instanceId]: next } }
        }),

      // Serveurs épinglés
      favoriteServers: {},
      isServerFavorite: (instanceId, ip) => !!get().favoriteServers[instanceId]?.includes(ip),
      toggleFavoriteServer: (instanceId, ip) => {
        const current = get().favoriteServers[instanceId] ?? []
        const isFav = current.includes(ip)
        if (!isFav && current.length >= 3) return false
        const next = isFav ? current.filter((x) => x !== ip) : [...current, ip]
        set((s) => ({ favoriteServers: { ...s.favoriteServers, [instanceId]: next } }))
        return true
      },

      // Client intégré par instance
      agentOptOut: {},
      isAgentEnabled: (instanceId) => !get().agentOptOut[instanceId],
      setAgentEnabled: (instanceId, enabled) =>
        set((s) => {
          const next = { ...s.agentOptOut }
          if (enabled) delete next[instanceId]
          else next[instanceId] = true
          return { agentOptOut: next }
        }),

      // Version du système de connexion
      authSystemVersion: AUTH_SYSTEM_VERSION,
      setAuthSystemVersion: (authSystemVersion) => set({ authSystemVersion }),
      yuyuAuthVersion: 0,
      setYuyuAuthVersion: (yuyuAuthVersion) => set({ yuyuAuthVersion }),

      // Migration ids d'instance
      applyInstanceIdMigrations: (migrations) => {
        if (migrations.length === 0) return
        set((s) => {
          const pinnedMods = { ...s.pinnedMods }
          const launchPhaseDurations = { ...s.launchPhaseDurations }
          const favoriteServers = { ...s.favoriteServers }
          const agentOptOut = { ...s.agentOptOut }
          let selectedInstanceId = s.selectedInstanceId

          for (const { oldId, newId } of migrations) {
            const oldPrefix = `${oldId}:`
            for (const key of Object.keys(pinnedMods)) {
              if (key.startsWith(oldPrefix)) {
                pinnedMods[`${newId}:${key.slice(oldPrefix.length)}`] = pinnedMods[key]
                delete pinnedMods[key]
              }
            }
            if (oldId in launchPhaseDurations) {
              launchPhaseDurations[newId] = launchPhaseDurations[oldId]
              delete launchPhaseDurations[oldId]
            }
            if (oldId in favoriteServers) {
              favoriteServers[newId] = favoriteServers[oldId]
              delete favoriteServers[oldId]
            }
            if (oldId in agentOptOut) {
              agentOptOut[newId] = agentOptOut[oldId]
              delete agentOptOut[oldId]
            }
            if (selectedInstanceId === oldId) selectedInstanceId = newId
          }

          return { pinnedMods, launchPhaseDurations, favoriteServers, agentOptOut, selectedInstanceId }
        })
      },
    }),
    {
      name: 'yuyuframe-store',
      partialize: (s) => ({
        yuyuSignedIn: s.yuyuSignedIn,
        yuyuUsername: s.yuyuUsername,
        yuyuEmail: s.yuyuEmail,
        yuyuPlan: s.yuyuPlan,
        yuyuPlanExpiresAt: s.yuyuPlanExpiresAt,
        selectedInstanceId: s.selectedInstanceId,
        defaultRam: s.defaultRam,
        customRamMb: s.customRamMb,
        defaultJvmVendor: s.defaultJvmVendor,
        defaultJvmCustomPath: s.defaultJvmCustomPath,
        defaultGcPolicy: s.defaultGcPolicy,
        closeOnLaunch: s.closeOnLaunch,
        allowBackground: s.allowBackground,
        p2pEnabled: s.p2pEnabled,
        appearanceTheme: s.appearanceTheme,
        accentColor: s.accentColor,
        uiScale: s.uiScale,
        reduceMotion: s.reduceMotion,
        glassBlur: s.glassBlur,
        soundVolume: s.soundVolume,
        instanceSyncMode: s.instanceSyncMode,
        avoidBetaDependencies: s.avoidBetaDependencies,
        syncGameSettings: s.syncGameSettings,
        showConsole: s.showConsole,
        showHomeServers: s.showHomeServers,
        confirmServerLaunch: s.confirmServerLaunch,
        friendOnlineNotify: s.friendOnlineNotify,
        openGameOnStart: s.openGameOnStart,
        osNotifications: s.osNotifications,
        language: s.language,
        languagePicked: s.languagePicked,
        sgaUnlocked: s.sgaUnlocked,
        statsRangeDays: s.statsRangeDays,
        statsCards: s.statsCards,
        statsInstanceSort: s.statsInstanceSort,
        username: s.username,
        uuid: s.uuid,
        isOffline: s.isOffline,
        lastSession: s.lastSession,
        pinnedMods: s.pinnedMods,
        launchPhaseDurations: s.launchPhaseDurations,
        favoriteServers: s.favoriteServers,
        agentOptOut: s.agentOptOut,
        authSystemVersion: s.authSystemVersion,
        yuyuAuthVersion: s.yuyuAuthVersion,
      }),
      // Ancien réglage « Luminosité » (2026-11-06) : le mode « Dark » (200 %,
      // « luminosité boostée ») devient le thème Graphite, plus clair ; tout
      // le reste garde le thème Nuit. Lu une fois, quand le thème n'existe
      // pas encore dans la sauvegarde.
      merge: (persisted, current) => {
        const saved = (persisted ?? {}) as Partial<Store> & { brightness?: number }
        const merged = { ...current, ...saved }
        if (saved.appearanceTheme === undefined && typeof saved.brightness === 'number') {
          merged.appearanceTheme = saved.brightness >= 150 ? 'graphite' : 'night'
        }
        delete (merged as { brightness?: number }).brightness
        return merged
      },
    }
  )
)

/**
 * Lit plusieurs champs du magasin et ne redessine le composant que si l'un
 * d'EUX change : `const { a, b } = useStorePick('a', 'b')`.
 *
 * À utiliser à la place de `useStore()` sans sélecteur, qui abonne le
 * composant au magasin entier — chaque changement, même sans rapport, le
 * redessinait (audit de performance, 2026-11-06).
 *
 * ⚠️ Les lecteurs (`isPremium()`, `isInstanceRunning(id)`, `isAgentEnabled(id)`,
 * `selectedInstance()`) lisent l'état à l'appel : ce sont des fonctions
 * stables, elles ne redessinent rien. Demander aussi le champ qu'ils lisent
 * (`yuyuPlan` + `yuyuPlanExpiresAt`, `runningInstances`, `agentOptOut`,
 * `instances` + `selectedInstanceId`), sans forcément le déstructurer.
 */
export function useStorePick<K extends keyof Store>(...keys: K[]): Pick<Store, K> {
  return useStore(
    useShallow((s) => {
      const picked = {} as Pick<Store, K>
      for (const k of keys) picked[k] = s[k]
      return picked
    }),
  )
}
