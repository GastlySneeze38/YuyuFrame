import { invoke } from '@tauri-apps/api/core'
import { thenProfileSync } from '@/lib/profileSyncBus'
import { cloudSyncId, modrinthVersionOf, packFolder } from '@/lib/cloudInstance'
import { t } from '@/i18n'
import type { SupportCategory, TicketDetail, TicketSummary } from '@/types/support'
import type { ApiReceivedInvite, DiscordLink, FriendEvent, FriendList, FriendSettings, LookupResult, MyProfile, MyStatus, MyStatusKind, ProfileLibrary, PublicProfile, ReportReason, RequestSent } from '@/types/friends'
import type { AdventOpened, AdventStateResponse } from '@/types/advent'
import type { LocalCrashReport, LocalCrashSummary, RemoteCrashSummary } from '@/types/crash'
import type { ApiBoard, ApiFriendCompetitive, ApiHistoryPage, ApiOverview, ApiPass, ApiSummary, ModeKey } from '@/lib/competitive'
import type { BackupDetail, BackupOverview, BackupSettings, BackupSummary, InstanceBackupSettings } from '@/types/backup'
import type { HorizonDataPack, HorizonEngineSettings, HorizonFileItem, HorizonFolder, HorizonInstalled, HorizonInstalledPack, HorizonNativeReport, HorizonNativeStatus, HorizonRegistry, HorizonWorld } from '@/types/horizon'
import type { AuthStatus, CompatResult, DetectedLauncher, DeviceAuthResponse, ImportResult, Instance, JvmConfigPreview, JvmFormValues, HealthCheck, JavaReport, JavaStatus, JvmProfile, LoaderVersion, McOption, OptionsSummary, Mod, ModpackImportResult, ModpackIndexInfo, ModpackMeta, PackInfo, PackKind, PollResponse, SaveInfo, OptionsLinkInfo, ScanResult, SharedOptionsStatus, ShareExport, ShareLinkStatus, ShareImport, SharePreview, ShareScan, ShareSource, StatsData, StatsQuery, ReferencedMod, RemoteSettings, SyncDiff, SyncInstance, SyncManifest, ProfileView, SyncDevice, SyncOutcome, SyncOverview, SyncUsage, SystemMemoryInfo, Version } from '@/types'

// ── Types ────────────────────────────────────────────────────────────────────

export interface YuyuStatusResp {
  has_account: boolean
  /** Le compte ouvert a un mot de passe provisoire à changer. */
  password_reset_required: boolean
}

/** Session ouverte : les jetons restent côté Rust, jamais exposés ici. */
export interface YuyuSessionResp {
  username: string
  email: string | null
  plan: string
  plan_expires_at: number | null
  /** Mot de passe provisoire du support : changement imposé. */
  password_reset_required: boolean
  /** E-mail à confirmer avant tout le reste : saisie du code imposée. */
  email_verification_required: boolean
  /** Adresse à laquelle le code a été envoyé. */
  pending_email: string | null
  /** valid | grace | expired — bandeau quand la licence hors ligne s'épuise. */
  license_state: 'valid' | 'grace' | 'expired'
  accounts: McAccountInfo[]
}

/** État de l'e-mail du compte, tel que le serveur vient de le dire. */
export interface LinkCode {
  id: string
  code: string
  expires_in: number
}

export interface LinkStatus {
  status: 'pending' | 'used' | 'expired'
  session_id: string | null
  device_name: string | null
  os: string | null
}

export interface YuyuEmailResp {
  email: string | null
  verification_required: boolean
  pending_email: string | null
}

/** Second facteur du compte : application (ou code de secours), code par
 *  e-mail, ou aucun moyen disponible. */
export type YuyuSecondFactor = 'totp' | 'email' | 'none'

export interface YuyuMfaResp {
  second_factor: YuyuSecondFactor
  backup_codes_left: number
}

export interface YuyuTotpSetupResp {
  /** À afficher en QR code. */
  otpauth_url: string
  /** Le même secret, pour une saisie à la main. */
  secret: string
}

// ── Pilotage depuis le back-office (GET /v1/config) ──────────────────────────

export interface FleetFlag {
  key: string
  enabled: boolean
  message: string | null
}

export interface FleetAnnouncement {
  id: string
  /** Ligne de détail ; seul texte d'une annonce de bandeau. */
  message: string
  level: 'info' | 'warning' | 'critical'
  /** notice : bandeau en haut du launcher. home : bannière du tableau
   *  d'accueil. Les notes de version ne passent plus par là — voir
   *  `PatchNote`. */
  placement: 'notice' | 'home'
  /** Étiquette courte avant le titre (« ÉVÉNEMENT »). */
  kicker: string | null
  title: string | null
  /** none | festive | halloween — habillage du panneau d'accueil. */
  theme: 'none' | 'festive' | 'halloween'
  ends_at: string | null
}

/** Une note de version du site — même contenu que sur yuyuframe.eu. */
export interface PatchNote {
  id: string
  version: string
  title: string
  /** Markdown, rendu par `PatchNotesModal`. */
  body: string
  /** ISO 8601. */
  published_at: string
}

export interface FleetConfig {
  min_launcher_version: string | null
  min_version_message: string | null
  /** Ce launcher est sous la version minimale imposée. */
  update_required: boolean
  /** Cette version est interdite : motif affiché, jeu non lançable. */
  launcher_blocked: string | null
  blocked_agent_versions: { version: string; reason: string }[]
  flags: FleetFlag[]
  announcements: FleetAnnouncement[]
  /** Cagnotte de l'année de l'association (écran « Soutenir ») ; absente
   *  d'un serveur d'avant ou si le serveur n'a pas pu la lire. */
  funding?: { year: number; raised_cents: number } | null
}

/** Un appareil connecté au compte (écran « Ma sécurité »). */
export interface YuyuDevice {
  id: string
  device_name: string | null
  os: string | null
  launcher_version: string | null
  last_used_at: string | null
  current: boolean
}

/** Le réglage « Packs de ressources » de l'écran du jeu. */
export type ResourcePacks = 'prompt' | 'enabled' | 'disabled'

export interface SavedServer {
  name: string
  ip: string
  /** Absent dans les réponses d'avant ce champ : à lire comme `prompt`. */
  resource_packs?: ResourcePacks
}

/** Un morceau du MOTD d'un même style (`color` en `#rrggbb`, `null` = gris
 *  par défaut du jeu). */
export interface MotdSpan {
  text: string
  color: string | null
  bold: boolean
  italic: boolean
  underlined: boolean
  strikethrough: boolean
}

/** Une fiche du catalogue de serveurs (Modrinth), normalisée par le Rust
 *  (`servers/catalog.rs`). */
export interface CatalogServer {
  id: string
  slug: string
  name: string
  summary: string
  author: string | null
  icon_url: string | null
  banner_url: string | null
  color: string | null
  categories: string[]
  address: string
  region: string | null
  languages: string[]
  game_versions: string[]
  recommended_version: string | null
  content:
    | { kind: 'vanilla' }
    | { kind: 'modpack'; project_id: string; version_id: string; name: string | null; icon_url: string | null }
  ping: { players_online: number; players_max: number; version_name: string | null; at: string | null } | null
  plays_2w: number | null
  follows: number
}

export interface CatalogServerDetail extends CatalogServer {
  description: string
  gallery: string[]
  links: { platform: string; url: string }[]
}

export interface CatalogQuery {
  query: string
  categories: string[]
  region: string | null
  language: string | null
  gameVersion: string | null
  kind: 'vanilla' | 'modpack' | null
  sort: 'relevance' | 'follows' | 'newest' | 'updated'
  page: number
  /** Serveurs par page : ce qui tient à l'écran (1 à 50). */
  pageSize: number
}

export interface ServerModpack {
  project_id: string
  version_id: string
  version_number: string
  file_url: string
  name: string
  summary: string
  icon_url: string | null
  downloads: number
  date_modified: string | null
  categories: string[]
  game_versions: string[]
  loaders: string[]
}

/** Les serveurs d'une instance (`servers.dat`). `error` : liste illisible. */
export interface InstanceServers {
  instance_id: string
  instance_name: string
  mc_version: string
  loader: string
  servers: SavedServer[]
  error: string | null
}

export interface ServerPingInfo {
  motd: string
  players_online: number
  players_max: number
  version_name: string
  favicon: string | null
  latency_ms: number
  motd_spans: MotdSpan[]
}

/** Ce qui empêche le client intégré de se charger — `null` quand rien ne
 *  l'empêche. Renvoyé brut par le Rust (`agent_compat.rs`) : c'est
 *  l'interface qui met des mots dessus, dans la langue de l'utilisateur. */
export type AgentBlock = 'version' | 'loader' | 'files' | 'horizon'

export interface AgentStatus {
  available: boolean
  block: AgentBlock | null
  /** Version de Java exigée par l'agent, pour l'expliquer sans la coder en
   *  dur ici. */
  min_java: number
  /** Les options du client intégré (onglet Paramètres du jeu, onglet Options
   *  des mods, lien d'options) s'appliquent ici : celles de l'agent Java. Faux
   *  sur Horizon, dont le client n'a pas encore d'options. Absent d'un
   *  launcher plus ancien : lire `available`. */
  options?: boolean
  /** Instance Horizon : le client intégré y est le client Horizon. */
  horizon?: boolean
}

/** L'avis du compte connecté. `comment` vide = note seule, non publiée sur
 *  le site mais comptée dans sa moyenne. */
export interface MyReview {
  rating: number
  comment: string
  created_at: string
}

export interface YuyuPlanResp {
  plan: string
  plan_expires_at: number | null
}

export interface YuyuCheckoutResp {
  checkout_url: string
}

export interface McAccountInfo {
  mc_username: string
  mc_uuid: string
  is_active: boolean
  is_offline: boolean
}

/** `classic` = bras de 4 px (Steve), `slim` = 3 px (Alex). */
export type SkinVariant = 'classic' | 'slim'

/**
 * `url` = hébergé ailleurs, donc repartageable. `local` = PNG importé, rangé
 * sur ce PC seulement — réservé aux comptes hors ligne, car un fichier posé sur
 * un compte Microsoft est envoyé à Mojang et redevient une URL.
 */
export type SkinKind = 'url' | 'local'

/** Skin enregistré pour un compte. */
export interface SkinRef {
  kind: SkinKind
  /** URL, ou nom du fichier importé, selon `kind`. */
  source: string
  variant: SkinVariant
  /** `player:<pseudo>`, `url`, `file` ou `mojang` — d'où il vient. */
  origin: string
  /**
   * Compte hors ligne : adresse sous laquelle Mojang héberge ce skin — ce
   * qu'un serveur de jeu peut montrer aux autres joueurs. Absente tant que le
   * skin n'est vu que du joueur lui-même ; toujours absente pour un compte
   * Microsoft, dont le skin est déjà chez Mojang.
   */
  hosted?: string | null
}

/** Skin déjà porté par un compte. Voir `account/skins/history.rs`. */
export interface SkinHistoryEntry {
  id: number
  kind: SkinKind
  source: string
  variant: SkinVariant
  origin: string
  first_seen_at: number
  last_used_at: number
  /** `null` si l'aperçu est indisponible (hébergeur éteint, fichier disparu). */
  data_uri: string | null
}

/**
 * Entrée du catalogue Ely.by — voir `account/skins/catalog.rs`.
 *
 * `url` est une adresse publique et `variant` notre modèle : une entrée du
 * catalogue est donc déjà une référence applicable, sans conversion. L'aperçu
 * n'y figure pas, il se demande à part pour les seules cases affichées.
 */
export interface CatalogSkin {
  id: number
  url: string
  variant: SkinVariant
  /** Couleur dominante annoncée par Ely.by, souvent absente. */
  color: string | null
  tags: string[]
  wearers: number
  likes: number
  views: number
}

export interface CatalogPage {
  items: CatalogSkin[]
  page: number
  last_page: number
}

/**
 * Format Ely.by. Leurs quatre options sont exclusives, et `new` ne contient
 * que des bras classiques — c'est lui qui sert de « classique » à l'interface,
 * faute d'une valeur qui couvre aussi le vieux 64×32.
 */
export type SkinFormat = 'old' | 'new' | 'slim'

/** Catégories d'Ely.by. La casse compte : `fantasy` est ignoré. */
export type SkinKindFilter =
  | 'Comics'
  | 'Adventure'
  | 'Heroes'
  | 'Evildoers'
  | 'Weekend'
  | 'Characters'
  | 'Historical'
  | 'Fantasy'
  | 'Scientific'
  | 'Other'

/** Skin trouvé chez Mojang, avec son aperçu déjà téléchargé. */
export interface ResolvedSkin {
  username: string
  uuid: string
  url: string
  variant: SkinVariant
  data_uri: string
}

/** Skin désigné et vérifié, prêt à appliquer — URL vérifiée ou fichier importé. */
export interface CheckedSkin {
  kind: SkinKind
  source: string
  variant: SkinVariant
  data_uri: string
}

export interface ModrinthAdvancedSearchInput {
  query: string
  gameVersion?: string
  loader?: string
  /// Vrais tags de contenu Modrinth (technology, magic, adventure...), PAS le
  /// loader (déjà géré séparément par `loader`).
  categories?: string[]
  environment?: 'client' | 'server'
  license?: string
  openSourceOnly?: boolean
  sort?: 'relevance' | 'downloads' | 'follows' | 'newest' | 'updated'
  limit?: number
  offset?: number
  projectType?: string
}

/** Une incompatibilité constatée entre deux mods installés. */
export interface ModConflict {
  /** Fichier du mod qui déclare la contrainte. */
  declared_by: string
  /** Fichier du mod visé. */
  target: string
  target_version: string
  /** breaks = incompatibilité déclarée, depends = version hors plage. */
  kind: 'breaks' | 'depends'
  /** La contrainte telle qu'écrite par le mod. */
  expected: string
}

export interface ModrinthSearchResponse {
  // Champs bruts Modrinth (project_id, slug, title, categories, client_side,
  // server_side, license, downloads, icon_url...) — pas de type strict ici,
  // voir modUtils.ts pour le mapping vers `ModrinthHit`.
  hits: Record<string, unknown>[]
  offset: number
  limit: number
  total_hits: number
}

// ── API ──────────────────────────────────────────────────────────────────────

/** Aplatit le bloc JVM vers les paramètres attendus par les commandes Tauri.
 * Un chemin vide devient `undefined` plutôt que `""` : côté Rust c'est un
 * `Option<String>` dont le `None` signifie "résous la JVM toi-même", alors
 * qu'une chaîne vide serait traitée comme un chemin (et échouerait). */
function jvmInvokeArgs(jvm?: JvmFormValues) {
  if (!jvm) return {}
  return {
    jvmVendor: jvm.vendor,
    jvmCustomPath: jvm.customPath?.trim() || undefined,
    gcPolicy: jvm.gcPolicy,
    jvmExtraArgs: jvm.extraArgs,
    jvmArgsMode: jvm.argsMode,
  }
}

// ── Instances du cloud (`lib/cloudInstance.ts`) ──────────────────────────────
// L'écran d'une instance montre aussi une instance qui n'est que dans le
// cloud (identifiant `cloud:<id>`) : ce qu'il demande au disque part ici vers
// la liste et les réglages du cloud.

function cloudRefusal(): Error {
  return new Error(t('sync.mobile.cloudUnsupported'))
}

function cloudRefs(syncId: number, folders: string[]): Promise<ReferencedMod[]> {
  return invoke<ReferencedMod[]>('sync_referenced_mods', { syncId }).then((refs) => refs.filter((r) => folders.includes(r.folder)))
}

function cloudMod(r: ReferencedMod): Mod {
  return { name: r.file, size: r.size, enabled: r.enabled, sha1: r.sha1 ?? '' }
}

function cloudPack(r: ReferencedMod, kind: PackKind): PackInfo {
  return { name: r.file, size: r.size, kind, sha1: r.sha1 ?? '' }
}

/** Ajoute à la liste du cloud le fichier Modrinth donné par son adresse. */
async function cloudAdd(syncId: number, url: string, filename: string): Promise<ReferencedMod> {
  const versionId = modrinthVersionOf(url)
  if (!versionId) throw cloudRefusal()
  const file = await invoke<string>('sync_remote_add_mod', { syncId, versionId, filename })
  const added = (await invoke<ReferencedMod[]>('sync_referenced_mods', { syncId })).find((r) => r.file === file)
  if (!added) throw cloudRefusal()
  return added
}

async function cloudOptions(syncId: number, path: string): Promise<McOption[]> {
  const settings = await invoke<RemoteSettings>('sync_remote_settings', { syncId })
  return (settings.files.find((f) => f.path === path)?.entries ?? []).map(([key, value]) => ({ key, value }))
}

async function cloudWriteOptions(syncId: number, path: string, changes: McOption[]): Promise<McOption[]> {
  await invoke<void>('sync_remote_settings_set', { syncId, path, changes: Object.fromEntries(changes.map((c) => [c.key, c.value])) })
  return cloudOptions(syncId, path)
}

/** Les options du client intégré, rangées à part dans le bloc (`sync::config::CLIENT_OPTIONS`). */
const CLOUD_CLIENT_OPTIONS = '@client.properties'

export const api = {
  versions: {
    list: () => invoke<Version[]>('list_versions'),
    /** Les versions de loader disponibles pour ce couple, la plus récente
     *  d'abord. Vide pour `vanilla`, qui n'a pas de loader à versionner. */
    loader: (loader: string, mcVersion: string) =>
      invoke<LoaderVersion[]>('loader_versions', { loader, mcVersion }),
    /** Les loaders qui ont au moins une version pour cette version du jeu —
     *  « vanilla » toujours compris. Un loader dont on ne sait rien (réseau)
     *  y figure : mieux vaut un choix de trop qu'un choix retiré à tort. */
    loaderAvailability: (mcVersion: string) =>
      invoke<string[]>('loader_availability', { mcVersion }),
    /** Les versions du jeu utilisables avec ce loader. Vide pour « vanilla »,
     *  qui ne restreint rien. Question inverse de la précédente : elle se pose
     *  là où le loader n'est pas un choix (duplication, modpack). */
    loaderGameVersions: (loader: string) =>
      invoke<string[]>('loader_game_versions', { loader }),
  },

  instances: {
    list: () => invoke<Instance[]>('instance_list'),
    // Le backend renvoie des tuples Rust `(String, String)`, sérialisés par
    // serde comme des arrays JSON `[oldId, newId]` — mappés ici en objets
    // nommés pour rester lisible côté appelant (voir applyInstanceIdMigrations).
    getIdMigrations: async () => {
      const pairs = await invoke<[string, string][]>('instance_id_migrations')
      return pairs.map(([oldId, newId]) => ({ oldId, newId }))
    },
    create: (name: string, mc_version: string, loader: string, ram_mb: number, description?: string, jvm?: JvmFormValues) =>
      invoke<Instance>('instance_create', { name, mcVersion: mc_version, loader, ramMb: ram_mb, description, ...jvmInvokeArgs(jvm) }),
    delete: (id: string) => invoke<void>('instance_delete', { id }),
    // `loaderVersion` absent ou vide = la plus récente compatible, exactement
    // ce que le launcher fait depuis toujours : les appelants qui ne gèrent
    // pas ce réglage n'ont rien à passer.
    update: (id: string, name: string, mc_version: string, loader: string, ram_mb: number, description?: string, jvm?: JvmFormValues, loader_version?: string) =>
      invoke<Instance>('instance_update', { id, name, mcVersion: mc_version, loader, ramMb: ram_mb, description, loaderVersion: loader_version, ...jvmInvokeArgs(jvm) }),
    duplicate: (sourceId: string, name: string, mc_version: string, ram_mb: number) =>
      invoke<Instance>('instance_duplicate', { sourceId, name, mcVersion: mc_version, ramMb: ram_mb }),
    toggleFavorite: (id: string) => invoke<Instance>('instance_toggle_favorite', { id }),
    startupSync: (mode: string) => invoke<void>('instance_startup_sync', { mode }),
    exportSettings: (instanceId: string) => invoke<void>('instance_export_settings', { instanceId }),
    applySettings: (instanceId: string) => invoke<boolean>('instance_apply_settings', { instanceId }),

    // ── Options complètes (options.txt + config/ des mods) ───────────────
    // Distinct du modèle partagé juste au-dessus, qui ne connaît qu'
    // `options.txt` : ici c'est « donne-moi ta configuration », donc une
    // archive, et les réglages des mods comptent autant que ceux du jeu.
    /** Ce qu'une exportation emporterait, sans rien écrire. */
    optionsSummary: (instanceId: string) =>
      invoke<OptionsSummary>('instance_options_summary', { instanceId }),
    /** Écrit l'archive au chemin rendu par le sélecteur d'enregistrement, et
     *  rend le nombre de fichiers emportés. */
    exportOptions: (instanceId: string, path: string) =>
      invoke<number>('instance_export_options', { instanceId, path }),
    /** Reprend des options depuis une archive ou un `options.txt` nu, et rend
     *  le nombre de fichiers rétablis. */
    importOptions: (instanceId: string, path: string) =>
      invoke<number>('instance_import_options', { instanceId, path }),
    /** État du modèle `shared_options.txt` — ce qui décide si « synchroniser
     *  les paramètres Minecraft » a quelque chose à copier. */
    sharedOptionsStatus: () => invoke<SharedOptionsStatus>('shared_options_status'),
    /** Pousse le réglage vers le Rust, qui applique le modèle à la création
     *  de chaque instance (voir App.tsx). */
    setSyncGameSettings: (enabled: boolean) =>
      invoke<void>('set_sync_game_settings', { enabled }),
    openFolder: (instanceId: string) => invoke<void>('instance_open_folder', { instanceId }),
    /** Réglages de fenêtre du jeu. Les quatre ensemble : séparés, ils ne
     *  veulent rien dire — `custom` à faux rend les autres sans effet. */
    setWindow: (instanceId: string, custom: boolean, fullscreen: boolean, width: number, height: number) =>
      invoke<Instance>('instance_set_window', { instanceId, custom, fullscreen, width, height }),
    /** Pose l'icône depuis un fichier image, ou la retire avec `null`. Les
     *  octets sont relus et rangés en base par le Rust — le chemin ne survit
     *  pas à l'appel (voir `instances/icon.rs`). */
    setIcon: (instanceId: string, path: string | null) =>
      invoke<Instance>('instance_set_icon', { instanceId, path }),
    /** Examine l'installation (jeu, bibliothèques, ressources, loader) par le
     *  SHA1 — ce que le lancement ne vérifie pas, lui qui se contente de la
     *  taille. Voir `instances/health/repair.rs`. */
    diagnose: (instanceId: string) => invoke<HealthCheck[]>('instance_diagnose', { instanceId }),
    /** Remet en état ce que le diagnostic a trouvé abîmé, et rend le nombre de
     *  fichiers retéléchargés. Ne touche jamais au dossier de l'instance. */
    repair: (instanceId: string) => invoke<number>('instance_repair', { instanceId }),

    // ── Essai de compatibilité (onglet « Compatibilité ») ─────────────────
    // Ce n'est pas un diagnostic de fichiers mais un vrai lancement : la
    // promesse n'est pas « rien n'est abîmé » mais « ça démarre ». Long par
    // nature (il faut atteindre le menu principal), et suivi en direct par
    // l'événement `compat_log`.
    /** Démarre le jeu et le coupe dès qu'il est debout. Rend le verdict et,
     *  en cas d'échec, ce que le loader a reproché. */
    compatTest: (instanceId: string) => invoke<CompatResult>('instance_compat_test', { instanceId }),
    /** Coupe l'essai en cours. Le verdict rendu sera alors `cancelled`. */
    compatCancel: (instanceId: string) => invoke<void>('instance_compat_cancel', { instanceId }),

    // ── Java de l'instance (onglet « Java et mémoire ») ──────────────────
    // La version requise vient de la version du jeu, jamais d'un réglage :
    // ces commandes la donnent, pas l'inverse.
    javaStatus: (instanceId: string) => invoke<JavaStatus>('instance_java_status', { instanceId }),
    /** Cherche un Java de la bonne version sur la machine. Rend une
     *  proposition, n'enregistre rien. */
    javaDetect: (instanceId: string) => invoke<string | null>('instance_java_detect', { instanceId }),
    /** Désigne la JVM, ou `null` pour revenir à la résolution automatique. */
    setJavaPath: (instanceId: string, path: string | null) =>
      invoke<JavaStatus>('instance_set_java_path', { instanceId, path }),
    /** Installe le runtime recommandé — même fonction que le lancement, donc
     *  rien n'est retéléchargé si tout est déjà en place. */
    installJava: (instanceId: string) => invoke<JavaStatus>('instance_install_java', { instanceId }),
    /** La version majeure que rend cet exécutable, ou `null` si ce n'en est
     *  pas un. Pour valider un chemin choisi avec « Parcourir ». */
    probeJava: (path: string) => invoke<number | null>('java_probe', { path }),
    /** Examine l'installation Java employée : présence, complétude du dossier,
     *  réponse de la JVM. Le pendant de « Réparer » pour Java — le lancement
     *  se contente de trouver un exécutable. */
    inspectJava: (instanceId: string) => invoke<JavaReport>('instance_java_inspect', { instanceId }),
    /** Installe une version de Java choisie (vendeur + version majeure) et la
     *  pose sur l'instance comme chemin personnalisé. */
    installCustomJava: (instanceId: string, major: number, vendor: string) =>
      invoke<JavaStatus>('instance_install_custom_java', { instanceId, major, vendor }),
    // P1-6 (audit launcher, Phase 6) — aperçu de la ligne de commande réelle,
    // recalculée côté Rust par les mêmes fonctions qu'un vrai lancement.
    previewJvmConfig: (instanceId: string, mcVersion: string, ramMb: number, jvm: JvmFormValues) =>
      invoke<JvmConfigPreview>('preview_jvm_config', { instanceId, mcVersion, ramMb, ...jvmInvokeArgs(jvm) }),
    setJvmProfile: (instanceId: string, profileId: string | null) =>
      invoke<void>('instance_set_jvm_profile', { instanceId, profileId }),
  },

  // Partage d'instance sans hébergement (`instances/share/`).
  share: {
    /** Tout ce qui peut se partager, et d'où chaque fichier se télécharge. */
    scan: (instanceId: string) => invoke<ShareScan>('instance_share_scan', { instanceId }),
    /** Écrit le `.mrpack` des éléments choisis (désignés par leur `path`),
     *  avec la configuration Java et les options du client si demandé. */
    exportFile: (instanceId: string, paths: string[], includeJvm: boolean, includeClient: boolean, filePath: string) =>
      invoke<ShareExport>('instance_share_export', { instanceId, paths, includeJvm, includeClient, filePath }),
    /** Lien `yuyuframe://instance/…`, en une ou plusieurs parties. */
    link: (instanceId: string, paths: string[], includeJvm: boolean, includeClient: boolean) =>
      invoke<string[]>('instance_share_link', { instanceId, paths, includeJvm, includeClient }),
    preview: (source: ShareSource) => invoke<SharePreview>('instance_share_preview', { source }),
    /** Crée l'instance et installe le pack ; progression par `share_import_progress`.
     *  `applyJvm` : reprendre la configuration Java jointe (RAM comprise). */
    import: (source: ShareSource, name: string, ramMb: number, applyJvm: boolean) =>
      invoke<ShareImport>('instance_share_import', { source, name, ramMb, applyJvm }),
  },

  // Liens de partage, toutes sortes confondues (`Backend/src/share_link/mod.rs`).
  shareLink: {
    /** Ce qu'on a collé : sorte, parties reçues, parties manquantes. */
    status: (text: string) => invoke<ShareLinkStatus>('share_link_status', { text }),
    /** Sortes dont le contenu vit dans l'interface (`settings`) : le Rust ne
     *  fait que compresser et découper ; la validation est ici
     *  (`lib/launcherSettingsShare.ts`). */
    build: (kind: 'settings', text: string) => invoke<string[]>('share_link_build', { kind, text }),
    read: (kind: 'settings', text: string) => invoke<string>('share_link_read', { kind, text }),
    /** Les mêmes pour un contenu qui n'est pas du texte (`skin` : des pixels,
     *  `lib/skinLink.ts`). */
    buildBytes: (kind: 'skin', data: Uint8Array) =>
      invoke<string[]>('share_link_build_bytes', { kind, data: Array.from(data) }),
    readBytes: async (kind: 'skin', text: string) =>
      Uint8Array.from(await invoke<number[]>('share_link_read_bytes', { kind, text })),
  },

  // Options du jeu et du client intégré (`instances/settings/options_share.rs`) :
  // le `.properties` du client en fichier, et les deux dans un lien
  // `yuyuframe://options/…`. Mots de passe des macros jamais inclus.
  optionsShare: {
    /** Écrit le `.properties` du client ; rend le nombre de réglages. */
    exportClient: (instanceId: string, path: string) =>
      invoke<number>('instance_client_options_export', { instanceId, path }),
    /** Fusionne un `.properties` dans les options du client de l'instance. */
    importClient: (instanceId: string, path: string) =>
      invoke<number>('instance_client_options_import', { instanceId, path }),
    link: (instanceId: string, game: boolean, client: boolean) =>
      invoke<string[]>('instance_options_link', { instanceId, game, client }),
    preview: (link: string) => invoke<OptionsLinkInfo>('options_link_preview', { link }),
    /** Applique un lien à une instance (fusion) ; rend ce qui a été appliqué. */
    apply: (instanceId: string, link: string, game: boolean, client: boolean) =>
      invoke<OptionsLinkInfo>('instance_options_from_link', { instanceId, link, game, client }),
  },

  // Configurations JVM réutilisables (écran /jvm) — reliables à plusieurs
  // instances, c'est tout leur intérêt pour comparer deux jeux de drapeaux
  // sur le même monde.
  jvmProfiles: {
    list: () => invoke<JvmProfile[]>('jvm_profile_list'),
    /** `fromId` duplique une config existante au lieu de partir de zéro. */
    create: (name: string, fromId?: string) =>
      invoke<JvmProfile>('jvm_profile_create', { name, fromId }),
    save: (profile: JvmProfile) => invoke<JvmProfile>('jvm_profile_save', { profile }),
    delete: (id: string) => invoke<void>('jvm_profile_delete', { id }),
  },

  yuyu: {
    status: () => invoke<YuyuStatusResp>('yuyu_status'),
    ping: () => invoke<boolean>('yuyu_ping'),
    /** `acceptPrivacy` : la case du formulaire, exigée par le serveur. */
    register: (username: string, password: string, email: string, acceptPrivacy: boolean) =>
      invoke<YuyuSessionResp>('yuyu_register', { username, password, email, acceptPrivacy }),
    /** `login` accepte le pseudo ou l'e-mail. */
    login: (login: string, password: string) =>
      invoke<YuyuSessionResp>('yuyu_login', { login, password }),
    logout: () => invoke<void>('yuyu_logout'),
    refreshPlan: () => invoke<YuyuPlanResp>('yuyu_refresh_plan'),
    /** Page de paiement de la cotisation : `member` (seule) ou `premium`
     *  (avec la synchronisation), par an ou en douze mensualités. */
    createCheckout: (plan: 'member' | 'premium', billing: 'year' | 'month') =>
      invoke<YuyuCheckoutResp>('yuyu_create_checkout', { plan, billing }),
    /** Lève aussi le mot de passe provisoire et ferme les autres appareils. */
    changePassword: (current: string, newPassword: string, mfaCode?: string) =>
      invoke<void>('yuyu_change_password', { current, newPassword, mfaCode: mfaCode || null }),
    /** Envoie un code à la nouvelle adresse ; elle ne remplace l'ancienne
     *  qu'après `verifyEmail`. */
    setEmail: (email: string, password: string, mfaCode?: string) =>
      invoke<YuyuEmailResp>('yuyu_set_email', { email, password, mfaCode: mfaCode || null }),
    /** Seconde étape de la connexion (`mfaToken` vient de l'erreur
     *  `mfa_required` de `login`). */
    mfaVerify: (mfaToken: string, code: string) => invoke<YuyuSessionResp>('yuyu_mfa_verify', { mfaToken, code }),
    mfaResend: (mfaToken: string) => invoke<void>('yuyu_mfa_resend', { mfaToken }),
    mfaStatus: () => invoke<YuyuMfaResp>('yuyu_mfa_status'),
    /** Code de reconfirmation par e-mail, pour un compte sans application. */
    mfaStepUp: () => invoke<void>('yuyu_mfa_step_up'),
    totpSetup: (password: string, mfaCode?: string) =>
      invoke<YuyuTotpSetupResp>('yuyu_totp_setup', { password, mfaCode: mfaCode || null }),
    /** Rend les codes de secours, affichés cette seule fois. */
    totpEnable: (code: string) => invoke<string[]>('yuyu_totp_enable', { code }),
    backupCodes: (code: string) => invoke<string[]>('yuyu_backup_codes', { code }),
    verifyEmail: (code: string) => invoke<YuyuEmailResp>('yuyu_verify_email', { code }),
    resendEmailCode: () => invoke<void>('yuyu_resend_email_code'),
    emailStatus: () => invoke<YuyuEmailResp>('yuyu_email_status'),
    /** Même réponse que le compte existe ou non. */
    forgotPassword: (login: string) => invoke<void>('yuyu_forgot_password', { login }),
    resetPassword: (login: string, code: string, newPassword: string) =>
      invoke<void>('yuyu_reset_password', { login, code, newPassword }),
    listDevices: () => invoke<YuyuDevice[]>('yuyu_list_devices'),
    revokeDevice: (id: string) => invoke<void>('yuyu_revoke_device', { id }),
    /** Connecter un autre appareil : un code de 5 minutes, à usage unique
     *  (`components/account/LinkDeviceModal.tsx`). */
    linkCreate: () => invoke<LinkCode>('yuyu_link_create'),
    linkStatus: (id: string) => invoke<LinkStatus>('yuyu_link_status', { id }),
    linkCancel: (id: string) => invoke<void>('yuyu_link_cancel', { id }),
    /** Se connecter avec le code (ou le lien `yuyuframe://link/…`) d'un autre appareil. */
    linkRedeem: (code: string) => invoke<YuyuSessionResp>('yuyu_link_redeem', { code }),
    /** Après ajout/retrait d'un compte Minecraft (sert au support). */
    syncMinecraftAccounts: () => invoke<void>('yuyu_sync_minecraft_accounts'),
  },

  /** Réglages poussés par le back-office (voir stores/useFleet.ts). */
  fleet: {
    /** Dernière configuration connue, sans appel réseau. */
    config: () => invoke<FleetConfig>('fleet_config'),
    /** Force une relecture depuis le serveur. */
    refresh: () => invoke<FleetConfig>('fleet_refresh'),
  },

  support: {
    categories: () => invoke<SupportCategory[]>('support_categories'),
    list: () => invoke<TicketSummary[]>('support_list'),
    /** Ouvre la conversation, et marque au passage les réponses comme lues. */
    get: (id: string) => invoke<TicketDetail>('support_get', { id }),
    create: (input: { category: string; subject: string; message: string; diagnostic?: string | null }) =>
      invoke<TicketDetail>('support_create', input),
    reply: (id: string, message: string) => invoke<TicketDetail>('support_reply', { id, message }),
    editMessage: (id: string, messageId: string, message: string) =>
      invoke<TicketDetail>('support_edit_message', { id, messageId, message }),
    /** Retire un ticket clos de la liste ; l'équipe garde la conversation. */
    hide: (id: string) => invoke<void>('support_hide', { id }),
    /** Rapport montré à la personne avant l'envoi — jamais joint sans accord. */
    diagnostic: (instanceId?: string | null) =>
      invoke<string>('support_diagnostic', { instanceId: instanceId ?? null }),
  },

  /** Rapports de plantage. Rien ne part sans un clic : `send` est le seul
   *  appel qui sorte du poste. */
  crashes: {
    /** Les rapports gardés sur ce PC, envoyés ou non. */
    list: () => invoke<LocalCrashSummary[]>('crash_list'),
    get: (id: string) => invoke<LocalCrashReport>('crash_get', { id }),
    /** Efface le fichier local. Ce qui est déjà envoyé reste chez l'équipe. */
    delete: (id: string) => invoke<void>('crash_delete', { id }),
    send: (id: string) => invoke<RemoteCrashSummary>('crash_send', { id }),
    /** Les rapports envoyés par ce compte, avec le statut de l'équipe. */
    remote: () => invoke<RemoteCrashSummary[]>('crash_remote_list'),
    /** Retire un rapport envoyé de sa liste (et le fichier local avec). */
    hide: (id: string, localId?: string | null) =>
      invoke<void>('crash_remote_hide', { id, localId: localId ?? null }),
    /** Le rapport mis en forme, à coller ailleurs (Discord, auteur d'un mod). */
    asText: (id: string) => invoke<string>('crash_as_text', { id }),
  },

  plan: {
    /** Le Rust dit si la session peut ouvrir un écran payant. Rejette avec le
     *  code `plan_required` et `extra.required_plan` (voir PlanGate). */
    guard: (feature: string) => invoke<void>('plan_guard', { feature }),
  },

  auth: {
    status: () => invoke<AuthStatus>('auth_status'),
    startDevice: () => invoke<DeviceAuthResponse>('auth_start_device'),
    poll: () => invoke<PollResponse>('auth_poll'),
    logout: () => invoke<void>('auth_logout'),
    /** Page de connexion Microsoft dans l'appli (téléphone) ; `false` là où
     *  l'appli n'en a pas (ordinateur) : ouvrir alors le navigateur. */
    openSignInPage: (url: string, code: string, title: string, close: string) =>
      invoke<boolean>('sign_in_page_open', { url, code, title, close }),
    closeSignInPage: () => invoke<void>('sign_in_page_close'),
  },

  mc: {
    accounts: () => invoke<McAccountInfo[]>('mc_list_accounts'),
    switch: (uuid: string) => invoke<McAccountInfo>('mc_switch', { uuid }),
    /** Renvoie le compte actif après suppression (`null` s'il n'en reste aucun). */
    // Ajouter ou retirer un compte hors ligne change le profil synchronisé.
    delete: (uuid: string) => thenProfileSync(invoke<McAccountInfo | null>('mc_delete', { uuid })),
    addOffline: (username: string) => thenProfileSync(invoke<McAccountInfo>('mc_add_offline', { username })),
  },

  /**
   * Skins — voir `account/skins/skin.rs` : un skin est une URL déjà
   * hébergée (celle d'un compte premium chez Mojang, ou celle que
   * l'utilisateur fournit) plus le modèle à employer. Le launcher n'héberge
   * rien, donc il n'y a pas de skin « à envoyer » : seulement à désigner.
   */
  skin: {
    /** Skin d'un joueur premium, cherché par son pseudo. */
    resolvePlayer: (username: string) => invoke<ResolvedSkin>('skin_resolve_player', { username }),
    /** Skin actuel de chaque joueur, lu chez Mojang (data URI, `null` = défaut). Voir lib/heads.ts. */
    heads: (uuids: string[]) => invoke<(string | null)[]>('skin_heads', { uuids }),
    /** Skin que Mojang sert pour ce compte en ce moment. */
    ofAccount: (uuid: string) => invoke<ResolvedSkin>('skin_of_account', { uuid }),
    /** Vérifie qu'une URL mène bien à un skin, et en rend l'aperçu. */
    checkUrl: (url: string) => invoke<CheckedSkin>('skin_check_url', { url }),
    /** Range un PNG du disque. Ce qu'il devient dépend du compte — voir `apply`. */
    importFile: (sourcePath: string) => invoke<CheckedSkin>('skin_import_file', { sourcePath }),
    /** Lit un PNG du disque comme base de dessin, sans le ranger : rend son
     *  data URI validé. */
    readFile: (sourcePath: string) => invoke<string>('skin_read_file', { sourcePath }),
    /**
     * Range un PNG produit par l'éditeur. Il devient un skin importé comme un
     * autre ; le modèle vient de l'éditeur, seul à le connaître.
     */
    importBytes: (data: string, variant: SkinVariant) =>
      invoke<CheckedSkin>('skin_import_bytes', { data, variant }),
    /** Écrit le PNG à l'emplacement choisi dans le sélecteur d'enregistrement. */
    exportPng: (data: string, path: string) => invoke<void>('skin_export_png', { data, path }),
    /**
     * Compte Microsoft : posé chez Mojang — et si c'est un fichier, envoyé chez
     * eux, ce qui le transforme en skin hébergé. Hors ligne : enregistré ici.
     */
    apply: (uuid: string, kind: SkinKind, source: string, variant: SkinVariant, origin: string) =>
      thenProfileSync(invoke<SkinRef>('skin_apply', { uuid, kind, source, variant, origin })),
    /**
     * Compte hors ligne : fait héberger par Mojang le skin que porte le compte,
     * et rend son adresse. Demande un compte YuyuFrame connecté ; un échec ne
     * retire pas le skin, il reste seulement invisible des autres joueurs.
     */
    host: (uuid: string) => thenProfileSync(invoke<string>('skin_host', { uuid })),
    /** Skins déjà portés, du plus récent au plus ancien. */
    history: (uuid: string) => invoke<SkinHistoryEntry[]>('skin_history', { uuid }),
    historyForget: (uuid: string, id: number) => thenProfileSync(invoke<void>('skin_history_forget', { uuid, id })),
    remove: (uuid: string) => thenProfileSync(invoke<void>('skin_remove', { uuid })),
    current: (uuid: string) => invoke<SkinRef | null>('skin_current', { uuid }),
    /** Data URI du skin enregistré — `null` si aucun, ou aperçu indisponible. */
    preview: (uuid: string) => invoke<string | null>('skin_preview_for_account', { uuid }),

    /**
     * Catalogue Ely.by. Les étiquettes tiennent lieu de recherche : les skins
     * n'ont pas de titre. 40 entrées par page, taille imposée par Ely.by.
     */
    catalog: (
      page: number,
      tags: string[],
      color: string | null,
      /** `old`, `new` (= bras classiques) ou `slim` ; `null` = tous. */
      format: SkinFormat | null,
      /** Catégorie Ely.by, casse comprise ; `null` = toutes. */
      kind: SkinKindFilter | null,
      /**
       * Lève les deux filtres à la fois : celui d'Ely.by et celui de
       * YuyuFrame. Un seul interrupteur, parce qu'un bouton « afficher le
       * contenu sensible » qui continuerait d'en retirer ne tiendrait sa
       * promesse qu'à moitié.
       *
       * Quand il est à `false`, une page rend moins de 40 entrées —
       * l'appelant ne doit pas supposer de taille fixe.
       */
      showSensitive: boolean,
    ) =>
      invoke<CatalogPage>('skin_catalog_browse', {
        page,
        tags,
        color,
        format,
        kind,
        showSensitive,
      }),
    /**
     * Aperçus des seules cases affichées, dans l'ordre demandé. `null` pour
     * celles dont l'image n'a pas pu être obtenue.
     */
    catalogPreviews: (urls: string[]) => invoke<(string | null)[]>('skin_catalog_previews', { urls }),
  },

  deepLink: {
    // Lien yuyuframe://join?... reçu à un tout premier lancement (app pas
    // encore ouverte quand l'OS a passé l'URL en argument) — voir
    // commands::deep_link côté Rust pour pourquoi ça ne peut pas être un
    // simple event émis directement (frontend pas encore monté à ce moment).
    // Le cas "app déjà ouverte" arrive lui via l'event `deep_link_join`
    // (voir useTauriEvent dans App.tsx).
    takePending: () => invoke<string | null>('take_pending_deep_link'),
  },

  /** Événements émis pendant que la fenêtre n'existait plus (fermée au
   *  lancement) — récupérés au montage et rejoués. Voir commands::pending. */
  pending: {
    take: () => invoke<{ name: string; payload: unknown }[]>('take_pending_events'),
  },

  // Apparaître en jeu comme joueur YuyuFrame (Backend `play/presence.rs`).
  presence: {
    isVisible: () => invoke<boolean>('presence_get_visible'),
    setVisible: (visible: boolean) => invoke<void>('presence_set_visible', { visible }),
  },

  launch: {
    /** `useAgent` : jouer avec le client intégré ou sans lui (voir
     *  `agentStatus`). Omis = avec, comme avant l'arrivée du choix. */
    start: (instanceId: string, avoidBeta = true, showConsole = true, connectServer?: string, useAgent = true) =>
      invoke<void>('launch_game', { instanceId, avoidBeta, showConsole, connectServer, useAgent }),
    /** Un Minecraft de plus sur une instance qui tourne déjà : même dossier,
     *  compte actif. Le Rust lui donne sa propre clé de partie (`state::instance_of`). */
    startExtra: (instanceId: string, avoidBeta = true, showConsole = true, useAgent = true) =>
      invoke<void>('launch_game', { instanceId, avoidBeta, showConsole, useAgent, extra: true }),
    startP2p: (instanceId: string, avoidBeta = true, showConsole = true, connectServer?: string, useAgent = true) =>
      invoke<void>('launch_game', { instanceId, p2p: true, avoidBeta, showConsole, connectServer, useAgent }),
    /** Ce que le client intégré peut faire sur cette version — et ce qui
     *  l'en empêche, quand quelque chose l'en empêche. La réponse vient du
     *  Rust : la liste des versions tissables vit dans le code de l'agent,
     *  pas dans l'interface. */
    agentStatus: (mcVersion: string, loader?: string | null) =>
      invoke<AgentStatus>('launcher_agent_status', { mcVersion, loader: loader ?? null }),
    reloadAgent: () =>
      invoke<void>('reload_agent'),
    cancel: (instanceId: string) =>
      invoke<void>('cancel_launch', { instanceId }),
    /** Les instances qui tournent, d'après le Rust — la seule source qui
     *  survive à la fermeture de la fenêtre au lancement. */
    running: () => invoke<string[]>('running_instances'),
    listSavedServers: (instanceId: string) =>
      invoke<SavedServer[]>('list_saved_servers', { instanceId }),
    pingServer: (address: string) =>
      invoke<ServerPingInfo>('ping_server', { address }),
  },

  /** Écran Serveurs : le catalogue de Modrinth et les listes des instances. */
  servers: {
    search: (query: CatalogQuery) =>
      invoke<{ servers: CatalogServer[]; total: number; page: number; page_size: number }>('server_catalog_search', { query }),
    get: (id: string) => invoke<CatalogServerDetail>('server_catalog_get', { id }),
    categories: () => invoke<{ name: string; header: string }[]>('server_catalog_categories'),
    modpack: (versionId: string) => invoke<ServerModpack>('server_catalog_modpack', { versionId }),
    all: () => invoke<InstanceServers[]>('servers_all'),
    /** Faux si le serveur était déjà dans la liste. */
    add: (instanceId: string, name: string, address: string, resourcePacks: ResourcePacks = 'prompt') =>
      invoke<boolean>('server_add', { instanceId, name, address, resourcePacks }),
    remove: (instanceId: string, address: string) => invoke<boolean>('server_remove', { instanceId, address }),
    edit: (instanceId: string, address: string, newName: string, newAddress: string, resourcePacks: ResourcePacks = 'prompt') =>
      invoke<boolean>('server_edit', { instanceId, address, newName, newAddress, resourcePacks }),
    /** Le serveur répond-il, exige-t-il des mods, renvoie-t-il n'importe quel
     *  numéro de version (`servers/probe.rs`) ? */
    probe: (address: string) =>
      invoke<{ reachable: boolean; echoes_all: boolean; modded: string | null; server_version: string }>('server_probe', { address }),
    /** Le serveur accepte-t-il cette version du jeu ? `null` = on ne sait pas. */
    probeVersion: (address: string, version: string) => invoke<boolean | null>('server_probe_version', { address, version }),
  },

  /** Avis déposés depuis le launcher, sous le compte YuyuFrame. Un seul par
   *  compte : on le remplace, on n'en empile pas. Le pseudo affiché sur le
   *  site est celui du compte, ajouté côté serveur. */
  reviews: {
    mine: () => invoke<MyReview | null>('review_mine'),
    /** `comment` vide (ou absent) = la note seule : elle compte dans la
     *  moyenne du site sans y publier de carte. */
    submit: (rating: number, comment?: string) =>
      invoke<void>('review_submit', { rating, comment: comment ?? '' }),
    remove: () => invoke<void>('review_delete'),
  },

  /** Classement compétitif vérifié (`/v1/ranked`). Lecture seule : c'est le
   *  jeu qui envoie les duels. Réponse brute, lue par `lib/competitive.ts`. */
  ranked: {
    state: (uuid: string) => invoke<unknown>('ranked_state', { uuid }),
    history: (uuid: string, mode?: ModeKey, before?: number) =>
      invoke<ApiHistoryPage>('ranked_history', { uuid, mode: mode ?? null, before: before ?? null }),
    summary: (uuid: string) => invoke<ApiSummary>('ranked_summary', { uuid }),
    leaderboard: (mode: ModeKey, uuid?: string) => invoke<ApiBoard>('ranked_leaderboard', { mode, uuid: uuid ?? null }),
    friendsLeaderboard: (mode: ModeKey, uuid?: string) => invoke<ApiBoard>('ranked_friends_leaderboard', { mode, uuid: uuid ?? null }),
    /** Tout l'écran en une requête ; `ranked_unavailable` sur une API d'avant. */
    overview: (uuid: string) => invoke<ApiOverview>('ranked_overview', { uuid }),
  },

  /** Amis (`/v1/friends`). Les changements arrivent aussi en direct par
   *  l'événement `friends_event` (voir `stores/useFriends.ts`). */
  friends: {
    list: () => invoke<FriendList>('friends_list'),
    /** Atelier de dev : amis de démonstration rendus au jeu à la place des vrais (`null` = les vrais). Sans effet en release. */
    gameDemo: (list: FriendList | null) => invoke<void>('game_friends_demo', { list }),
    /** Qui est derrière un code ami, avant de l'ajouter. */
    lookup: (code: string) => invoke<LookupResult>('friends_lookup', { code }),
    /** Par code ami (« Ghasty#4821 ») ou par l'identifiant public d'un aperçu. */
    request: (by: { code: string } | { id: string }) =>
      invoke<RequestSent>('friends_request', 'code' in by ? { code: by.code, id: null } : { code: null, id: by.id }),
    regenerateCode: () => invoke<{ code: string }>('friends_regenerate_code'),
    accept: (id: number) => invoke<void>('friends_accept', { id }),
    decline: (id: number) => invoke<void>('friends_decline', { id }),
    cancel: (id: number) => invoke<void>('friends_cancel', { id }),
    remove: (id: string) => invoke<void>('friends_remove', { id }),
    block: (id: string) => invoke<void>('friends_block', { id }),
    unblock: (id: string) => invoke<void>('friends_unblock', { id }),
    /** `customMinutes` absent : sans fin. */
    setStatus: (status: MyStatusKind, customText: string | null, customMinutes: number | null) =>
      invoke<MyStatus>('friends_set_status', { status, customText, customMinutes }),
    setSettings: (settings: FriendSettings) => invoke<FriendSettings>('friends_set_settings', { settings }),
    setServerShare: (id: string, shared: boolean) => invoke<void>('friends_set_server_share', { id, shared }),
    /** Demander à un ami de me montrer son serveur (mon « Rejoindre » est grisé). */
    requestServer: (id: string) => invoke<void>('friends_request_server', { id }),
    invite: (id: string) => invoke<void>('friends_invite', { id }),
    /** Le serveur public où je joue (annoncé par le jeu), `null` sinon. */
    myServer: () => invoke<string | null>('friends_my_server'),
    declineInvite: (invite: string) => invoke<void>('friends_decline_invite', { invite }),
    /** Relire une invitation (ouverte depuis son message privé Discord). */
    getInvite: (invite: string) => invoke<ApiReceivedInvite>('friends_get_invite', { invite }),
    /** Qui m'a fait rejoindre par le bouton « Rejoindre » de son statut Discord. */
    ticketLookup: (ticket: string) => invoke<LookupResult>('friends_ticket_lookup', { ticket }),
    myProfile: () => invoke<MyProfile>('friends_my_profile'),
    setProfile: (profile: MyProfile) => invoke<MyProfile>('friends_set_profile', { profile }),
    profile: (id: string) => invoke<PublicProfile>('friends_profile', { id }),
    competitive: (id: string) => invoke<ApiFriendCompetitive>('friends_competitive', { id }),
    report: (id: string, reason: ReportReason, details: string) => invoke<void>('friends_report', { id, reason, details }),
  },

  /** Compte Discord lié (`/v1/discord/link`). */
  discord: {
    get: () => invoke<DiscordLink>('discord_link_get'),
    /** L'adresse de la connexion Discord, à ouvrir dans le navigateur ; la
     *  suite arrive par le flux (`discord_changed`). */
    start: () => invoke<{ url: string }>('discord_link_start'),
    update: (settings: { show_to_friends?: boolean; dm_invites?: boolean }) => invoke<void>('discord_link_update', { settings }),
    unlink: () => invoke<void>('discord_unlink'),
    /** Le statut Discord peut-il montrer mon serveur (et son bouton « Rejoindre ») ? */
    configurePresence: (showServer: boolean) => invoke<void>('discord_presence_configure', { showServer }),
  },

  /** Missions et passe de saison (`/v1/pass`), images du back-office. */
  pass: {
    state: () => invoke<ApiPass>('pass_state'),
    /** Remplace une mission du jour (une relance par jour) ; rend l'état à jour. */
    reroll: (id: number) => invoke<ApiPass>('pass_reroll', { id }),
    /** Atelier de dev : missions de démonstration rendues au jeu à la place des vraies (`null` = les vraies). Sans effet en release. */
    gameDemo: (list: unknown[] | null) => invoke<void>('game_missions_demo', { list }),
    /** Une image en data URI ; `null` si elle manque (icône par défaut). */
    asset: (id: string) => invoke<string | null>('content_asset', { id }),
  },

  /** Calendrier de l'avent : le calendrier du moment (`calendar: null` hors saison), ouvrir une case. */
  advent: {
    state: () => invoke<AdventStateResponse>('advent_state'),
    open: (day: number) => invoke<AdventOpened>('advent_open', { day }),
  },

  /** Ma bibliothèque (bannières, couleurs de profil, couleurs du launcher, titres). */
  cosmetics: {
    mine: () => invoke<ProfileLibrary>('cosmetics_mine'),
  },

  /** Notifications Windows (envoyées par le Rust) et pastille de la barre des tâches. */
  notifications: {
    configure: (os: boolean, friendOnline: boolean) => invoke<void>('notifications_configure', { os, friendOnline }),
    setBadge: (count: number) => invoke<void>('set_unread_badge', { count }),
    /** Atelier de développement : rejoue un événement d'ami comme s'il venait
     *  du flux (notification Windows + notice), après `delaySecs`. */
    demo: (event: FriendEvent, name: string, delaySecs: number) => invoke<void>('friends_demo_event', { event, name, delaySecs }),
  },

  sync: {
    list: () => invoke<SyncInstance[]>('sync_list_instances'),
    listSaves: (instanceId: string) =>
      invoke<SaveInfo[]>('sync_list_saves', { instanceId }),
    /** Envoie la config de l'instance ; les mods, packs et shaders ne
     *  partent qu'en référence. Ce PC l'emporte sur un vrai conflit. Jamais
     *  les mondes. */
    push: (instanceId: string) => invoke<SyncOutcome>('sync_push_instance', { instanceId }),
    /** Récupère la config et retélécharge ce qui manque. Le serveur l'emporte
     *  sur un vrai conflit. */
    pull: (syncId: number, instanceId: string) =>
      invoke<SyncOutcome>('sync_pull_instance', { syncId, instanceId }),
    delete: (syncId: number) =>
      invoke<void>('sync_delete_instance', { syncId }),
    /** Les fichiers de config stockés sur le serveur. */
    manifest: (syncId: number) => invoke<SyncManifest>('sync_manifest', { syncId }),
    /** Ce qui changerait si on envoyait maintenant, sans rien envoyer. */
    diff: (syncId: number, instanceId: string) => invoke<SyncDiff>('sync_diff', { syncId, instanceId }),
    /** Mods, packs et shaders décrits par le bloc. */
    referencedMods: (syncId: number) => invoke<ReferencedMod[]>('sync_referenced_mods', { syncId }),
    usage: () => invoke<SyncUsage>('sync_usage'),
    /** Où en est chaque instance de cet appareil, et l'interrupteur. */
    overview: () => invoke<SyncOverview>('sync_overview'),
    /** Les appareils qui synchronisent des instances du compte. */
    devices: () => invoke<SyncDevice[]>('sync_devices'),
    /** Le profil du compte : réglages du launcher (texte `clé=valeur`),
     *  comptes hors ligne et skins publiés. Rend les réglages fusionnés. */
    profile: (settings: string, fromHere: boolean) =>
      invoke<{ settings: string | null; accounts_changed: boolean; accounts: number; skins: number }>('sync_profile', { settings, fromHere }),
    /** La dernière version synchronisée du profil, lue sur cet appareil. */
    profileView: () => invoke<ProfileView>('sync_profile_view'),
    /** Allumer lance tout de suite une passe sur toutes les instances. */
    setAuto: (enabled: boolean) => invoke<void>('sync_set_auto', { enabled }),
    /** Réglages d'une instance synchronisée, lus sur le serveur (pour les
     *  changer depuis un appareil qui ne l'a pas). */
    remoteSettings: (syncId: number) => invoke<RemoteSettings>('sync_remote_settings', { syncId }),
    /** `null` retire le réglage. Appliqué par l'appareil qui a l'instance
     *  avant son prochain lancement. */
    setRemoteSettings: (syncId: number, path: string, changes: Record<string, string | null>) =>
      invoke<void>('sync_remote_settings_set', { syncId, path, changes }),
    /** Ajoute une version Modrinth (mod, pack, shader) à la liste du cloud
     *  d'une instance d'un autre appareil, sans rien télécharger ici : le PC
     *  la télécharge à sa prochaine synchronisation. Rend le fichier ajouté. */
    remoteAddMod: (syncId: number, versionId: string) => invoke<string>('sync_remote_add_mod', { syncId, versionId }),
    /** Retire `dossier/fichier` de la liste du cloud d'une instance. */
    remoteRemoveMod: (syncId: number, key: string) => invoke<void>('sync_remote_remove_mod', { syncId, key }),
    /** Instance synchronisée avec laquelle cette instance partage ses réglages. */
    link: (instanceId: string) => invoke<number | null>('sync_link_get', { instanceId }),
    setLink: (instanceId: string, syncId: number | null) => invoke<void>('sync_link_set', { instanceId, syncId }),
  },

  /** Fenêtre principale et arrière-plan. */
  window: {
    /** Efface la fenêtre après un lancement. Ferme (et rend la mémoire de la
     *  webview) quand l'arrière-plan est autorisé, réduit sinon. */
    hideForLaunch: (enabled: boolean) => invoke<{ mode: 'closed' | 'minimized' | 'kept' }>('window_hide_for_launch', { enabled }),
    /** Pousse le réglage vers le Rust : la boucle d'événements de Tauri décide
     *  de s'éteindre ou non sans pouvoir lire la base. */
    setBackgroundAllowed: (allowed: boolean) => invoke<void>('window_set_background_allowed', { allowed }),
    backgroundStatus: () => invoke<{ allowed: boolean; game_running: boolean }>('window_background_status'),
  },

  /** Sauvegardes d'instance (voir `types/backup.ts`). Locales par défaut ;
   *  les morceaux sont partagés entre sauvegardes, donc dix versions d'un
   *  monde coûtent à peine plus qu'une. */
  backup: {
    /** `instanceId` absent : toutes les instances. */
    list: (instanceId?: string | null) => invoke<BackupOverview>('backup_list', { instanceId: instanceId ?? null }),
    get: (instanceId: string, backupId: string) => invoke<BackupDetail>('backup_get', { instanceId, backupId }),
    create: (instanceId: string) => invoke<BackupSummary>('backup_create', { instanceId }),
    /** `replace` vide d'abord les dossiers couverts — le seul vrai retour en
     *  arrière. Sans lui, on ajoute et on écrase sans rien retirer. */
    restore: (instanceId: string, backupId: string, replace = false) =>
      invoke<number>('backup_restore', { instanceId, backupId, options: { replace } }),
    delete: (instanceId: string, backupId: string) => invoke<void>('backup_delete', { instanceId, backupId }),
    /** Ménage du dépôt de morceaux ; rend les octets libérés. */
    collectGarbage: () => invoke<number>('backup_collect_garbage'),
    settings: (instanceId?: string | null) =>
      invoke<InstanceBackupSettings>('backup_settings_get', { instanceId: instanceId ?? null }),
    saveSettings: (settings: BackupSettings, instanceId?: string | null) =>
      invoke<void>('backup_settings_save', { instanceId: instanceId ?? null, settings }),
    /** Rend une instance au réglage général. */
    resetSettings: (instanceId: string) => invoke<void>('backup_settings_reset', { instanceId }),
  },

  /** Statistiques de jeu, entièrement locales (voir `types/stats.ts`). */
  stats: {
    /** `query` absent : les 30 derniers jours, sans filtre. */
    get: (query?: StatsQuery) => invoke<StatsData>('stats_get', { query: query ?? null }),
    /** Efface tout l'historique de jeu de ce PC. Irréversible. */
    clear: () => invoke<number>('stats_clear'),
  },

  system: {
    memoryInfo: (loader?: string, modCount?: number) => invoke<SystemMemoryInfo>('system_memory_info', { loader, modCount }),
    getDataRoot: () => invoke<string>('data_root_get'),
    setDataRoot: (newParent: string) => invoke<string>('data_root_set', { newParent }),
    openFolder: (path: string) => invoke<void>('open_folder', { path }),
  },

  // Une instance du cloud (`cloud:<id>`) : la liste et les gestes passent par
  // le cloud (voir plus haut), rien ne touche au disque.
  mods: {
    list: (instanceId: string) => {
      const syncId = cloudSyncId(instanceId)
      if (syncId !== null) return cloudRefs(syncId, ['mods']).then((refs) => refs.map(cloudMod))
      return invoke<Mod[]>('mods_list', { instanceId })
    },
    toggle: (instanceId: string, name: string) => {
      const syncId = cloudSyncId(instanceId)
      if (syncId !== null) return invoke<ReferencedMod>('sync_remote_toggle', { syncId, key: `mods/${name}` }).then(cloudMod)
      return invoke<Mod>('mods_toggle', { instanceId, name })
    },
    delete: (instanceId: string, name: string) => {
      const syncId = cloudSyncId(instanceId)
      if (syncId !== null) return invoke<void>('sync_remote_remove_mod', { syncId, key: `mods/${name}` })
      return invoke<void>('mods_delete', { instanceId, name })
    },
    install: (instanceId: string, url: string, filename: string) => {
      const syncId = cloudSyncId(instanceId)
      if (syncId !== null) return cloudAdd(syncId, url, filename).then(cloudMod)
      return invoke<Mod>('mods_install', { instanceId, url, filename })
    },
    installCurseforge: (instanceId: string, url: string, filename: string) => {
      // Une référence CurseForge du cloud demande l'identifiant du projet,
      // que l'adresse du fichier ne donne pas.
      if (cloudSyncId(instanceId) !== null) return Promise.reject(cloudRefusal())
      return invoke<Mod>('curseforge_mod_install', { instanceId, url, filename })
    },

    upload: async (instanceId: string, file: File): Promise<Mod> => {
      if (cloudSyncId(instanceId) !== null) throw cloudRefusal()
      const data = Array.from(new Uint8Array(await file.arrayBuffer()))
      return invoke<Mod>('mods_upload', { instanceId, filename: file.name, data })
    },

    importPaths: (instanceId: string, paths: string[]) =>
      cloudSyncId(instanceId) !== null
        ? Promise.reject(cloudRefusal())
        : invoke<ImportResult>('mods_import_paths', { instanceId, paths }),

    /** L'icône lue dans le jar ; absente pour une instance du cloud (pas de
     *  jar ici), l'écran prend alors celle de Modrinth. */
    icon: (instanceId: string, name: string) =>
      cloudSyncId(instanceId) !== null
        ? Promise.reject(cloudRefusal())
        : invoke<string>('mod_icon', { instanceId, name }),

    checkUpdateSafety: (
      instanceId: string,
      mcVersion: string,
      loader: string,
      candidates: Array<{ name: string; newVersion: string }>,
    ) => cloudSyncId(instanceId) !== null
      ? Promise.resolve([] as Array<{ name: string; safe: boolean; blockedBy: string[] }>)
      : invoke<Array<{ name: string; safe: boolean; blockedBy: string[] }>>(
        'mods_check_update_safety', { instanceId, mcVersion, loader, candidates },
      ),

    /** Incompatibilités déjà présentes entre les mods installés, dans les
     *  deux sens (`depends` hors plage et `breaks` déclarés). */
    checkConflicts: (instanceId: string, mcVersion: string, loader: string) =>
      cloudSyncId(instanceId) !== null
        ? Promise.resolve([] as ModConflict[])
        : invoke<ModConflict[]>('mods_check_conflicts', { instanceId, mcVersion, loader }),

    searchAdvanced: (input: ModrinthAdvancedSearchInput) =>
      invoke<ModrinthSearchResponse>('mods_search_advanced', { input }),
  },

  /** Packs de ressources et shaders de l'instance. Pas de `toggle` ici,
   *  contrairement aux mods : c'est le jeu qui active un pack (options.txt
   *  pour les ressources, configuration du mod de shaders pour les shaders),
   *  pas un renommage de fichier. */
  packs: {
    list: (instanceId: string, kind: PackKind) => {
      const syncId = cloudSyncId(instanceId)
      if (syncId !== null) return cloudRefs(syncId, [packFolder(kind)]).then((refs) => refs.map((r) => cloudPack(r, kind)))
      return invoke<PackInfo[]>('packs_list', { instanceId, kind })
    },
    /** Vignette `pack.png` en data URI, `null` si le pack n'en a pas. */
    icon: (instanceId: string, kind: PackKind, name: string) =>
      cloudSyncId(instanceId) !== null
        ? Promise.resolve(null)
        : invoke<string | null>('packs_icon', { instanceId, kind, name }),
    install: (instanceId: string, kind: PackKind, url: string, filename: string) => {
      const syncId = cloudSyncId(instanceId)
      if (syncId !== null) return cloudAdd(syncId, url, filename).then((r) => cloudPack(r, kind))
      return invoke<PackInfo>('packs_install', { instanceId, kind, url, filename })
    },
    delete: (instanceId: string, kind: PackKind, name: string) => {
      const syncId = cloudSyncId(instanceId)
      if (syncId !== null) return invoke<void>('sync_remote_remove_mod', { syncId, key: `${packFolder(kind)}/${name}` })
      return invoke<void>('packs_delete', { instanceId, kind, name })
    },
    importPaths: (instanceId: string, kind: PackKind, paths: string[]) =>
      cloudSyncId(instanceId) !== null
        ? Promise.reject(cloudRefusal())
        : invoke<PackInfo[]>('packs_import_paths', { instanceId, kind, paths }),
  },

  /** Horizon : registre `horizon-mods`, contenu installé, mods natifs
   *  (`minecraft/launcher/horizon/content.rs` et `native/`). `loaderVersion`
   *  = `instance.loader_version`, pour savoir quel build d'Horizon jouera. */
  horizon: {
    registry: (loaderVersion: string) =>
      invoke<HorizonRegistry>('horizon_registry', { loaderVersion }),
    // Une instance Horizon du cloud : ses mods se lisent, s'ajoutent depuis le
    // registre, s'allument et se retirent dans la liste du cloud.
    installed: (instanceId: string, loaderVersion: string) => {
      const syncId = cloudSyncId(instanceId)
      if (syncId !== null) {
        return cloudRefs(syncId, ['horizon-mods', 'horizon-native-mods', 'shaderpacks']).then((refs) => refs
          .filter((r) => r.folder !== 'shaderpacks' || /\.hshader(\.disabled)?$/i.test(r.file))
          .map((r): HorizonInstalled => ({
            file: r.file,
            kind: r.folder === 'horizon-native-mods' ? 'native-mod' : r.folder === 'shaderpacks' ? 'shader' : 'mod',
            id: r.project_id,
            name: r.file.replace(/\.(hmod|hshader)(\.disabled)?$/i, ''),
            version: r.version ?? '',
            enabled: r.enabled,
            size: r.size,
            icon: null,
            project: r.project_id || null,
            update: null,
            revoked: null,
            made_for: null,
            changes_game: false,
          })))
      }
      return invoke<HorizonInstalled[]>('horizon_content_list', { instanceId, loaderVersion })
    },
    /** `world` : le dossier du monde, pour un pack de données. */
    // Dans le cloud : seule la référence part (`sync_remote_add_horizon`),
    // l'ancienne version du même projet est remplacée côté Rust. Pas de
    // pack de données : il vit dans un monde, que le cloud ne garde pas.
    install: (instanceId: string, projectId: string, loaderVersion: string, version?: string, replace?: string, world?: string) => {
      const syncId = cloudSyncId(instanceId)
      if (syncId !== null) {
        if (world) return Promise.reject(cloudRefusal())
        return invoke<ReferencedMod>('sync_remote_add_horizon', { syncId, projectId, version: version ?? null }).then(() => [projectId])
      }
      return invoke<string[]>('horizon_content_install', { instanceId, projectId, version, loaderVersion, replace, world })
    },
    worlds: (instanceId: string) =>
      cloudSyncId(instanceId) !== null ? Promise.resolve([] as HorizonWorld[]) : invoke<HorizonWorld[]>('horizon_worlds', { instanceId }),
    datapacks: (instanceId: string) =>
      cloudSyncId(instanceId) !== null ? Promise.resolve([] as HorizonDataPack[]) : invoke<HorizonDataPack[]>('horizon_datapacks', { instanceId }),
    datapackToggle: (instanceId: string, world: string, file: string, enabled: boolean) =>
      invoke<void>('horizon_datapack_toggle', { instanceId, world, file, enabled }),
    datapackRemove: (instanceId: string, world: string, file: string) =>
      invoke<void>('horizon_datapack_delete', { instanceId, world, file }),
    modpacks: (instanceId: string) =>
      cloudSyncId(instanceId) !== null
        ? Promise.resolve([] as HorizonInstalledPack[])
        : invoke<HorizonInstalledPack[]>('horizon_modpack_list', { instanceId }),
    modpackRemove: (instanceId: string, packId: string) =>
      invoke<void>('horizon_modpack_remove', { instanceId, packId }),
    // Dans le cloud, le Rust bascule `mod.<id>` de `horizon-mods.txt` (ou le
    // `.disabled` d'un shader) : on ne bascule que si l'état diffère.
    toggle: (instanceId: string, file: string, enabled: boolean, loaderVersion: string) => {
      const syncId = cloudSyncId(instanceId)
      if (syncId !== null) {
        return cloudRefs(syncId, ['horizon-mods', 'horizon-native-mods', 'shaderpacks']).then((refs) => {
          const r = refs.find((x) => x.file === file)
          if (!r || r.enabled === enabled) return undefined
          return invoke<ReferencedMod>('sync_remote_toggle', { syncId, key: `${r.folder}/${r.file}` }).then(() => undefined)
        })
      }
      return invoke<void>('horizon_content_toggle', { instanceId, file, enabled, loaderVersion })
    },
    remove: (instanceId: string, file: string) => {
      const syncId = cloudSyncId(instanceId)
      if (syncId !== null) {
        return cloudRefs(syncId, ['horizon-mods', 'horizon-native-mods', 'shaderpacks']).then((refs) => {
          const r = refs.find((x) => x.file === file)
          return r ? invoke<void>('sync_remote_remove_mod', { syncId, key: `${r.folder}/${r.file}` }) : undefined
        })
      }
      return invoke<void>('horizon_content_delete', { instanceId, file })
    },
    pickShader: (instanceId: string, file: string | null) =>
      cloudSyncId(instanceId) !== null
        ? Promise.reject(cloudRefusal())
        : invoke<void>('horizon_shader_pick', { instanceId, file }),
    nativeStatus: () => invoke<HorizonNativeStatus>('horizon_native_status'),
    nativeAllow: (allow: boolean) => invoke<void>('horizon_native_allow', { allow }),
    nativePrefetch: (loaderVersion: string) => invoke<void>('horizon_native_prefetch', { loaderVersion }),
    nativeReport: (instanceId: string) =>
      cloudSyncId(instanceId) !== null
        ? Promise.resolve(null)
        : invoke<HorizonNativeReport | null>('horizon_native_report', { instanceId }),
    nativeClear: () => invoke<void>('horizon_native_clear'),
    /** Les fichiers du jeu préparés sur PC et emportés sur iPhone
     *  (`horizon/transfer.rs`) : l'export n'existe que sur ordinateur, l'état
     *  et l'import que sur iPhone. `path` : celui rendu par le sélecteur. */
    iosResourcesExport: (path: string) => invoke<number>('horizon_ios_resources_export', { path }),
    iosResourcesStatus: () => invoke<boolean>('horizon_ios_resources_status'),
    iosResourcesImport: (path: string) => invoke<void>('horizon_ios_resources_import', { path }),
    /** Télécharge et installe les fichiers du jeu depuis le serveur (iPhone),
     *  progression par l'événement `horizon_resources_progress`. */
    iosResourcesDownload: () => invoke<void>('horizon_ios_resources_download'),
  },

  /** Horizon sur téléphone, par l'API du moteur (`horizon/engine.rs`) : les
   *  réglages que le jeu lit et les fichiers que le joueur peut voir. Refusé
   *  sur ordinateur et pendant que le jeu tourne dans l'instance. */
  horizonEngine: {
    settings: (instanceId: string) =>
      invoke<HorizonEngineSettings>('horizon_engine_settings', { instanceId }),
    /** Écrit les champs non nuls et rend les réglages relus. */
    setSettings: (instanceId: string, settings: Partial<HorizonEngineSettings>) =>
      invoke<HorizonEngineSettings>('horizon_engine_settings_set', { instanceId, settings }),
    list: (instanceId: string, folder: HorizonFolder, path: string[]) =>
      invoke<HorizonFileItem[]>('horizon_files_list', { instanceId, folder, path }),
    remove: (instanceId: string, folder: HorizonFolder, path: string[]) =>
      invoke<void>('horizon_files_remove', { instanceId, folder, path }),
    rename: (instanceId: string, folder: HorizonFolder, path: string[], name: string) =>
      invoke<void>('horizon_files_rename', { instanceId, folder, path, name }),
    mkdir: (instanceId: string, folder: HorizonFolder, path: string[]) =>
      invoke<void>('horizon_files_mkdir', { instanceId, folder, path }),
    path: (instanceId: string, folder: HorizonFolder, path: string[]) =>
      invoke<string>('horizon_files_path', { instanceId, folder, path }),
    /** Ramène au premier plan l'écran du jeu déjà ouvert. */
    resume: () => invoke<void>('horizon_game_resume'),
    /** Un fichier pris par le sélecteur du système, envoyé en octets bruts.
     *  Rend le nom pris (`nom (2).zip` si le nom était déjà pris). */
    importFile: async (instanceId: string, folder: HorizonFolder, path: string[], file: File) =>
      invoke<string>('horizon_files_import', new Uint8Array(await file.arrayBuffer()), {
        headers: {
          'x-instance': encodeURIComponent(instanceId),
          'x-folder': encodeURIComponent(folder),
          'x-path': encodeURIComponent(path.join('/')),
          'x-name': encodeURIComponent(file.name),
        },
      }),
  },

  /** `options.txt` de l'instance. `read` rend une liste vide tant que le jeu
   *  n'a jamais été lancé — c'est Minecraft qui crée le fichier. `write`
   *  n'applique que les clés fournies et rend le fichier relu. */
  mcOptions: {
    read: (instanceId: string) => {
      const syncId = cloudSyncId(instanceId)
      if (syncId !== null) return cloudOptions(syncId, 'options.txt')
      return invoke<McOption[]>('mc_options_read', { instanceId })
    },
    write: (instanceId: string, changes: McOption[]) => {
      const syncId = cloudSyncId(instanceId)
      if (syncId !== null) return cloudWriteOptions(syncId, 'options.txt', changes)
      return invoke<McOption[]>('mc_options_write', { instanceId, changes })
    },
  },

  // Notes de version — la table du site (Contenu → Patch notes du
  // back-office), lue directement chez lui. `null` = aucune note publiée, ou
  // site injoignable : dans les deux cas l'interface n'affiche rien.
  patchNotes: {
    latest: () => invoke<PatchNote | null>('patch_notes_latest'),
    /** L'historique, plus récent d'abord — onglet « Notes de version ». */
    list: () => invoke<PatchNote[]>('patch_notes_list'),
  },

  // Pays d'où l'on se connecte, demandé une seule fois au premier démarrage
  // pour choisir la langue (voir `i18n/detect.ts`). `null` = question sans
  // réponse : hors ligne, ou pays que Cloudflare ne sait pas situer.
  locale: {
    detectCountry: () => invoke<string | null>('detect_country'),
    /** Langue de l'interface, donnée au Rust qui l'envoie au serveur avec
     *  les informations d'appareil : c'est celle des e-mails du compte. */
    setUiLanguage: (language: string) => invoke<void>('set_ui_language', { language }),
  },

  // Réglages du client intégré : mêmes paires clé/valeur, mais dans le
  // `.properties` que l'agent relit à chaque démarrage (voir
  // `instances/settings/agent_options.rs`). Liste vide tant que l'agent n'a
  // jamais tourné sur cette instance — l'interface affiche alors les valeurs
  // par défaut des modules.
  agentOptions: {
    read: (instanceId: string) => {
      const syncId = cloudSyncId(instanceId)
      if (syncId !== null) return cloudOptions(syncId, CLOUD_CLIENT_OPTIONS)
      return invoke<McOption[]>('agent_options_read', { instanceId })
    },
    write: (instanceId: string, changes: McOption[]) => {
      const syncId = cloudSyncId(instanceId)
      if (syncId !== null) return cloudWriteOptions(syncId, CLOUD_CLIENT_OPTIONS, changes)
      return invoke<McOption[]>('agent_options_write', { instanceId, changes })
    },
  },

  // Passe par le proxy LauncherAPI (voir Server/LauncherAPI/src/routes/curseforge.rs)
  // — la clé CurseForge n'est jamais côté client. Réponses en JSON brut (pas
  // de type strict) : la forme exacte des payloads CurseForge sera affinée
  // une fois le premier écran de recherche câblé dessus.
  curseforge: {
    search: (query: string, opts?: {
      gameVersion?: string; classId?: string; pageSize?: number; index?: number
      categoryId?: string; sortField?: string; sortOrder?: string; modLoaderType?: string
    }) =>
      invoke<unknown>('curseforge_search', {
        query,
        gameVersion: opts?.gameVersion,
        classId: opts?.classId,
        pageSize: opts?.pageSize,
        index: opts?.index,
        categoryId: opts?.categoryId,
        sortField: opts?.sortField,
        sortOrder: opts?.sortOrder,
        modLoaderType: opts?.modLoaderType,
      }),
    modDetails: (modId: number) => invoke<unknown>('curseforge_mod_details', { modId }),
    modFiles: (modId: number, gameVersion?: string) =>
      invoke<unknown>('curseforge_mod_files', { modId, gameVersion }),
    categories: () => invoke<unknown>('curseforge_categories'),
    localFingerprints: (instanceId: string) =>
      cloudSyncId(instanceId) !== null
        ? Promise.resolve([] as Array<{ name: string; fingerprint: number }>)
        : invoke<Array<{ name: string; fingerprint: number }>>('curseforge_local_fingerprints', { instanceId }),
    fingerprintMatches: (fingerprints: number[]) =>
      invoke<unknown>('curseforge_fingerprint_matches', { fingerprints }),
  },

  modpacks: {
    fetchIndex: (fileUrl: string) =>
      invoke<ModpackIndexInfo>('modpack_fetch_index', { fileUrl }),
    fetchCurseforgeIndex: (fileUrl: string) =>
      invoke<ModpackIndexInfo>('modpack_fetch_curseforge_index', { fileUrl }),
    install: (input: {
      instanceId: string
      fileUrl: string
      projectId: string
      versionId: string
      name: string
      author: string
      summary: string
      iconUrl: string | null
      versionNumber: string
      downloads: number
      dateModified: string | null
      categories: string[]
    }) => cloudSyncId(input.instanceId) !== null
      ? Promise.reject(cloudRefusal())
      : invoke<ModpackMeta>('modpack_install', { input }),
    installCurseforge: (input: {
      instanceId: string
      fileUrl: string
      modId: number
      fileId: number
      name: string
      author: string
      summary: string
      iconUrl: string | null
      versionNumber: string
      downloads: number
      dateModified: string | null
      categories: string[]
    }) => cloudSyncId(input.instanceId) !== null
      ? Promise.reject(cloudRefusal())
      : invoke<ModpackMeta>('modpack_install_curseforge', { input }),
    installFromPath: (instanceId: string, filePath: string) =>
      cloudSyncId(instanceId) !== null
        ? Promise.reject(cloudRefusal())
        : invoke<ModpackImportResult>('modpack_install_from_path', { instanceId, filePath }),
    getMeta: (instanceId: string) =>
      cloudSyncId(instanceId) !== null ? Promise.resolve(null) : invoke<ModpackMeta | null>('modpack_get_meta', { instanceId }),
    remove: (instanceId: string) =>
      cloudSyncId(instanceId) !== null ? Promise.reject(cloudRefusal()) : invoke<void>('modpack_remove', { instanceId }),
    renameFile: (instanceId: string, oldName: string, newName: string) =>
      cloudSyncId(instanceId) !== null
        ? Promise.resolve(null)
        : invoke<ModpackMeta | null>('modpack_rename_file', { instanceId, oldName, newName }),
  },

  importSource: {
    detectLaunchers: () => invoke<DetectedLauncher[]>('import_detect_launchers'),
    scanFolder: (path: string) => invoke<ScanResult>('import_scan_folder', { path }),
    checkDuplicates: (sourceModsDir: string, targetInstanceId: string) =>
      invoke<string[]>('import_check_duplicates', { sourceModsDir, targetInstanceId }),
    apply: (input: {
      sourceModsDir: string
      sourceRoot: string
      selectedFiles: string[]
      extraDirs: string[]
      mode: 'new' | 'existing'
      targetInstanceId?: string
      newInstance?: { name: string; mcVersion: string; loader: string; ramMb: number }
    }) => invoke<ImportResult>('import_apply', input),
  },
}
