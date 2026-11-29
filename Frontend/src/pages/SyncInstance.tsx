import { Navigate, useParams } from 'react-router-dom'

/**
 * L'ancienne page de détail d'une instance synchronisée (`/sync/:id`).
 *
 * Fondue dans l'écran Sync le 2026-11-29 (liste à gauche, détail à droite) :
 * elle ne fait plus que rediriger, pour les liens qui pointent encore ici.
 */
export default function SyncInstancePage() {
  const { syncId } = useParams<{ syncId: string }>()
  return <Navigate replace to={syncId ? `/sync?cloud=${encodeURIComponent(syncId)}` : '/sync'} />
}
