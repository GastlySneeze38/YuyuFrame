import { useEffect } from 'react'
import { api } from '@/api/client'
import { PageHeader } from '@/components/ui/PageHeader'
import { MembershipContent } from '@/components/plans/MembershipContent'
import { useT } from '@/i18n'

/**
 * « Soutenir YuyuFrame » (route `/plans`) : l'association, la cotisation et
 * ses services, le don. Refaite le 2026-12-01 au passage à l'association, à
 * la place des anciennes offres. Le contenu est commun avec le téléphone
 * (`components/plans/MembershipContent.tsx`).
 */
export default function Plans() {
  const t = useT()
  useEffect(() => { api.analytics.track('plans_page_viewed') }, [])
  return (
    <div className="flex h-full flex-col overflow-hidden bg-bg-primary text-txt-primary">
      <PageHeader backTo="/home">
        <div className="flex min-w-0 flex-col">
          <span className="truncate text-[14px] font-bold text-txt-primary">{t('plans.title')}</span>
          <span className="truncate text-[11px] text-txt-muted">{t('plans.subtitle')}</span>
        </div>
      </PageHeader>
      <div className="min-h-0 flex-1 overflow-y-auto">
        <MembershipContent />
      </div>
    </div>
  )
}
