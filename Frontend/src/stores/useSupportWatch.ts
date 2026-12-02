import { create } from 'zustand'
import { persist } from 'zustand/middleware'
import { api } from '@/api/client'
import { useModalQueue } from '@/stores/useModalQueue'
import { doNotDisturb } from '@/lib/doNotDisturb'
import type { TicketSummary } from '@/types/support'

/**
 * Surveillance des tickets de support, pour la pastille de la barre de
 * navigation.
 *
 * ── Pourquoi elle ne passe pas par la file de modales ─────────────────────
 * Une modale se ferme, et la file retient qu'elle a été vue : c'est ce qu'on
 * veut pour une annonce, jamais pour un message qui attend une lecture. Si la
 * pastille suivait la file, lire la modale « l'équipe vous a répondu »
 * l'éteindrait — alors que la réponse, elle, n'a toujours pas été lue.
 *
 * La pastille suit donc l'état réel du serveur, pas ce qu'on a affiché :
 * `has_unread` ne retombe que lorsque le ticket est réellement ouvert
 * (`support_get` marque la lecture côté serveur, voir `pages/Support.tsx`).
 * Les deux mécanismes cohabitent sans se parler — la modale prévient une
 * fois, la pastille reste tant que rien n'est lu.
 */

/** Relecture périodique, en filet seulement : le flux en direct
 *  (`support_changed`, voir `useFriends`) prévient tout de suite, et le retour
 *  sur la fenêtre relit aussi (`App.tsx`). Dix minutes suffisent pour rattraper
 *  un flux coupé — c'était une minute avant le 2026-12-02, soit 60 requêtes
 *  par heure pour presque rien. */
export const POLL_MS = 10 * 60 * 1000

/** Les changements qui méritent qu'on interrompe quelqu'un. Un ticket qui
 *  passe de « ouvert » à « ouvert » n'est pas une nouvelle. */
const WORTH_TELLING = ['answered', 'closed', 'waiting']

interface SupportWatchStore {
  /** Nombre de tickets avec une réponse non lue. 0 = pas de pastille. */
  unread: number
  /** Les tickets, tels que le serveur les a rendus à la dernière relecture.
   *  L'écran Support affiche CETTE liste : une seule source, donc le point
   *  d'une ligne, le compteur de l'onglet, la pastille de l'accueil et celle
   *  de la barre des tâches ne peuvent pas se contredire. `null` : pas encore lue. */
  tickets: TicketSummary[] | null
  /** Modifie la liste sur place (ticket lu, créé, supprimé) ; le compte suit. */
  setTickets: (update: (list: TicketSummary[]) => TicketSummary[]) => void
  /** Dernier état connu par ticket (`statut|date`), persisté : c'est la
   *  comparaison avec lui qui fait la nouvelle. Sans mémoire, tout serait
   *  neuf à chaque démarrage et la modale reviendrait sans fin. */
  known: Record<string, string>
  /** Le ticket dont la conversation est à l'écran (`pages/Support.tsx`), ou
   *  `null`. Pour lui, une nouvelle n'en est pas une : ni modale ni pastille,
   *  on le relit à la place (`viewedChanged`). */
  viewing: string | null
  setViewing: (id: string | null) => void
  /** Monte quand le ticket à l'écran a bougé côté serveur : l'écran relit
   *  la conversation (nouveaux messages en direct, lecture marquée). */
  viewedChanged: number
  refresh: () => Promise<void>
  /** À la déconnexion : la pastille ne parle plus de personne. */
  clear: () => void
}

export const useSupportWatch = create<SupportWatchStore>()(
  persist(
    (set, get) => ({
      unread: 0,
      tickets: null,
      known: {},
      viewing: null,
      setViewing: (id) => set({ viewing: id }),
      viewedChanged: 0,

      setTickets: (update) => {
        const tickets = update(get().tickets ?? [])
        set({ tickets, unread: tickets.filter((t) => t.has_unread).length })
      },

      refresh: async () => {
        let tickets
        try {
          tickets = await api.support.list()
        } catch {
          // Réseau coupé, session expirée : on garde le dernier compte connu
          // plutôt que d'effacer une pastille encore valable. Jamais lue :
          // une liste vide, pour que l'écran ne tourne pas indéfiniment.
          if (get().tickets === null) set({ tickets: [] })
          return
        }

        const known = get().known
        const seenBefore = Object.keys(known).length > 0
        const next: Record<string, string> = {}
        const viewing = get().viewing
        let viewedMoved = false

        for (const ticket of tickets) {
          const signature = `${ticket.status}|${ticket.updated_at}`
          next[ticket.id] = signature
          const before = known[ticket.id]
          // La conversation est déjà à l'écran : on la lit en ce moment. Pas
          // de modale ni de pastille — l'écran la relit, ce qui marque aussi
          // la lecture côté serveur.
          if (ticket.id === viewing) {
            if (before !== signature || ticket.has_unread) viewedMoved = true
            ticket.has_unread = false
            continue
          }
          // Premier passage : on enregistre sans rien annoncer. Sinon, une
          // installation sur un deuxième PC ouvrirait une modale par ticket
          // de tout l'historique.
          if (!seenBefore) continue
          if (before === signature) continue
          if (!WORTH_TELLING.includes(ticket.status)) continue
          // Le statut seul ne suffit pas à repérer une nouvelle : deux
          // réponses d'affilée laissent le ticket « répondu » les deux fois.
          // On regarde donc aussi la date, ce qui oblige à écarter les
          // changements qui n'apprennent rien — relire un fil le fait bouger
          // sans que personne n'ait écrit. D'où le `has_unread` : s'il n'y a
          // rien à lire, il n'y a rien à annoncer. Un changement de statut,
          // lui, se dit toujours — une clôture mérite d'être signalée même
          // sans message joint.
          const statusChanged = before?.split('|')[0] !== ticket.status
          if (!statusChanged && !ticket.has_unread) continue
          // Ne pas déranger : pas de modale, la pastille suffit.
          if (doNotDisturb()) continue

          useModalQueue.getState().push({
            kind: 'support',
            // La clé porte la date : la prochaine étape du même ticket sera
            // une autre nouvelle, pas un doublon de celle-ci. Avec le statut
            // seul, une deuxième réponse retombait sur la clé de la première
            // et la file la refusait comme « déjà vue ».
            key: `support-${ticket.id}-${ticket.updated_at}`,
            data: {
              ticketId: ticket.id,
              publicId: ticket.public_id,
              subject: ticket.subject,
              status: ticket.status,
            },
          })
        }

        set({
          tickets,
          unread: tickets.filter((t) => t.has_unread).length,
          known: next,
          ...(viewedMoved ? { viewedChanged: get().viewedChanged + 1 } : {}),
        })
      },

      clear: () => set({ unread: 0, tickets: null, viewing: null }),
    }),
    {
      name: 'yuyu-support-watch',
      // Le compte de non-lus se redemande au serveur en une requête ; l'état
      // connu des tickets, lui, ne se retrouve nulle part.
      partialize: (s) => ({ known: s.known }),
    },
  ),
)
