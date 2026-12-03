/**
 * Aperçu navigateur : ouvrir l'interface dans Chrome, sans Tauri.
 *
 * Sert à regarder les écrans à n'importe quelle taille avec le mode appareil
 * de l'inspecteur de Chrome, que WebView2 n'a pas. `npm run dev` (ou
 * `cargo tauri dev`, qui le lance), puis http://localhost:5173 dans Chrome.
 *
 * Chargé par `main.tsx` seulement en développement ET hors de Tauri, par un
 * `import()` placé dans une branche `import.meta.env.DEV` : en release la
 * branche disparaît à la compilation, et ce fichier avec elle.
 *
 * Ce ne sont pas les données du launcher : il n'y a pas de Rust derrière.
 * Chaque commande reçoit une réponse inventée — réaliste pour celles du
 * démarrage et de l'accueil, vide (liste vide ou `null`) pour les autres. Une
 * commande qui n'a pas de réponse écrite est signalée une fois dans la
 * console : c'est la liste de ce qu'il reste à remplir quand un écran en a
 * besoin. Les amis, le compétitif et les missions ont déjà leurs données de
 * démonstration (`useDemo`, atelier Ctrl+Maj+M).
 */
import { mockIPC, mockWindows } from '@tauri-apps/api/mocks'
import { emit } from '@tauri-apps/api/event'
import { useStore } from '@/stores/useStore'
import { YUYU_AUTH_VERSION } from '@/config/authVersion'
import type { AuthStatus, Instance, Mod, SystemMemoryInfo } from '@/types'
import type { HorizonKind, HorizonProject } from '@/types/horizon'
import type { AgentStatus, FleetConfig, McAccountInfo, SavedServer, ServerPingInfo, YuyuStatusResp } from '@/api/client'

const PLAYER_UUID = '0f6c1c3a-6a5e-4d2b-9b1a-3c7e2f8d4a10'

function instance(id: string, name: string, mc_version: string, loader: Instance['loader'], favorite = false): Instance {
  return {
    id,
    name,
    mc_version,
    loader,
    ram_mb: 4096,
    favorite,
    description: '',
    jvm_vendor: 'auto',
    jvm_custom_path: null,
    gc_policy: 'auto',
    jvm_extra_args: '',
    jvm_args_mode: 'append',
    jvm_profile_id: null,
    icon: '',
    loader_version: '',
    window_custom: false,
    window_fullscreen: false,
    window_width: 854,
    window_height: 480,
  }
}

const INSTANCES: Instance[] = [
  instance('preview-horizon', 'Survie Horizon', '26.3', 'horizon', true),
  instance('preview-fabric', 'Fabric 1.21.11', '1.21.11', 'fabric'),
  instance('preview-pvp', 'PvP 1.8.9', '1.8.9', 'vanilla'),
]

const ACCOUNTS: McAccountInfo[] = [
  { mc_username: 'Steve', mc_uuid: PLAYER_UUID, is_active: true, is_offline: false },
  { mc_username: 'Alex_Offline', mc_uuid: '6ab43178-89fd-4905-9d2b-8c4a7e1f2b33', is_active: false, is_offline: true },
]

const SERVERS: SavedServer[] = [
  { name: 'Hypixel', ip: 'mc.hypixel.net' },
  { name: 'Serveur des copains', ip: 'play.exemple.fr' },
]

const FLEET: FleetConfig = {
  min_launcher_version: null,
  min_version_message: null,
  update_required: false,
  launcher_blocked: null,
  blocked_agent_versions: [],
  flags: [],
  announcements: [],
}

/** Réponses écrites à la main, par nom de commande. */
const ANSWERS: Record<string, unknown> = {
  auth_status: { authenticated: true, username: 'Steve', uuid: PLAYER_UUID } satisfies AuthStatus,
  mc_list_accounts: ACCOUNTS,
  instance_list: INSTANCES,
  instance_id_migrations: [],
  running_instances: [],
  list_saved_servers: SERVERS,
  // Quelques mods, pour voir la liste de l'écran des mods remplie.
  mods_list: [
    { name: 'sodium-fabric-0.6.5+mc1.21.1.jar', size: 1_245_000, enabled: true, sha1: 'preview-sodium' },
    { name: 'lithium-fabric-0.14.3.jar', size: 712_000, enabled: true, sha1: 'preview-lithium' },
    { name: 'iris-fabric-1.8.1+mc1.21.1.jar', size: 2_310_000, enabled: false, sha1: 'preview-iris' },
  ] satisfies Mod[],
  mods_check_conflicts: [],
  curseforge_local_fingerprints: [],
  // Support : deux demandes, une conversation, un rapport de plantage local,
  // deux notes de version.
  support_categories: [
    { code: 'technical', label: 'Technique', description: '' },
    { code: 'bug', label: 'Bug', description: '' },
    { code: 'account', label: 'Compte', description: '' },
    { code: 'billing', label: 'Paiement', description: '' },
    { code: 'other', label: 'Autre', description: '' },
  ],
  support_list: [
    { id: 't1', public_id: 'YF-4F2A', subject: 'Le jeu se ferme au lancement', category: 'technical', status: 'answered', created_at: '2026-11-03T10:00:00Z', updated_at: '2026-11-04T09:00:00Z', has_unread: true },
    { id: 't2', public_id: 'YF-19C0', subject: 'Question sur la synchronisation', category: 'other', status: 'closed', created_at: '2026-10-20T10:00:00Z', updated_at: '2026-10-21T09:00:00Z', has_unread: false },
  ],
  support_get: {
    id: 't1', public_id: 'YF-4F2A', subject: 'Le jeu se ferme au lancement', category: 'technical', status: 'answered',
    created_at: '2026-11-03T10:00:00Z', updated_at: '2026-11-04T09:00:00Z', has_unread: false,
    messages: [
      { id: 'm1', author_kind: 'user', author_name: 'Steve', body: 'Bonjour, depuis la mise à jour mon instance Fabric se ferme dès le lancement.', created_at: '2026-11-03T10:00:00Z' },
      { id: 'm2', author_kind: 'staff', author_name: 'Équipe', body: 'Bonjour ! Peux-tu envoyer le rapport de plantage depuis l’onglet Plantages ? On regarde ça tout de suite.', created_at: '2026-11-04T09:00:00Z' },
    ],
  },
  crash_list: [
    { id: 'c1', instance_id: 'preview-fabric', instance_name: 'Fabric 1.21.11', title: 'java.lang.NoSuchMethodError: sodium', kind: 'exit', signature: 'abc', mc_version: '1.21.11', loader: 'fabric', occurred_at: '2026-11-04T08:30:00Z', sent_id: null, sent_public_id: null, mods_count: 3 },
  ],
  crash_remote_list: [],
  crash_get: {
    id: 'c1', instance_id: 'preview-fabric', instance_name: 'Fabric 1.21.11', title: 'java.lang.NoSuchMethodError: sodium', kind: 'exit', signature: 'abc',
    mc_version: '1.21.11', loader: 'fabric', occurred_at: '2026-11-04T08:30:00Z', sent_id: null, sent_public_id: null, mods_count: 3,
    exit_code: 1, launcher_version: '0.1.5', os: 'Android', os_version: '15', arch: 'aarch64', cpu: 'Snapdragon 8 Gen 3', gpu: 'Adreno 750',
    ram_total_mb: 12288, java_version: '21.0.4', java_path: null, ram_alloc_mb: 4096, jvm_args: ['-Xmx4G', '-XX:+UseG1GC'],
    mods: [{ name: 'sodium.jar', enabled: true, size: 1 }, { name: 'iris.jar', enabled: false, size: 1 }], uptime_ms: 8200,
    stack_trace: 'java.lang.NoSuchMethodError: sodium\n\tat net.minecraft.client.Main.main(Main.java:1)', log_tail: '[main/INFO] Loading Minecraft…', sent_at: null,
  },
  patch_notes_list: [
    { id: 'p2', version: '0.1.5', title: 'Le launcher arrive sur téléphone', body: '## Nouveautés\n- Une interface pensée pour le doigt\n- Un menu latéral\n\nMerci à tous pour vos retours !', published_at: '2026-11-05T10:00:00Z' },
    { id: 'p1', version: '0.1.4', title: 'Connexion renforcée', body: 'Double authentification pour tous les comptes.', published_at: '2026-10-04T10:00:00Z' },
  ],
  // Connexion Microsoft : un code factice, et une attente qui ne finit jamais.
  auth_start_device: { user_code: 'AB12CD34', verification_uri: 'https://www.microsoft.com/link' },
  auth_poll: { status: 'pending' },
  // Quelques réglages, pour voir l'écran Options rempli (vue lisible et avancée).
  mc_options_read: [
    { key: 'renderDistance', value: '12' },
    { key: 'simulationDistance', value: '10' },
    { key: 'fov', value: '70' },
    { key: 'maxFps', value: '120' },
    { key: 'graphicsMode', value: '1' },
    { key: 'particles', value: '0' },
    { key: 'enableVsync', value: 'true' },
    { key: 'fullscreen', value: 'false' },
    { key: 'gamma', value: '0.5' },
    { key: 'soundCategory_master', value: '1.0' },
    { key: 'soundCategory_music', value: '0.4' },
    { key: 'soundCategory_ambient', value: '1.0' },
    { key: 'lang', value: 'fr_fr' },
    { key: 'autoJump', value: 'false' },
    { key: 'toggleCrouch', value: 'false' },
    { key: 'guiScale', value: '0' },
    { key: 'key_key.forward', value: 'key.keyboard.z' },
    { key: 'key_key.left', value: 'key.keyboard.q' },
    { key: 'mouseSensitivity', value: '0.5' },
  ],
  agent_options_read: [
    { key: 'ui-settings.setting.themeMode', value: '0' },
    { key: 'zoom.setting.level', value: '4' },
  ],
  // Résultats de recherche des packs (et des mods) : trois projets factices.
  mods_search_advanced: {
    hits: [
      { project_id: 'p-faithful', slug: 'faithful-32x', title: 'Faithful 32x', description: 'La texture vanilla, deux fois plus fine.', icon_url: null, downloads: 1_200_000, follows: 8000, categories: ['32x'], author: 'Faithful' },
      { project_id: 'p-bsl', slug: 'bsl-shaders', title: 'BSL Shaders', description: 'Lumière douce, eau réaliste, ombres nettes.', icon_url: null, downloads: 900_000, follows: 6000, categories: ['iris'], author: 'capttatsu' },
      { project_id: 'p-fresh', slug: 'fresh-animations', title: 'Fresh Animations', description: 'Des créatures qui bougent enfin comme des créatures.', icon_url: null, downloads: 700_000, follows: 5000, categories: ['themed'], author: 'FreshLX' },
    ],
    total_hits: 3,
  },
  launcher_agent_status: { available: true, block: null, min_java: 21 } satisfies AgentStatus,
  system_memory_info: { total_mb: 16384, available_mb: 9216, suggested_mb: 4096 } satisfies SystemMemoryInfo,
  fleet_config: FLEET,
  fleet_refresh: FLEET,
  ping_server: {
    motd: 'Un serveur Minecraft',
    players_online: 128,
    players_max: 500,
    version_name: '26.3',
    favicon: null,
    latency_ms: 42,
    motd_spans: [],
  } satisfies ServerPingInfo,
  yuyu_ping: true,
  yuyu_status: { has_account: true, password_reset_required: false } satisfies YuyuStatusResp,
  presence_get_visible: true,
  analytics_get_disabled: false,
  patch_notes_latest: null,
  take_pending_deep_link: null,
  take_pending_events: [],
  detect_country: null,
  // Plugins de Tauri : pas de mise à jour, version fictive.
  // Lien de paramètres lu : celui des paramètres optimisés, décodé une fois
  // par le Rust (il n'y a pas de décodeur dans l'aperçu).
  share_link_read: 'defaultRam=6144\ncustomRamMb=none\ndefaultJvmVendor=auto\ndefaultGcPolicy=auto\ncloseOnLaunch=true\nallowBackground=true\nshowConsole=false\navoidBetaDependencies=true\nsyncGameSettings=true\ninstanceSyncMode=disk_wins\nshowHomeServers=true\nconfirmServerLaunch=false\nanalytics=true',
  'plugin:updater|check': null,
  'plugin:app|version': '0.0.0-apercu',
}

/** Les commandes qui rendent une liste : une liste vide plutôt que `null`,
 *  sur laquelle un `.map` planterait. */
const LIST_LIKE = /(^list_|_list$|_list_|_history$|^servers_all$|_categories$|^loader_(availability|game_versions|versions)$|^list_versions$)/

const reported = new Set<string>()

/** Catalogue de serveurs de l'aperçu : quelques fiches, sans image (pas de réseau). */
const DEMO_CATALOG = Array.from({ length: 8 }, (_, i) => ({
  id: `preview-srv-${i}`, slug: `serveur-${i}`, name: ['Mineland', 'Crystal PvP', 'Skyblock Reborn', 'Cobblemon World'][i % 4] + (i > 3 ? ` ${i}` : ''),
  summary: 'Un serveur communautaire avec des modes PvP, de la survie et des mini-jeux tous les soirs.',
  author: 'Équipe', icon_url: null, banner_url: null, color: ['#4b3fcf', '#16a34a', '#ea580c', '#0ea5e9'][i % 4],
  categories: ['pvp', 'survival-mode', 'minigames'], address: `play.serveur${i}.net`, region: 'europe', languages: ['fr', 'en'],
  game_versions: ['1.21.11', '1.21.4', '1.20.1'], recommended_version: '1.21.11',
  content: i % 4 === 3 ? { kind: 'modpack' as const, project_id: 'p', version_id: 'v', name: 'Cobblemon Pack', icon_url: null } : { kind: 'vanilla' as const },
  ping: { players_online: 1200 - i * 90, players_max: 5000, version_name: '1.21.11', at: null }, plays_2w: 34000 - i * 2000, follows: 1200,
}))

/** Configurations JVM de l'aperçu : une vide, une remplie. */
const JVM_BLANK = {
  id: '', name: '', ram_mb: null as number | null, jvm_vendor: 'auto', jvm_custom_path: null as string | null, gc_policy: 'auto',
  args_mode: 'append', args_jvm: '', args_gc: '', args_jit: '', base_presets: '',
}
let jvmProfiles = [
  { ...JVM_BLANK, id: 'preview-jvm-1', name: 'Shenandoah + JIT débridé', gc_policy: 'shenandoah', args_gc: '-XX:+UseShenandoahGC\n-XX:ShenandoahGCMode=generational', args_jit: '-XX:ReservedCodeCacheSize=400M\n-XX:MaxNodeLimit=240000' },
  { ...JVM_BLANK, id: 'preview-jvm-2', name: 'G1 classique', ram_mb: 6144, gc_policy: 'g1', args_jvm: '-XX:+AlwaysPreTouch' },
]

/** Statistiques de jeu de l'aperçu : trois mois de parties tirées au hasard, mais toujours les mêmes. */
function demoStats() {
  const day = 86_400
  const now = Math.floor(Date.now() / 1000)
  const start = now - 90 * day
  let seed = 7
  const rand = () => ((seed = (seed * 16807) % 2147483647) / 2147483647)
  const daily = Array.from({ length: 91 }, (_, i) => {
    const d = new Date((start + i * day) * 1000)
    const secs = rand() < 0.45 ? 0 : Math.round(rand() * 4 * 3600)
    return { date: d.toISOString().slice(0, 10), secs, sessions: secs ? 1 + Math.floor(rand() * 3) : 0 }
  })
  const total = daily.reduce((s, d) => s + d.secs, 0)
  const sessions = daily.reduce((s, d) => s + d.sessions, 0)
  const instances = [
    { instance_id: 'preview-fabric', instance_name: 'Fabric 1.21.11', mc_version: '1.21.11', loader: 'fabric', share: 0.55, crashed: 2 },
    { instance_id: 'preview-pvp', instance_name: 'PvP 1.8.9', mc_version: '1.8.9', loader: 'vanilla', share: 0.3, crashed: 0 },
    { instance_id: 'preview-horizon', instance_name: 'Horizon 26.3', mc_version: '26.3', loader: 'horizon', share: 0.15, crashed: 1 },
  ]
  const recent = Array.from({ length: 16 }, (_, i) => {
    const inst = instances[i % 3]
    return {
      id: i, instance_id: inst.instance_id, instance_name: inst.instance_name, mc_version: inst.mc_version, loader: inst.loader,
      started_at: now - i * 0.7 * day - 3600, duration_secs: 600 + Math.round(rand() * 7200), crashed: i === 3, crash_report_id: null,
      running: false, recovered: i === 5,
    }
  })
  return {
    from: start, to: now,
    totals: { secs: total, sessions, crashed: 3, avg_secs: Math.round(total / sessions), longest_secs: 4 * 3600, active_days: daily.filter((d) => d.secs).length, current_streak: 3, longest_streak: 9, best_day: null },
    daily,
    hourly: Array.from({ length: 24 }, (_, h) => (h >= 14 && h <= 23 ? Math.round(rand() * 20 * 3600) : h < 2 ? 3600 : 0)),
    per_instance: instances.map((i) => ({ ...i, sessions: Math.round(sessions * i.share), total_secs: Math.round(total * i.share), last_played_at: now - 3600, avg_secs: 2400 })),
    per_loader: instances.map((i) => ({ key: i.loader, secs: Math.round(total * i.share), sessions: 1 })),
    per_version: instances.map((i) => ({ key: i.mc_version, secs: Math.round(total * i.share), sessions: 1 })),
    recent,
    running: [],
    known_instances: instances.map((i) => ({ id: i.instance_id, name: i.instance_name })),
    known_loaders: instances.map((i) => i.loader),
    known_versions: instances.map((i) => i.mc_version),
    first_session_at: start,
  }
}

// ── Synchronisation ─────────────────────────────────────────────────────────
// Le cloud de l'aperçu : les trois instances de ce PC, une instance d'un autre
// PC et une du téléphone (ni l'une ni l'autre ici), et un profil rempli.
// Le compte est abonné ; l'atelier (Ctrl+Maj+M → Plan affiché) montre le reste.

const DAY = 86_400
const nowSecs = () => Math.floor(Date.now() / 1000)

const SYNC_CLOUD = [
  { id: 101, instance_name: 'Survie Horizon', mc_version: '26.3', loader: 'horizon', ram_mb: 4096, revision: 14, total_bytes: 38_400, file_count: 41, missing_count: 0, platforms: ['windows', 'android'] },
  { id: 102, instance_name: 'Fabric 1.21.11', mc_version: '1.21.11', loader: 'fabric', ram_mb: 6144, revision: 7, total_bytes: 112_900, file_count: 186, missing_count: 2, platforms: ['windows'] },
  { id: 103, instance_name: 'PvP 1.8.9', mc_version: '1.8.9', loader: 'vanilla', ram_mb: 3072, revision: 3, total_bytes: 9_800, file_count: 6, missing_count: 0, platforms: ['windows'] },
  { id: 104, instance_name: 'Modpack du salon', mc_version: '1.20.1', loader: 'forge', ram_mb: 8192, revision: 21, total_bytes: 164_200, file_count: 312, missing_count: 5, platforms: ['windows'] },
  { id: 105, instance_name: 'Survie téléphone', mc_version: '26.3', loader: 'horizon', ram_mb: 2048, revision: 4, total_bytes: 12_300, file_count: 18, missing_count: 0, platforms: ['android'] },
  // Absentes de cet appareil, pour voir ce que chaque côté en propose
  // (`lib/syncShared.ts`) : une instance Java d'un PC (installable sur PC,
  // réglable seulement depuis le téléphone), une Horizon d'un PC (même chose
  // sur téléphone), une Horizon de téléphone (réglable seulement depuis le PC).
  { id: 106, instance_name: 'Survie entre amis', mc_version: '1.21.4', loader: 'fabric', ram_mb: 6144, revision: 42, total_bytes: 38_400, file_count: 61, missing_count: 1, platforms: ['windows'] },
  { id: 107, instance_name: 'Horizon PC fixe', mc_version: '26.3', loader: 'horizon', ram_mb: 4096, revision: 3, total_bytes: 12_800, file_count: 14, missing_count: 0, platforms: ['windows'] },
  { id: 108, instance_name: 'Horizon dans le bus', mc_version: '26.3', loader: 'horizon', ram_mb: 2048, revision: 9, total_bytes: 9_100, file_count: 11, missing_count: 0, platforms: ['android'] },
].map((s, i) => ({ ...s, updated_at: new Date(Date.now() - i * 5 * 3600_000).toISOString() }))

let syncAuto = true

function syncOverview() {
  return {
    auto: syncAuto,
    sweeping: false,
    instances: [
      { instance_id: 'preview-horizon', sync_id: 101, synced_at: nowSecs() - 600, missing: 0, syncing: false, issue: null },
      { instance_id: 'preview-fabric', sync_id: 102, synced_at: nowSecs() - DAY, missing: 2, syncing: false, issue: null },
      { instance_id: 'preview-pvp', sync_id: 103, synced_at: nowSecs() - 3 * DAY, missing: 0, syncing: false, issue: { kind: 'offline', message: 'Serveur injoignable' } },
    ],
  }
}

const SYNC_DEVICES = [
  { device_name: 'PC du bureau', os: 'windows', current: true, instances: 3 },
  { device_name: 'Portable', os: 'windows', current: false, instances: 1 },
  { device_name: 'Pixel 8', os: 'android', current: false, instances: 2 },
]

const SYNC_PROFILE = {
  synced: true,
  bytes: 2_140,
  revision: 9,
  settings: [
    ['accentColor', 'violet'], ['appearanceTheme', 'night'], ['uiScale', '100'], ['reduceMotion', 'false'],
    ['closeOnLaunch', 'false'], ['allowBackground', 'true'], ['osNotifications', 'true'], ['defaultRam', '4096'],
  ],
  offline: [
    { uuid: '6ab43178-89fd-4905-9d2b-8c4a7e1f2b33', name: 'Alex_Offline', skin_url: 'https://mc-heads.net/skin/jeb_', variant: 'classic' },
    { uuid: '1f2e3d4c-5b6a-3978-8a9b-0c1d2e3f4a5b', name: 'SucreNormal', skin_url: '', variant: 'classic' },
  ],
  skins: ['jeb_', 'Dinnerbone', 'Grumm', 'Technoblade', 'Dream', 'Herobrine', 'Steve', 'Alex'].map((name, i) => ({
    uuid: i % 2 ? '1f2e3d4c-5b6a-3978-8a9b-0c1d2e3f4a5b' : '6ab43178-89fd-4905-9d2b-8c4a7e1f2b33',
    url: `https://mc-heads.net/skin/${name}`,
    variant: i % 3 ? 'classic' : 'slim',
  })),
}

const SYNC_FILES = [
  'options.txt', 'servers.dat', 'optionsof.txt', 'config/sodium-options.json', 'config/iris.properties',
  'config/xaero/minimap.txt', 'config/xaero/worldmap.txt', 'config/modmenu.json', 'config/jei/jei-client.ini',
  'config/fabric/indigo-renderer.properties', 'yuyuframe/agent.properties',
].map((path, i) => ({ path, size: 180 + ((i * 7919) % 6400), chunks: [] as string[] }))

const SYNC_MODS = [
  { folder: 'mods', file: 'sodium-fabric-0.6.5+mc1.21.1.jar', project_id: 'AANobbMI', size: 1_245_000, enabled: true, source: 'modrinth', automatic: true, page_url: null },
  { folder: 'mods', file: 'lithium-fabric-0.14.3.jar', project_id: 'gvQqBUqZ', size: 712_000, enabled: true, source: 'modrinth', automatic: true, page_url: null },
  { folder: 'mods', file: 'iris-fabric-1.8.1+mc1.21.1.jar', project_id: 'YL57xq9U', size: 2_310_000, enabled: false, source: 'modrinth', automatic: true, page_url: null },
  { folder: 'mods', file: 'jei-1.21.1-fabric-19.8.2.jar', project_id: '238222', size: 1_480_000, enabled: true, source: 'curseforge', automatic: true, page_url: null },
  { folder: 'mods', file: 'mon-mod-perso.jar', project_id: '', size: 84_000, enabled: true, source: 'unknown', automatic: false, page_url: null },
  { folder: 'resourcepacks', file: 'Faithful 32x - 1.21.zip', project_id: 'faithful-32x', size: 8_600_000, enabled: true, source: 'modrinth', automatic: true, page_url: null },
  { folder: 'shaderpacks', file: 'BSL_v8.2.09.zip', project_id: 'Q1vvjJYV', size: 412_000, enabled: true, source: 'modrinth', automatic: true, page_url: null },
  { folder: 'shaderpacks', file: 'shader-maison.zip', project_id: '', size: 230_000, enabled: true, source: 'unknown', automatic: false, page_url: 'https://exemple.fr/shader' },
]

const HORIZON_SYNC_MODS = [
  { folder: 'horizon-mods', file: 'appleskin.hmod', project_id: 'appleskin', size: 52_000, enabled: true, source: 'horizon', automatic: true, page_url: null, version: '1.2.0' },
  { folder: 'horizon-mods', file: 'minimap.hmod', project_id: 'minimap', size: 310_000, enabled: true, source: 'horizon', automatic: true, page_url: null, version: '1.1.0' },
  { folder: 'horizon-native-mods', file: 'earshot.hmod', project_id: 'earshot', size: 640_000, enabled: false, source: 'horizon', automatic: true, page_url: null, version: '1.2.0' },
]

/** Le registre d'Horizon de l'aperçu : de quoi parcourir et ajouter. */
const horizonProject = (id: string, kind: HorizonKind, name: string, summary: string, size: number, downloads: number): HorizonProject => ({
  id, kind, name, summary, description: summary, authors: ['horizon-rust'], license: 'MIT', source: `https://github.com/horizon-rust/${id}`,
  icon: null, downloads, stars: Math.round(downloads / 40), updated: '2026-11-28', categories: [], tags: [], screenshots: [], signed: true,
  versions: [{ version: '1.2.0', published: '2026-11-28', changelog: '', size, made_for: kind === 'native-mod' ? 'f037744' : null }],
})
const HORIZON_REGISTRY: HorizonProject[] = [
  horizonProject('appleskin', 'mod', 'AppleSkin', 'La faim et la saturation, visibles dans la barre de nourriture.', 52_000, 48_200),
  horizonProject('minimap', 'mod', 'Minimap', 'Une mini-carte en haut à droite, avec les points de passage.', 310_000, 31_900),
  horizonProject('zoom', 'mod', 'Zoom', 'Un zoom à la touche, comme OptiFine.', 24_000, 22_400),
  horizonProject('torchlight', 'mod', 'Torchlight', 'La torche tenue en main éclaire autour de soi.', 41_000, 12_800),
  horizonProject('earshot', 'native-mod', 'Earshot', 'Le son se propage et s’étouffe derrière les murs.', 640_000, 6_100),
  horizonProject('montarc', 'shader', 'Montarc', 'Des ombres douces et un ciel qui bouge.', 1_200_000, 9_700),
]

type PreviewRef = { folder: string; file: string; project_id: string; size: number; enabled: boolean; source: string; automatic: boolean; page_url: string | null; sha1: string; version?: string }

/** Liste du cloud de chaque instance, modifiable pour la session (activer,
 *  retirer, ajouter depuis l'écran d'une instance du cloud). */
const CLOUD_REFS = new Map<number, PreviewRef[]>()
function cloudRefs(syncId: number): PreviewRef[] {
  let refs = CLOUD_REFS.get(syncId)
  if (!refs) {
    const loader = SYNC_CLOUD.find((c) => c.id === syncId)?.loader
    const base = syncId === 103 ? [] : loader === 'horizon' ? HORIZON_SYNC_MODS : SYNC_MODS
    refs = base.map((r) => ({ ...r, sha1: '' }))
    CLOUD_REFS.set(syncId, refs)
  }
  return refs
}

/** Réglages de chaque instance du cloud, modifiables à distance pour la session. */
const REMOTE_OPTIONS = new Map<number, Map<string, string>>()
function remoteOptions(syncId: number): Map<string, string> {
  let options = REMOTE_OPTIONS.get(syncId)
  if (!options) {
    options = new Map([
      ['fov', '0.25'], ['renderDistance', syncId === 108 ? '8' : '16'], ['simulationDistance', '10'],
      ['mouseSensitivity', '0.5'], ['gamma', '0.8'], ['soundCategory_master', '0.7'], ['guiScale', '2'],
      ['maxFps', syncId === 108 ? '60' : '144'], ['lang', 'fr_fr'], ['autoJump', 'false'],
    ])
    REMOTE_OPTIONS.set(syncId, options)
  }
  return options
}

function syncAnswer(cmd: string, payload: unknown): { hit: boolean; value?: unknown } {
  const p = (payload ?? {}) as { syncId?: number; enabled?: boolean; instanceId?: string; changes?: Record<string, string | null> }
  switch (cmd) {
    case 'sync_overview': return { hit: true, value: syncOverview() }
    case 'sync_list_instances': return { hit: true, value: SYNC_CLOUD }
    case 'sync_usage': return { hit: true, value: { used_bytes: SYNC_CLOUD.reduce((s, c) => s + c.total_bytes, 0) + SYNC_PROFILE.bytes, max_bytes: 600 * 1024, instances: SYNC_CLOUD.length, max_instances: 300 } }
    case 'sync_devices': return { hit: true, value: SYNC_DEVICES }
    case 'sync_profile_view': return { hit: true, value: SYNC_PROFILE }
    case 'sync_profile': return { hit: true, value: { settings: null, accounts_changed: false, accounts: 0, skins: 0 } }
    case 'sync_set_auto':
      syncAuto = !!p.enabled
      void emit('sync_status', { instance_id: '' })
      return { hit: true, value: null }
    case 'sync_manifest': return { hit: true, value: { revision: SYNC_CLOUD.find((c) => c.id === p.syncId)?.revision ?? 1, files: SYNC_FILES } }
    case 'sync_referenced_mods': return { hit: true, value: cloudRefs(p.syncId ?? 0) }
    case 'sync_diff': return { hit: true, value: { revision: 7, entries: [{ path: 'options.txt', kind: 'modified', size: 2_400 }], unchanged: 10, upload_bytes: 3_100, local_files: 11, local_bytes: 28_000 } }
    case 'sync_remote_settings':
      return { hit: true, value: { revision: 4, files: [{ path: 'options.txt', entries: [...remoteOptions(p.syncId ?? 0)] }] } }
    case 'sync_remote_settings_set': {
      const options = remoteOptions(p.syncId ?? 0)
      for (const [k, v] of Object.entries(p.changes ?? {})) {
        if (v === null) options.delete(k)
        else options.set(k, v)
      }
      return { hit: true, value: null }
    }
    case 'sync_remote_add_mod': {
      const q = payload as { versionId?: string; filename?: string | null }
      const file = q.filename || `mod-${(q.versionId ?? 'x').slice(0, 6)}.jar`
      const refs = cloudRefs(p.syncId ?? 0)
      const folder = /\.zip$/i.test(file) ? 'resourcepacks' : 'mods'
      if (!refs.some((r) => r.file === file)) {
        refs.push({ folder, file, project_id: q.versionId ?? '', size: 250_000, enabled: true, source: 'modrinth', automatic: true, page_url: null, sha1: '' })
      }
      return { hit: true, value: file }
    }
    case 'sync_remote_remove_mod': {
      const key = (payload as { key?: string }).key ?? ''
      const refs = cloudRefs(p.syncId ?? 0)
      const i = refs.findIndex((r) => `${r.folder}/${r.file}` === key)
      if (i >= 0) refs.splice(i, 1)
      return { hit: true, value: null }
    }
    case 'sync_remote_toggle': {
      const key = (payload as { key?: string }).key ?? ''
      const r = cloudRefs(p.syncId ?? 0).find((x) => `${x.folder}/${x.file}` === key)
      if (!r) throw new Error('Cet élément n’est plus dans le cloud.')
      r.enabled = !r.enabled
      r.file = r.enabled ? r.file.replace(/\.disabled$/i, '') : `${r.file}.disabled`
      return { hit: true, value: r }
    }
    case 'sync_remote_add_horizon': {
      const { projectId } = payload as { projectId: string }
      const project = HORIZON_REGISTRY.find((x) => x.id === projectId)
      if (!project) throw new Error(`« ${projectId} » n’est pas dans le registre d’Horizon`)
      const refs = cloudRefs(p.syncId ?? 0)
      const folder = project.kind === 'native-mod' ? 'horizon-native-mods' : project.kind === 'shader' ? 'shaderpacks' : 'horizon-mods'
      const file = project.kind === 'shader' ? `${project.id}.hshader` : `${project.id}.hmod`
      const i = refs.findIndex((r) => r.folder === folder && r.project_id === project.id)
      if (i >= 0) refs.splice(i, 1)
      const added: PreviewRef = { folder, file, project_id: project.id, size: project.versions[0].size, enabled: true, source: 'horizon', automatic: true, page_url: null, sha1: '', version: project.versions[0].version }
      refs.push(added)
      return { hit: true, value: added }
    }
    // Le registre d'Horizon, pour l'onglet Mods des instances Horizon : rien
    // n'est téléchargé, une installation locale ne fait que réussir.
    case 'horizon_registry': return { hit: true, value: { projects: HORIZON_REGISTRY, support: { mod_api: ['0.2'], shader_api: ['0.2'], commit: null } } }
    case 'horizon_content_list': return { hit: true, value: [] }
    case 'horizon_modpack_list': return { hit: true, value: [] }
    case 'horizon_worlds': return { hit: true, value: [] }
    case 'horizon_datapacks': return { hit: true, value: [] }
    case 'horizon_native_report': return { hit: true, value: null }
    case 'horizon_native_status': return { hit: true, value: { allowed: false, toolchain: false, download_bytes: 510_000_000 } }
    case 'horizon_content_install': return { hit: true, value: [(payload as { projectId: string }).projectId] }
    case 'horizon_content_toggle':
    case 'horizon_content_delete': return { hit: true, value: null }
    case 'sync_link_get': return { hit: true, value: null }
    case 'sync_link_set': return { hit: true, value: null }
    case 'sync_push_instance':
    case 'sync_pull_instance': {
      const entry = SYNC_CLOUD.find((c) => c.id === p.syncId) ?? SYNC_CLOUD[0]
      return { hit: true, value: { instance: entry, missing: [], skipped: [] } }
    }
    case 'sync_delete_instance': return { hit: true, value: null }
    default: return { hit: false }
  }
}

/** Partie simulée : il n'y a pas de jeu derrière, donc personne pour annoncer
 *  sa fin. Sans ça, l'accueil resterait sur « En jeu… » pour toujours, et
 *  même après un rechargement (les instances lancées sont retenues). */
const FAKE_GAME_MS = 4000

function answer(cmd: string, payload: unknown): unknown {
  if (cmd === 'launch_game') {
    const instance_id = (payload as { instanceId?: string } | undefined)?.instanceId ?? ''
    window.setTimeout(() => void emit('game_state', { running: false, instance_id }), FAKE_GAME_MS)
    return null
  }
  if (cmd === 'packs_list') {
    const kind = (payload as { kind?: string } | undefined)?.kind
    return kind === 'shader'
      ? [{ name: 'BSL_v8.2.09.zip', size: 412_000, kind: 'shader', sha1: 'preview-bsl' }]
      : [{ name: 'Faithful 32x - 1.21.zip', size: 8_600_000, kind: 'resourcepack', sha1: 'preview-faithful' }]
  }
  // Écriture des réglages : fusionne et rend le fichier, comme le Rust.
  if (cmd === 'mc_options_write' || cmd === 'agent_options_write') {
    const key = cmd === 'mc_options_write' ? 'mc_options_read' : 'agent_options_read'
    const changes = (payload as { changes?: Array<{ key: string; value: string }> } | undefined)?.changes ?? []
    const merged = new Map((ANSWERS[key] as Array<{ key: string; value: string }>).map((e) => [e.key, e.value]))
    for (const c of changes) merged.set(c.key, c.value)
    ANSWERS[key] = [...merged].map(([k, value]) => ({ key: k, value }))
    return ANSWERS[key]
  }
  if (cmd === 'stats_get') return demoStats()
  if (cmd.startsWith('sync_') || cmd.startsWith('horizon_')) {
    const sync = syncAnswer(cmd, payload)
    if (sync.hit) return sync.value
  }
  // Écran Serveurs : la liste multijoueur de chaque instance, et un catalogue fictif.
  if (cmd === 'servers_all') {
    return INSTANCES.map((i, n) => ({
      instance_id: i.id, instance_name: i.name, mc_version: i.mc_version, loader: i.loader, error: null,
      servers: n === 0 ? [...SERVERS, { name: 'Minemen Club', ip: 'eu.minemen.club' }] : n === 1 ? SERVERS.slice(0, 1) : [],
    }))
  }
  if (cmd === 'server_catalog_search') return { servers: DEMO_CATALOG, total: 64, page: 1, page_size: 20 }
  if (cmd === 'server_catalog_get') {
    const id = (payload as { id?: string } | undefined)?.id
    const s = DEMO_CATALOG.find((x) => x.id === id) ?? DEMO_CATALOG[0]
    return { ...s, description: `## ${s.name}\n\n${s.summary} Rejoins des milliers de joueurs sur des modes **PvP**, survie et mini-jeux.\n\n- Événements chaque semaine\n- Classements par saison\n- Équipe de modération active`, gallery: [], links: [{ platform: 'discord', url: 'https://discord.gg/exemple' }] }
  }
  if (cmd === 'server_catalog_categories') return [{ name: 'pvp', header: 'minecraft_server_gameplay' }, { name: 'survival-mode', header: 'minecraft_server_gameplay' }, { name: 'minigames', header: 'minecraft_server_gameplay' }, { name: 'economy', header: 'minecraft_server_features' }]
  // Catalogue de skins : deux pages de skins fictifs, sans aperçu (pas de réseau).
  if (cmd === 'skin_catalog_browse') {
    const page = (payload as { page?: number } | undefined)?.page ?? 1
    const items = Array.from({ length: 40 }, (_, i) => {
      const id = page * 100 + i
      return { id, url: `https://ely.by/storage/skins/apercu-${id}.png`, variant: i % 3 ? 'classic' : 'slim', color: null, tags: [], wearers: 1200 - i * 17, likes: 0, views: 0 }
    })
    return { items, page, last_page: 2 }
  }
  if (cmd === 'skin_catalog_previews') return ((payload as { urls?: string[] } | undefined)?.urls ?? []).map(() => null)
  if (cmd === 'jvm_profile_list') return jvmProfiles
  if (cmd === 'jvm_profile_create') {
    const { name, fromId } = (payload ?? {}) as { name?: string; fromId?: string }
    const from = jvmProfiles.find((p) => p.id === fromId)
    const created = { ...(from ?? JVM_BLANK), id: `preview-jvm-${Date.now()}`, name: name ?? 'Nouvelle configuration' }
    jvmProfiles = [...jvmProfiles, created]
    return created
  }
  if (cmd === 'jvm_profile_save') {
    const profile = (payload as { profile: typeof JVM_BLANK }).profile
    jvmProfiles = jvmProfiles.map((p) => (p.id === profile.id ? profile : p))
    return profile
  }
  if (cmd === 'jvm_profile_delete') {
    const id = (payload as { id?: string } | undefined)?.id
    jvmProfiles = jvmProfiles.filter((p) => p.id !== id)
    return null
  }
  if (cmd in ANSWERS) return ANSWERS[cmd]
  // Fenêtre, événements du système… : rien à rendre.
  if (cmd.startsWith('plugin:')) return null
  if (!reported.has(cmd)) {
    reported.add(cmd)
    console.info(`[aperçu navigateur] « ${cmd} » n'a pas de réponse écrite, valeur vide rendue.`)
  }
  return LIST_LIKE.test(cmd) ? [] : null
}

export function installBrowserPreview(): void {
  mockWindows('main')
  mockIPC((cmd, payload) => answer(cmd, payload), { shouldMockEvents: true })
  // Une partie restée « en cours » d'une session précédente de l'aperçu ne
  // finira jamais : on repart sans.
  useStore.setState({ runningInstances: [], gameRunning: false })
  // Un compte YuyuFrame abonné, pour voir la sync et les écrans réservés. Une
  // seule fois : se déconnecter dans l'aperçu doit rester possible. Le plan
  // gratuit se voit par l'atelier (Ctrl+Maj+M → Plan affiché).
  // La version d'authentification est marquée à jour, sinon `App.tsx` y
  // verrait une session d'avant la déconnexion générale et la fermerait.
  useStore.setState({ yuyuAuthVersion: YUYU_AUTH_VERSION })
  if (!localStorage.getItem('yf-preview-yuyu-account-v2')) {
    localStorage.setItem('yf-preview-yuyu-account-v2', '1')
    useStore.setState({ yuyuSignedIn: true, yuyuUsername: 'Steve', yuyuEmail: 'steve@exemple.fr', yuyuPlan: 'premium', yuyuPlanExpiresAt: null })
  }
  // L'aperçu s'ouvre avec les serveurs sur l'accueil (réglage éteint par
  // défaut dans le launcher) : c'est la vue qu'on veut explorer. Une seule
  // fois, pour que le réglage reste ensuite libre de changer dans Réglages.
  if (!localStorage.getItem('yf-preview-home-servers')) {
    localStorage.setItem('yf-preview-home-servers', '1')
    useStore.setState({ showHomeServers: true })
  }
  console.info('[aperçu navigateur] Pas de Tauri : les commandes sont simulées (src/dev/browserPreview.ts).')
}
