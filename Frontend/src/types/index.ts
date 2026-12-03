export interface Version {
  id: string
  version_type: 'release' | 'snapshot'
  url: string
}

export interface AuthStatus {
  authenticated: boolean
  username: string | null
  uuid: string | null
}

export interface DeviceAuthResponse {
  user_code: string
  verification_uri: string
  expires_in: number
}

export interface PollResponse {
  status: 'pending' | 'success' | 'error'
  username: string | null
  error: string | null
}

export interface ProgressResponse {
  downloading: boolean
  current: number
  total: number
  message: string
  percent: number
}

export interface Mod {
  name: string
  size: number
  enabled: boolean
  sha1: string
}

/** Les deux familles de packs d'une instance.
 *  Mêmes chaînes que les `project_type` de Modrinth : la valeur sert autant à
 *  chercher qu'à ranger le fichier (voir `instances/packs.rs`). */
export type PackKind = 'resourcepack' | 'shader'

export interface PackInfo {
  name: string
  size: number
  kind: PackKind
  /** Empreinte du fichier — relie un pack à son projet Modrinth, comme pour les mods. */
  sha1: string
}

/** État du modèle de réglages partagé entre instances. */
export interface SharedOptionsStatus {
  exists: boolean
  /** Horodatage de l'enregistrement, en secondes. `null` si absent. */
  saved_at: number | null
  option_count: number
}

/** Une ligne de `options.txt`. La valeur reste une chaîne brute : le fichier
 *  n'a pas de types, c'est l'éditeur qui interprète selon la clé. */
export interface McOption {
  key: string
  value: string
}

/** `horizon` : Minecraft réécrit en Rust, 26.3 seulement (`launcher::horizon` côté Rust). */
export type Loader = 'vanilla' | 'fabric' | 'forge' | 'neoforge' | 'quilt' | 'horizon'

export interface DetectedSource {
  kind: 'multimc_prism' | 'curseforge' | 'atlauncher' | 'modrinth_app' | 'unknown'
  name: string | null
  mcVersion: string | null
  loader: string | null
}

export interface ScanResult {
  modsDir: string
  sourceRoot: string
  source: DetectedSource
  mods: Mod[]
  extraDirs: string[]
}

export interface DetectedInstance {
  path: string
  source: DetectedSource
}

export interface DetectedLauncher {
  kind: string
  displayName: string
  instances: DetectedInstance[]
}

export interface ImportResult {
  instanceId: string
  imported: Mod[]
  skipped: string[]
  extraCopied: number
  extraSkipped: number
}

export interface ImportProgressEvent {
  phase: 'mods' | 'extras'
  current: number
  total: number
  label?: string
}

export type JvmVendor = 'auto' | 'temurin' | 'openj9' | 'graal' | 'custom'

/** Comment les drapeaux tapés dans l'écran "Configuration JVM" se combinent
 * avec ceux générés par le launcher — voir `merge_jvm_args` côté Rust.
 * "append" : ils s'ajoutent et écrasent leurs homologues. "replace" : seule
 * la base obligatoire (heap + library path) est gardée. */
export type JvmArgsMode = 'append' | 'replace'

export interface Instance {
  id: string
  name: string
  mc_version: string
  loader: Loader
  ram_mb: number
  favorite: boolean
  description: string
  jvm_vendor: JvmVendor
  jvm_custom_path: string | null
  /** "auto" (défaut) ou une policy explicite — le jeu de valeurs valides dépend de `jvm_vendor`. */
  gc_policy: string
  /** Drapeaux JVM tapés à la main dans l'écran "Configuration JVM" (texte brut). */
  jvm_extra_args: string
  jvm_args_mode: JvmArgsMode
  /** Config JVM reliée (`JvmProfile.id`). Quand elle est là, elle remplace
   * intégralement les trois champs ci-dessus au lancement. */
  jvm_profile_id: string | null
  /** Icône choisie par l'utilisateur, en data URI. Vide = icône par défaut
   *  (voir `components/instances/InstanceIcon.tsx`). */
  icon: string
  /** Version du loader épinglée. Vide = la plus récente compatible, le
   *  comportement par défaut du launcher. */
  loader_version: string
  /** Le launcher impose-t-il la fenêtre de jeu ? Faux = il n'y touche pas, et
   *  les trois champs suivants n'ont aucun effet au lancement. */
  window_custom: boolean
  window_fullscreen: boolean
  window_width: number
  window_height: number
}

/**
 * L'état du Java d'une instance — voir `instances/settings/java.rs`.
 *
 * `required_major` est imposé par la version du jeu, jamais choisi.
 * `source` vaut `custom` (chemin désigné à la main), `resolved` (trouvé par le
 * launcher) ou `none`.
 */
export interface JavaStatus {
  required_major: number
  component: string
  path: string | null
  source: 'custom' | 'resolved' | 'none'
  detected_major: number | null
  ok: boolean
}

/**
 * Ce qu'emporterait une exportation des options — voir
 * `instances/settings/options_archive.rs`.
 *
 * `has_options` à faux veut dire que le jeu n'a jamais été lancé dans cette
 * instance : c'est la seule raison pour laquelle `options.txt` manque, et
 * l'écran le dit autrement qu'un « 0 fichier » qui laisserait croire à une
 * panne.
 */
export interface OptionsSummary {
  files: number
  has_options: boolean
  config_files: number
}

/**
 * Le rapport d'intégrité d'une installation Java — voir
 * `instances/settings/java.rs`.
 *
 * Trois contrôles distincts, parce qu'ils n'échouent pas pour les mêmes
 * raisons : le fichier est-il là, le dossier qui l'entoure est-il complet (une
 * extraction interrompue laisse un `java.exe` sans sa bibliothèque de machine
 * virtuelle — présent, et incapable de démarrer), et la JVM répond-elle.
 * `complete` vaut `null` quand la question n'a pas de sens, pour un `java`
 * trouvé par le `PATH`.
 */
export interface JavaReport {
  path: string
  exists: boolean
  complete: boolean | null
  major: number | null
  required_major: number
  ok: boolean
}

/**
 * Un point de contrôle de l'installation — voir `instances/health/repair.rs`.
 *
 * `status` vaut `ok`, `broken` (présent mais altéré), `missing`, ou `unknown`
 * quand la vérification elle-même n'a pas pu se faire (hors ligne, version de
 * loader résolue seulement au lancement). `unknown` n'est pas une erreur : il
 * dit qu'on ne sait pas, ce qui n'est pas la même chose que « tout va bien ».
 */
export interface HealthCheck {
  id: 'game' | 'libraries' | 'assets' | 'loader'
  status: 'ok' | 'broken' | 'missing' | 'unknown'
  broken: number
  total: number
  detail: string | null
}

/**
 * Un geste proposé pour régler un problème de compatibilité — voir
 * `minecraft::compat`. Il ne porte pas de texte : le Rust ne décide que de ce
 * qui est possible, l'interface le rédige.
 *
 * `value` est la version visée (`mc_version`), le **fichier** du mod à
 * désactiver (`disable_mod`, déjà résolu côté Rust) ou l'identifiant du mod à
 * installer (`install_mod`). Vide quand l'action n'en demande pas.
 */
export interface CompatFix {
  action: 'mc_version' | 'loader_version' | 'disable_mod' | 'install_mod' | 'ram' | 'java'
  value: string
}

/** Un problème lu dans le journal du loader. `detail` est sa ligne, intacte :
 *  jamais traduite, c'est la preuve. */
export interface CompatProblem {
  kind:
    | 'mc_mismatch'
    | 'missing_dep'
    | 'dep_version'
    | 'loader_too_old'
    | 'mod_conflict'
    | 'mixin'
    | 'java'
    | 'oom'
    | 'unknown'
  subject: string
  target: string
  expected: string
  detail: string
  fixes: CompatFix[]
}

/**
 * Le verdict d'un essai de compatibilité.
 *
 * `timeout` n'est pas un échec : le jeu était encore en train de démarrer au
 * bout du temps imparti, ce qui ne dit rien de sa compatibilité. `error` non
 * plus : le launcher n'a pas pu préparer le lancement (réseau, Java, loader),
 * et `message` dit quoi.
 */
export interface CompatResult {
  status: 'ok' | 'failed' | 'timeout' | 'cancelled' | 'error'
  message: string | null
  problems: CompatProblem[]
  /** Ce que le loader propose lui-même, recopié tel quel. */
  suggestions: string[]
  log: string
  duration_ms: number
}

/**
 * Une version de loader proposée au choix.
 *
 * `recommended` est la seule réponse utile à « laquelle prendre » : c'est
 * celle que le loader lui-même désigne, et celle que le launcher installerait
 * sans épinglage. `stable` distingue une version publiée d'une pré-version —
 * chez Quilt et NeoForge, les pré-versions sont la majorité de la liste.
 */
export interface LoaderVersion {
  version: string
  stable: boolean
  recommended: boolean
}

/** Les trois sujets indépendants d'une config JVM. Ils sont édités séparément
 * parce qu'on change de ramasse-miettes sans toucher au compilateur — mélangés
 * dans une seule liste, impossible de dire quelle moitié d'un test a bougé. */
export type JvmFlagCategory = 'jvm' | 'gc' | 'jit'

/** Une configuration JVM réutilisable, reliable à plusieurs instances. */
export interface JvmProfile {
  id: string
  name: string
  /** `null` = garder la RAM choisie sur l'instance. */
  ram_mb: number | null
  jvm_vendor: JvmVendor
  jvm_custom_path: string | null
  gc_policy: string
  args_mode: JvmArgsMode
  args_jvm: string
  args_gc: string
  args_jit: string
  /** Jeu de drapeaux dont chaque catégorie est issue, en JSON
   * (`{"gc":"gc-brucethemoose"}`). Sert à rappeler d'où part la config et à
   * montrer les écarts introduits depuis — jamais interprété au lancement. */
  base_presets: string
}

/** Le bloc JVM d'une instance tel qu'édité dans l'UI. Regroupé en un objet
 * plutôt qu'en paramètres positionnels : `instance_create`/`instance_update`
 * en portaient déjà trois à la suite, et cinq `undefined` alignés dans un
 * appel finissent toujours par se décaler. */
export interface JvmFormValues {
  vendor: JvmVendor
  /** Chemin vers java.exe — vide/absent = résolution automatique. */
  customPath?: string
  gcPolicy: string
  extraArgs: string
  argsMode: JvmArgsMode
}

export interface JvmConfigPreview {
  java_path: string
  java_major: number
  jvm_args: string[]
}

export interface ModpackMeta {
  project_id: string
  version_id: string
  name: string
  author: string
  summary: string
  icon_url: string | null
  version_number: string
  downloads: number
  date_modified: string | null
  categories: string[]
  mod_files: string[]
}

/// Résultat d'un import de pack local (`modpack_install_from_path`) — la structure
/// du zip est détectée automatiquement côté backend (Modrinth/CurseForge reconnus
/// vs pack "générique" sans métadonnées exploitables, voir modpack.rs).
export type ModpackImportResult =
  | { kind: 'structured'; meta: ModpackMeta }
  | { kind: 'generic'; imported: number; failed: number }

// ── Partage d'instance (`instances/share/`) ─────────────────────
// Rien n'est hébergé : un `.mrpack` qui référence ce qui est sur Modrinth ou
// CurseForge et embarque le reste, ou un lien `yuyuframe://instance/…` quand
// tout est sur Modrinth.

export type ShareGroup = 'mods' | 'resourcepacks' | 'shaderpacks' | 'settings' | 'servers' | 'saves' | 'other'
/** D'où le destinataire récupère l'élément — `embedded` : copié dans le pack. */
export type ShareOrigin = 'modrinth' | 'curseforge' | 'embedded'

export interface ShareItem {
  /** Chemin relatif à l'instance — aussi l'identifiant de la sélection. */
  path: string
  group: ShareGroup
  size: number
  files: number
  source: ShareOrigin
  /** Coché par défaut. */
  selected: boolean
}

/** Configuration Java qui voyage avec l'instance — déjà passée par la liste
 *  blanche des arguments (rien qui lance une commande ou touche un fichier). */
export interface JvmShare {
  ramMb: number
  /** auto | temurin | openj9 | graal — jamais un chemin de Java personnalisé. */
  vendor: string
  gcPolicy: string
  argsMode: 'append' | 'replace'
  args: string[]
}

export interface ShareScan {
  name: string
  mcVersion: string
  loader: string
  items: ShareItem[]
  /** Modrinth injoignable : ce qu'il aurait reconnu est compté comme embarqué. */
  lookupFailed: boolean
  jvm: JvmShare
  /** Arguments qui ne partiront pas (filtre de sécurité). */
  jvmRejected: string[]
  /** Nom de la config JVM reliée, si l'instance en a une. */
  jvmProfile: string | null
  /** Options du client intégré qui partiraient (0 : instance jamais lancée). */
  clientOptions: number
}

/** Ce qu'on a collé d'un lien de partage (`share_link_status`). */
export interface ShareLinkStatus {
  kind: string
  /** 1 pour un lien d'un seul tenant. */
  total: number
  received: number[]
  complete: boolean
}

export interface ShareExport {
  linked: number
  embedded: number
  size: number
}

export type ShareSource = { kind: 'file'; path: string } | { kind: 'link'; link: string }

export interface SharePreviewFile {
  path: string
  size: number
  /** modrinth | curseforge | github | gitlab ; vide pour un fichier embarqué. */
  source: string
}

export interface SharePreview {
  name: string
  summary: string
  mcVersion: string
  loader: string
  loaderVersion: string
  downloads: SharePreviewFile[]
  embedded: SharePreviewFile[]
  /** Fichiers écartés : chemin dangereux, adresse hors plateformes, version introuvable. */
  rejected: string[]
  /** Configuration Java jointe, déjà filtrée — `null` si le pack n'en a pas. */
  jvm: JvmShare | null
  /** Arguments JVM du pack écartés par le filtre de sécurité. */
  jvmRejected: string[]
  /** Réglages d'`options.txt` reçus par lien. */
  options: number
  /** Options du client intégré reçues. */
  client: number
  /** Noms des serveurs reçus par lien. */
  servers: string[]
}

/** Contenu d'un lien d'options, ou ce qui en a été appliqué : nombre de
 *  réglages de chaque côté, `null` quand il n'y en a pas. */
export interface OptionsLinkInfo {
  /** `options.txt` du jeu. */
  game: number | null
  /** Options du client intégré YuyuFrame. */
  client: number | null
}

export interface ShareImport {
  instance: Instance
  failed: string[]
}

/// Aperçu d'un pack avant install (ModpackDetailModal) — version MC, loader,
/// et noms des mods référencés. Résolu depuis le fichier du pack lui-même
/// (`modpack_fetch_index`/`modpack_fetch_curseforge_index`), pas depuis les
/// métadonnées de recherche (qui ne contiennent ni l'un ni l'autre).
export interface ModpackIndexInfo {
  mc_version: string | null
  loader: string
  /** Version du loader exigée par le pack (absente pour vanilla et CurseForge). */
  loader_version?: string
  mods: string[]
}

export interface Account {
  username: string
  uuid: string
  is_offline: boolean
}

/** Un mod, un pack ou un shader de l'instance synchronisée : le serveur n'en
 *  stocke jamais le contenu, seulement de quoi le retélécharger (ou son nom,
 *  quand personne ne le connaît). */
export interface ReferencedMod {
  folder: 'mods' | 'resourcepacks' | 'shaderpacks' | 'horizon-mods' | 'horizon-native-mods'
  file: string
  project_id: string
  size: number
  enabled: boolean
  source: 'modrinth' | 'curseforge' | 'horizon' | 'unknown'
  /** Se retélécharge seul. Faux : à remettre à la main. */
  automatic: boolean
  /** Où le télécharger à la main. */
  page_url: string | null
  /** Empreinte du fichier (vide pour un pack en dossier). Absente des
   *  launchers d'avant le 2026-12-03. */
  sha1?: string
  /** Version du registre d'Horizon (vide ailleurs). Même absence. */
  version?: string
}

/** Un fichier de config stocké (`chunks` toujours vide, gardé pour la forme). */
export interface SyncFile {
  path: string
  size: number
  chunks: string[]
}

/** Ce qu'une synchronisation a fait. */
export interface SyncOutcome {
  instance: SyncInstance | null
  /** `dossier/fichier` encore absents de cet appareil : à remettre à la main. */
  missing: string[]
  /** Fichiers de config trop gros pour partir. */
  skipped: { path: string; size: number }[]
}

/** Pourquoi une instance n'a pas pu se synchroniser (`sync_overview`). */
export interface SyncIssue {
  kind: 'quota' | 'too_big' | 'offline' | 'other'
  message: string
}

/** Où en est une instance de cet appareil. */
export interface InstanceSyncStatus {
  instance_id: string
  sync_id: number | null
  /** Secondes Unix, 0 = jamais synchronisée ici. */
  synced_at: number
  missing: number
  syncing: boolean
  issue: SyncIssue | null
}

export interface SyncOverview {
  /** Interrupteur de la synchronisation automatique. */
  auto: boolean
  /** Passe sur toutes les instances en cours. */
  sweeping: boolean
  instances: InstanceSyncStatus[]
}

/** Un appareil qui synchronise des instances du compte (`/sync/devices`). */
export interface SyncDevice {
  device_name: string | null
  os: string | null
  /** Cet appareil-ci. */
  current: boolean
  instances: number
}

/** La dernière version synchronisée du profil du compte (`sync_profile_view`). */
export interface ProfileView {
  synced: boolean
  /** Poids du bloc compressé sur le serveur. */
  bytes: number
  revision: number
  /** `[réglage, valeur]` tels qu'ils voyagent. */
  settings: [string, string][]
  offline: { uuid: string; name: string; skin_url: string; variant: string }[]
  skins: { uuid: string; url: string; variant: string }[]
}

/** Place occupée sur le compte. */
export interface SyncUsage {
  used_bytes: number
  max_bytes: number
  instances: number
  max_instances: number
}

/** Les réglages d'une instance synchronisée, lus sur le serveur. */
export interface RemoteSettings {
  revision: number
  files: { path: string; entries: [string, string][] }[]
}

export interface SyncManifest {
  revision: number
  files: SyncFile[]
}

/** Un fichier qui diffère entre le PC et le serveur. */
export interface SyncDiffEntry {
  path: string
  kind: 'added' | 'modified' | 'removed'
  size: number
}

/** Ce qui changerait si on envoyait maintenant. */
export interface SyncDiff {
  revision: number
  entries: SyncDiffEntry[]
  unchanged: number
  /** Taille de la config compressée qui partirait. */
  upload_bytes: number
  local_files: number
  local_bytes: number
}

/** Forme de référence : `SyncInstance` de `LauncherAPI/src/routes/sync.rs`. */
export interface SyncInstance {
  id: number
  instance_name: string
  mc_version: string
  loader: string
  ram_mb: number
  /** Augmente à chaque envoi validé : c'est elle qui détecte un conflit. */
  revision: number
  /** Taille de la config compressée : ce qui compte dans la place du compte. */
  total_bytes: number
  /** Fichiers de config + mods, packs et shaders. */
  file_count: number
  /** Éléments à retélécharger à la main. */
  missing_count: number
  /** ISO 8601. */
  updated_at: string
  /** Systèmes des appareils qui la synchronisent (`windows`, `android`…). */
  platforms?: string[]
}

export interface SaveInfo {
  name: string
  updated_at: number
  size_bytes: number
}

export interface SyncProgress {
  phase: 'resolving_mods' | 'compressing' | 'uploading' | 'downloading' | 'installing_mods' | 'done'
  percent: number
  label: string
}

export interface ModInstallProgress {
  filename: string
  downloaded: number
  total: number
}

export interface ModpackInstallProgress {
  current: number
  total: number
  label: string
}

// Les statistiques de jeu vivent dans `types/stats.ts` depuis la refonte du
// 2026-09-21 : elles ont assez de formes (périodes, filtres, répartitions,
// sessions en cours) pour mériter leur propre fichier.
export type {
  DayStat,
  InstanceStat,
  InstanceRef,
  SessionEntry,
  StatBucket,
  StatsData,
  StatsQuery,
  StatsTotals,
} from './stats'

export interface SystemMemoryInfo {
  total_mb: number
  available_mb: number
  suggested_mb: number
}
