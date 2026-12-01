import { PageHeader } from '@/components/ui/PageHeader'
import { Button } from '@/components/ui/Button'
import { useNavigate } from 'react-router-dom'
import { useModalQueue, type QueuedModal } from '@/stores/useModalQueue'
import { useFleet } from '@/stores/useFleet'
import { useDevFlags, type DevPlan } from '@/stores/useDevFlags'
import { Toggle } from '@/components/ui/Toggle'
import { api, type FleetAnnouncement } from '@/api/client'
import { useState } from 'react'
import { useFriends } from '@/stores/useFriends'
import { showNotice } from '@/stores/useErrorToast'
import { useStore } from '@/stores/useStore'
import type { Friend, FriendEvent } from '@/types/friends'

/**
 * Atelier des modales — écran de développement.
 *
 * ── Pourquoi il existe ────────────────────────────────────────────────────
 * Chacune de ces modales attend un événement qu'on ne peut pas provoquer à la
 * demande : une mise à jour qui vient de s'installer, un plantage de
 * Minecraft, une réponse de l'équipe, dix parties jouées. Les relire à l'œil
 * demandait donc soit de faire planter le jeu pour de vrai, soit de trafiquer
 * l'état persisté à la main — et de recommencer à chaque retouche.
 *
 * Ici, chaque bouton dépose la MÊME demande que la vraie source, avec des
 * données d'exemple. C'est donc bien la file qui décide de l'ordre et du
 * compteur : cet écran ne court-circuite rien, il ne fait que fournir la
 * matière. Ce qu'on voit est ce que verra la personne.
 *
 * ── Ce qu'il n'est pas ────────────────────────────────────────────────────
 * Il n'est pas compilé dans la version publiée : la route qui y mène est
 * posée sous `import.meta.env.DEV` (voir App.tsx), donc ce fichier n'entre
 * même pas dans le paquet final.
 */

/** Une demande d'exemple par genre, aussi proche que possible du réel. */
const SAMPLES: { label: string; hint: string; item: QueuedModal }[] = [
  {
    label: 'Notes de version',
    hint: 'Annonce publiée depuis le back-office',
    item: {
      kind: 'patchNotes',
      key: 'dev-patch-notes',
      data: {
        title: 'Refonte complète de l’interface !',
        version: 'v0.1.1',
        publishedAt: new Date().toISOString(),
        // Du Markdown comme celui du site : titres, gras, paragraphes et
        // listes — c'est tout l'intérêt de l'échantillon.
        body: [
          '## 🎮 Le client intégré, enfin présenté',
          '',
          'L’engrenage de la page d’accueil n’ouvre plus la page des mods : il ouvre la fenêtre du client intégré. On y lit ce que c’est, et on choisit d’y jouer **avec ou sans**.',
          '',
          '⚠️ Sur les versions où il ne peut pas se charger, il n’est plus passé à la machine Java **du tout**.',
          '',
          '## 🌍 Huit langues',
          '',
          '- Quatre nouvelles : italien, portugais, polonais et russe',
          '- La bonne est devinée dès le premier lancement',
          '',
          '## 🔧 Corrections',
          '',
          '- Le menu des cartes d’instance ne se fait plus couper en bas de liste',
          '- La bannière d’accueil ne se pose plus sur le nom du joueur',
        ].join('\n'),
      },
    },
  },
  {
    label: 'Reconnexion YuyuFrame',
    hint: 'Toutes les sessions ont été fermées par la mise à jour',
    item: { kind: 'yuyuReconnect', key: 'dev-yuyu-reconnect', data: null },
  },
  {
    label: 'Reconnexion',
    hint: 'Le système d’authentification a changé',
    item: { kind: 'reconnect', key: 'dev-reconnect', data: null },
  },
  {
    label: 'Plantage',
    hint: 'Minecraft s’est fermé tout seul',
    item: {
      kind: 'crash',
      key: 'dev-crash',
      data: {
        reportId: 'dev-report',
        instanceId: 'dev-instance',
        title: 'java.lang.NoSuchMethodError: net.minecraft.client.Options',
        cause: 'crash_report',
      },
    },
  },
  {
    label: 'Plantage — statut',
    hint: 'L’équipe a donné un statut à un rapport envoyé',
    item: {
      kind: 'crashStatus',
      key: 'dev-crash-status',
      data: {
        reportId: 'dev-remote-report',
        publicId: 'CR-4F2A',
        title: 'java.lang.NoSuchMethodError: net.minecraft.client.Options',
        status: 'fixed',
        note: 'Venait de Sodium 0.5.3, corrigé dans la 0.5.4 — mets le mod à jour.',
      },
    },
  },
  {
    label: 'Support — réponse',
    hint: 'L’équipe a répondu à une demande',
    item: {
      kind: 'support',
      key: 'dev-support-answered',
      data: {
        ticketId: 'dev-ticket',
        publicId: 'YF-4F2A',
        subject: 'Crash au lancement d’une instance Forge',
        status: 'answered',
      },
    },
  },
  {
    label: 'Support — close',
    hint: 'Une demande vient d’être close',
    item: {
      kind: 'support',
      key: 'dev-support-closed',
      data: {
        ticketId: 'dev-ticket-2',
        publicId: 'YF-91C3',
        subject: 'Sauvegarde cloud bloquée à 40 %',
        status: 'closed',
      },
    },
  },
  {
    label: 'Rappel d’achat',
    hint: 'Compte hors ligne, aucun compte Microsoft',
    item: { kind: 'offlineReminder', key: 'dev-offline', data: null, remember: false },
  },
  {
    label: 'Demande d’avis',
    hint: 'Après une partie, au-delà du seuil',
    item: { kind: 'review', key: 'dev-review', data: { sessions: 14 } },
  },
]

/** Un exemple par habillage de la bannière d'accueil — la forme exacte de ce
 *  que publie le back-office. */
const HOME_BANNERS: { label: string; banner: FleetAnnouncement }[] = [
  {
    label: 'Ciel de nuit',
    banner: { id: 'dev-home-none', message: 'Nouveaux modules disponibles dans le client', level: 'info', placement: 'home', kicker: 'Nouveau', title: 'La 0.2 est arrivée', theme: 'none', ends_at: null },
  },
  {
    label: 'Festif',
    banner: { id: 'dev-home-festive', message: 'Merci à tous pour cette première année', level: 'info', placement: 'home', kicker: 'Événement', title: 'YuyuFrame fête ses 1 an', theme: 'festive', ends_at: null },
  },
  {
    label: 'Halloween',
    banner: { id: 'dev-home-halloween', message: 'Skins et décor d’Halloween jusqu’au 1er novembre', level: 'info', placement: 'home', kicker: 'Halloween', title: 'La nuit des citrouilles', theme: 'halloween', ends_at: null },
  },
]

/**
 * Notifications d'amis, rejouées par le launcher comme si elles venaient du
 * flux (`friends_demo_event`) : la notice dans la fenêtre et la notification
 * Windows passent par leur vrai chemin, réglages et « Ne pas déranger »
 * compris. La notification Windows ne s'affiche que si le launcher n'est pas
 * devant soi : d'où le délai, le temps de le réduire.
 */
function FriendNotificationsDemo({ demo }: { demo: boolean }) {
  const [waiting, setWaiting] = useState<string | null>(null)

  /** Un ami de la liste de démonstration ; hors ligne de préférence. */
  async function pickFriend() {
    if (!useFriends.getState().list) await useFriends.getState().refresh()
    const friends = useFriends.getState().list?.friends ?? []
    return friends.find((f) => f.presence.state === 'offline') ?? friends[0] ?? null
  }

  async function run(label: string, delay: number, build: (f: Friend) => FriendEvent | null) {
    const friend = await pickFriend()
    if (!friend) return showNotice('Aucun ami dans la liste : allume les données de démonstration.')
    const event = build(friend)
    if (!event) return
    setWaiting(delay ? `${label} dans ${delay} s — réduis le launcher` : null)
    try {
      await api.notifications.demo(event, friend.username, delay)
      // Sans compte YuyuFrame, personne n'écoute `friends_event` (App.tsx) :
      // on donne l'événement au magasin nous-mêmes.
      if (!useStore.getState().yuyuSignedIn) useFriends.getState().apply(event)
    } finally {
      setWaiting(null)
    }
  }

  const cameOnline = (delay: number) =>
    run('Connexion', delay, (f) => {
      // Hors ligne depuis deux heures d'abord : sinon l'arrivée ne compte pas
      // (déjà en ligne, ou parti il y a moins de 10 minutes).
      useFriends.getState().apply({
        type: 'presence',
        id: f.id,
        presence: { state: 'offline', custom: null, activity: null, last_seen: new Date(Date.now() - 2 * 3_600_000).toISOString() },
      })
      return { type: 'presence', id: f.id, presence: { state: 'online', custom: f.presence.custom, activity: { kind: 'launcher' }, last_seen: null } }
    })
  const askedServer = (delay: number) => run('Demande de serveur', delay, (f) => ({ type: 'server_requested', id: f.id, username: f.username }))
  // Sur la version et le loader de ma première instance : « Rejoindre » a
  // ainsi une instance à proposer (et la lance pour de vrai).
  const invited = (delay: number) =>
    run('Invitation', delay, (f) => {
      const inst = useStore.getState().instances[0]
      return {
        type: 'invited',
        invite: crypto.randomUUID(),
        id: f.id,
        username: f.username,
        server: 'demo.yuyuframe.eu:25565',
        mc_version: inst?.mc_version ?? '1.21.11',
        loader: inst?.loader ?? 'vanilla',
      }
    })

  return (
    <div className="flex flex-col gap-2 border-t border-border pt-4">
      <span className="text-[13px] font-semibold text-txt-primary">Notifications d’amis</span>
      <span className="text-[11px] text-txt-muted">
        {demo
          ? 'Un ami de la démonstration. « Dans 5 s » : réduis le launcher pour voir la notification Windows.'
          : 'Allume les données de démonstration : les amis viennent de là.'}
      </span>
      <div className="flex flex-wrap items-center gap-2">
        <Button disabled={!demo || !!waiting} onClick={() => void cameOnline(0)}>
          « X est en ligne »
        </Button>
        <Button disabled={!demo || !!waiting} onClick={() => void cameOnline(5)}>
          … dans 5 s
        </Button>
        <Button disabled={!demo || !!waiting} onClick={() => void askedServer(0)}>
          « X aimerait voir ton serveur »
        </Button>
        <Button disabled={!demo || !!waiting} onClick={() => void askedServer(5)}>
          … dans 5 s
        </Button>
        <Button disabled={!demo || !!waiting} onClick={() => void invited(0)}>
          « X t’invite »
        </Button>
        <Button disabled={!demo || !!waiting} onClick={() => void invited(5)}>
          … dans 5 s
        </Button>
      </div>
      {waiting && <span className="text-[11px] text-accent-hover">{waiting}</span>}
    </div>
  )
}

/** Voir le launcher comme un autre plan, sans toucher au compte (`dev/planOverride.ts`). */
function PlanOverride() {
  const plan = useDevFlags((s) => s.plan)
  const setPlan = useDevFlags((s) => s.setPlan)
  const realPlan = useDevFlags((s) => s.realPlan)
  const signedIn = useStore((s) => s.yuyuSignedIn)
  const options: { value: DevPlan; label: string }[] = [
    { value: 'real', label: 'Réel' },
    { value: 'free', label: 'Sans cotisation' },
    { value: 'member', label: 'Cotisation' },
    { value: 'premium', label: 'Cotisation + sync' },
  ]
  return (
    <div className="flex items-center justify-between gap-4 border-t border-border pt-4">
      <div className="flex min-w-0 flex-col">
        <span className="text-[13px] font-semibold text-txt-primary">Plan affiché</span>
        <span className="text-[11px] text-txt-muted">
          L’interface seule change : les routes payantes répondent toujours selon le vrai plan.
          {realPlan && <> Vrai plan : <b className="text-txt-secondary">{realPlan.plan}</b>.</>}
          {!signedIn && <> Pas de compte YuyuFrame connecté : les écrans réservés restent fermés.</>}
        </span>
      </div>
      <div className="flex shrink-0 rounded-lg border border-border bg-surface-2 p-0.5">
        {options.map((o) => (
          <button
            key={o.value}
            onClick={() => setPlan(o.value)}
            className={`rounded-md px-3 py-1.5 text-[12px] font-semibold transition-colors ${
              plan === o.value ? 'bg-surface-3 text-txt-primary' : 'text-txt-muted hover:text-txt-secondary'
            }`}
          >
            {o.label}
          </button>
        ))}
      </div>
    </div>
  )
}

export default function DevModals() {
  const navigate = useNavigate()
  const devHomeBanner = useFleet((s) => s.devHomeBanner)
  const setDevHomeBanner = useFleet((s) => s.setDevHomeBanner)
  const demoData = useDevFlags((s) => s.demoData)
  const setDemoData = useDevFlags((s) => s.setDemoData)
  const push = useModalQueue((s) => s.push)
  const forgetAll = useModalQueue((s) => s.forgetAll)
  const current = useModalQueue((s) => s.current)
  const pending = useModalQueue((s) => s.pending)
  const seen = useModalQueue((s) => s.seen)

  /** Redépose en repartant de zéro : une demande déjà vue serait refusée. */
  function show(item: QueuedModal) {
    forgetAll()
    push(item)
  }

  /** Toutes d'un coup : c'est le seul moyen de voir l'ordre et le compteur. */
  function showAll() {
    forgetAll()
    SAMPLES.forEach((s) => push(s.item))
  }

  return (
    <div className="flex h-full flex-col overflow-hidden">
      <PageHeader backTo="/home">
        <div className="flex min-w-0 flex-col">
          <span className="text-[14px] font-bold text-txt-primary">Atelier des modales</span>
          <span className="text-[11px] text-txt-muted">
            Écran de développement — absent de la version publiée
          </span>
        </div>
      </PageHeader>

      <div className="flex flex-1 flex-col gap-4 overflow-y-auto p-6">
        <div className="flex items-center gap-2">
          <Button variant="primary" onClick={showAll}>
            Tout déposer (ordre + compteur)
          </Button>
          <Button onClick={forgetAll}>Oublier les modales vues</Button>
        </div>

        {/* L'état de la file en clair : sans lui, on ne distingue pas une
            demande refusée pour cause de « déjà vue » d'une demande qui ne
            part pas du tout. */}
        <div className="flex flex-col gap-1 rounded-xl border border-border bg-surface-2 px-4 py-3 text-[12px] text-txt-secondary">
          <span>À l’écran : <b className="text-txt-primary">{current?.kind ?? '—'}</b></span>
          <span>En attente : <b className="text-txt-primary">{pending.map((p) => p.kind).join(', ') || '—'}</b></span>
          <span>Déjà vues (retenues) : <b className="text-txt-primary">{seen.length}</b></span>
        </div>

        <div className="grid grid-cols-2 gap-2">
          {SAMPLES.map((sample) => (
            <button
              key={sample.item.key}
              onClick={() => show(sample.item)}
              className="flex flex-col items-start gap-0.5 rounded-xl border border-border bg-surface-2 px-4 py-3 text-left transition-colors hover:border-accent/40 hover:bg-surface-3"
            >
              <span className="text-[13px] font-semibold text-txt-primary">{sample.label}</span>
              <span className="text-[11px] text-txt-muted">{sample.hint}</span>
            </button>
          ))}
        </div>

        <p className="text-[11px] leading-relaxed text-txt-muted">
          Les boutons oublient d’abord les modales déjà vues : sans ça, une
          demande déposée deux fois serait refusée par la file — ce qui est
          exactement ce qu’on lui demande de faire en vrai.
        </p>

        {/* Un seul interrupteur pour toutes les données de démonstration. */}
        <div className="flex items-center justify-between gap-4 border-t border-border pt-4">
          <div className="flex min-w-0 flex-col">
            <span className="text-[13px] font-semibold text-txt-primary">Données de démonstration</span>
            <span className="text-[11px] text-txt-muted">
              Compétitif, missions, passe de saison et amis. Éteint : les vraies routes, et « bientôt » / « indisponible » sans elles.
            </span>
          </div>
          <Toggle checked={demoData} onChange={() => setDemoData(!demoData)} />
        </div>

        <PlanOverride />

        <FriendNotificationsDemo demo={demoData} />

        {/* Bannière d'accueil : elle passe devant celle du back-office et
            tient jusqu'à ce qu'on la retire ou qu'on relance le launcher. */}
        <div className="flex flex-col gap-2 border-t border-border pt-4">
          <span className="text-[13px] font-semibold text-txt-primary">Bannière d’accueil</span>
          <span className="text-[11px] text-txt-muted">
            Forcée : <b className="text-txt-primary">{devHomeBanner ? devHomeBanner.theme : 'non (celle du back-office)'}</b>
          </span>
          <div className="flex flex-wrap items-center gap-2">
            {HOME_BANNERS.map(({ label, banner }) => (
              <Button
                key={banner.id}
                variant={devHomeBanner?.id === banner.id ? 'primary' : undefined}
                onClick={() => {
                  setDevHomeBanner(banner)
                  navigate('/home')
                }}
              >
                {label}
              </Button>
            ))}
            <Button onClick={() => setDevHomeBanner(null)} disabled={!devHomeBanner}>
              Revenir à la vraie
            </Button>
          </div>
        </div>
      </div>
    </div>
  )
}
