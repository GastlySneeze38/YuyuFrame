import { useEffect, useState } from 'react'
import { api } from '@/api/client'
import { useT } from '@/i18n'
import { useSyncState } from '@/stores/useSyncState'
import { useSyncAccess, CloudGlyph } from '@/components/sync/SyncMark'
import { PaidSwitch } from '@/components/paid/PaidScreen'
import { Item, Primary, Stagger } from '../ui'

/**
 * La synchronisation, avant la fin de l'accueil (2026-11-29).
 *
 * - **Abonné** : on la propose, allumée par défaut ; l'interrupteur décide,
 *   « Continuer » l'enregistre (`sync_set_auto`, qui lance aussitôt une passe).
 * - **Sinon** : on la présente, pour qu'elle soit connue — ce qu'elle fait, et
 *   qu'elle vient avec un abonnement. Rien à faire, rien qui bloque.
 *
 * Aux couleurs des écrans payants (`.paid-scope`), comme l'écran Sync.
 */
export function SyncStep({ onNext }: { onNext: () => void }) {
  const t = useT()
  const access = useSyncAccess()
  const auto = useSyncState((s) => s.overview?.auto)
  const [on, setOn] = useState(true)
  const [busy, setBusy] = useState(false)
  // L'état enregistré, dès qu'on le connaît (un compte qui l'a déjà coupé).
  useEffect(() => { if (auto !== undefined) setOn(auto) }, [auto])

  const go = async () => {
    if (access === 'on' && on !== (auto ?? true)) {
      setBusy(true)
      await api.sync.setAuto(on).catch(() => {})
      setBusy(false)
    }
    onNext()
  }

  const points = [
    { title: t('onboarding.sync.point1Title'), text: t('onboarding.sync.point1') },
    { title: t('onboarding.sync.point2Title'), text: t('onboarding.sync.point2') },
    { title: t('onboarding.sync.point3Title'), text: t('onboarding.sync.point3') },
  ]

  return (
    <div className="paid-scope">
      <Stagger className="flex flex-col gap-4">
        {points.map((p) => (
          <Item key={p.title}>
            <div className="flex gap-3">
              <span className="mt-0.5 shrink-0 text-[rgb(var(--paid))]">
                <CloudGlyph state="ok" size={18} />
              </span>
              <span className="flex flex-col gap-0.5">
                <span className="text-[14px] font-semibold text-white max-sm:text-[15px]">{p.title}</span>
                <span className="text-[13px] leading-relaxed text-white/60 max-sm:text-[14px]">{p.text}</span>
              </span>
            </div>
          </Item>
        ))}

        <Item>
          {access === 'on' ? (
            <label className="flex cursor-pointer items-center gap-3 rounded-xl border border-[rgb(var(--paid)/0.3)] bg-[rgb(var(--paid)/0.08)] px-3.5 py-3">
              <span className="flex min-w-0 flex-1 flex-col">
                <span className="text-[13.5px] font-semibold text-white">{t('sync.autoTitle')}</span>
                <span className="text-[12px] text-white/60">{on ? t('onboarding.sync.on') : t('onboarding.sync.off')}</span>
              </span>
              <PaidSwitch checked={on} onChange={() => setOn((v) => !v)} label={t('sync.autoTitle')} />
            </label>
          ) : (
            <p className="rounded-xl border border-white/10 bg-black/25 px-3.5 py-3 text-[12.5px] leading-relaxed text-white/65">
              {t('onboarding.sync.locked')}
            </p>
          )}
        </Item>

        <Item>
          <Primary onClick={go} loading={busy}>{t('onboarding.continue')}</Primary>
        </Item>
      </Stagger>
    </div>
  )
}
