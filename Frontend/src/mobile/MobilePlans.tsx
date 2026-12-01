import { useEffect } from 'react'
import { api } from '@/api/client'
import { MenuButton } from '@/mobile/ui/NavDrawer'
import { MembershipContent } from '@/components/plans/MembershipContent'
import { useT } from '@/i18n'

/**
 * « Soutenir YuyuFrame » sur téléphone : le même contenu que sur PC
 * (`components/plans/MembershipContent.tsx`), en une colonne, sous l'en-tête
 * des écrans du menu.
 */
export default function MobilePlans() {
  const t = useT()
  useEffect(() => { api.analytics.track('plans_page_viewed') }, [])
  return (
    <div className="relative flex h-full flex-col overflow-hidden bg-bg-primary text-txt-primary">
      <header className="flex shrink-0 items-center gap-1 pb-1 pl-1.5 pr-4 pt-[max(12px,env(safe-area-inset-top))]">
        <MenuButton />
        <h1 className="min-w-0 flex-1 truncate text-[28px] font-bold tracking-tight">{t('home.nav.plans')}</h1>
      </header>
      <div className="min-h-0 flex-1 overflow-y-auto overscroll-contain pb-[env(safe-area-inset-bottom)]">
        <MembershipContent compact />
      </div>
    </div>
  )
}
