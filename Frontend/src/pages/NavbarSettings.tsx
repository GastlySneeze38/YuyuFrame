import { useNavigate } from 'react-router-dom'
import { HomeRail } from '@/components/home/HomeRail'
import { BarPanel, BehaviorPanel, CatalogPanel, ResetButton } from '@/components/nav/NavEditor'
import { useStorePick } from '@/stores/useStore'
import { useSupportWatch } from '@/stores/useSupportWatch'
import { useCrashWatch } from '@/stores/useCrashWatch'
import { useT } from '@/i18n'

/**
 * « Personnaliser la barre » (`/navbar`, PC, 2026-12-02), ouverte par le
 * crayon du rail ou par un clic droit dessus. Une page entière plutôt qu'une
 * fenêtre : la vraie barre est à gauche et se redessine à chaque geste, on
 * voit ce qu'on fait sans rien ouvrir ni fermer.
 *
 * Deux colonnes : à gauche la barre ligne par ligne (`BarPanel`), qu'on
 * range ; à droite ce qu'on peut y ajouter (`CatalogPanel`, avec recherche)
 * puis le comportement (`BehaviorPanel`). Chaque colonne défile pour son
 * compte. Rien à enregistrer : « Terminé » ramène simplement à l'accueil.
 */
export default function NavbarSettings() {
  const t = useT()
  const navigate = useNavigate()
  const { instances } = useStorePick('instances')
  const supportUnread = useSupportWatch((s) => s.unread)
  const crashUpdates = useCrashWatch((s) => s.updates)

  return (
    <div className="flex h-full overflow-hidden bg-bg-primary text-txt-primary">
      <HomeRail supportBadge={supportUnread + crashUpdates} instanceCount={instances.length} />

      <div className="flex min-w-0 flex-1 flex-col overflow-hidden">
        <header className="flex flex-shrink-0 items-center gap-4 border-b border-line-soft px-8 py-5">
          <button
            onClick={() => navigate(-1)}
            aria-label={t('navbar.editor.back')}
            title={t('navbar.editor.back')}
            className="flex h-9 w-9 flex-shrink-0 items-center justify-center rounded-xl text-[rgba(255,255,255,0.6)] transition-[background-color,color,transform] duration-150 hover:bg-[rgba(255,255,255,0.06)] hover:text-white active:scale-[0.94]"
          >
            <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2} strokeLinecap="round" strokeLinejoin="round" className="h-5 w-5">
              <path d="M15 6l-6 6 6 6" />
            </svg>
          </button>
          <div className="flex min-w-0 flex-col">
            <h1 className="truncate text-[20px] font-black tracking-[-0.01em] text-white">{t('navbar.editor.title')}</h1>
            <p className="truncate text-[13px] text-[rgba(255,255,255,0.5)]">{t('navbar.editor.subtitle')}</p>
          </div>
          <div className="ml-auto flex flex-shrink-0 items-center gap-2">
            <ResetButton />
            <button
              onClick={() => navigate('/home')}
              className="h-10 rounded-xl bg-accent px-6 text-[13.5px] font-bold text-white transition-[background-color,transform] duration-150 hover:bg-accent-hover active:scale-[0.97]"
            >
              {t('navbar.editor.done')}
            </button>
          </div>
        </header>

        <div className="grid min-h-0 flex-1 grid-cols-[minmax(300px,380px)_1fr] gap-6 px-8 py-6">
          <div className="min-h-0">
            <BarPanel />
          </div>
          <div className="soft-scroll -mr-4 flex min-h-0 flex-col gap-6 overflow-y-auto pr-2.5">
            <CatalogPanel />
            <BehaviorPanel />
          </div>
        </div>
      </div>
    </div>
  )
}
