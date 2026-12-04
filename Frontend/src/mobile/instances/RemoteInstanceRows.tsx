import { useT } from '@/i18n'
import { useStorePick } from '@/stores/useStore'
import { useSyncState } from '@/stores/useSyncState'
import { useSyncAccess, CloudGlyph } from '@/components/sync/SyncMark'
import { elsewhereEntries, installableOnPhone, isDesktopOnly } from '@/lib/syncShared'
import { DeviceIcon } from '@/pages/Sync'
import type { SyncInstance } from '@/types'

/**
 * Les instances qui ne sont que sur un autre appareil, sous celles du
 * téléphone — le pendant de `RemoteInstanceCards` sur PC. Grisées : elles ne
 * sont pas là. Un appui pousse leur page, comme pour une instance du
 * téléphone (`CloudInstanceScreen`) : réglages et mods modifiés sans rien
 * installer, et l'installation quand le téléphone peut la lancer.
 */
export function RemoteInstanceRows({ onOpen }: { onOpen: (entry: SyncInstance) => void }) {
  const t = useT()
  const access = useSyncAccess()
  const cloud = useSyncState((s) => s.cloud)
  const statuses = useSyncState((s) => s.overview?.instances)
  const { instances } = useStorePick('instances')

  if (access !== 'on' || !cloud) return null
  const remote = elsewhereEntries(cloud, instances, statuses)
  if (remote.length === 0) return null

  return (
    <section className="pt-6">
      <h2 className="flex h-9 items-center gap-1.5 px-1 text-[13px] font-semibold uppercase tracking-[0.06em] text-white/55">
        <CloudGlyph state={null} size={13} />
        {t('sync.remote.title')}
      </h2>
      <div className="flex flex-col gap-2">
        {remote.map((c) => {
          const desktop = isDesktopOnly(c)
          return (
            <button
              key={c.id}
              onClick={() => onOpen(c)}
              className="press flex min-h-[72px] items-center gap-3 rounded-2xl border border-dashed border-white/[0.1] bg-white/[0.015] px-3.5 py-3 text-left"
            >
              <span className="flex h-11 w-11 shrink-0 items-center justify-center rounded-xl bg-white/[0.05] text-white/55">
                <DeviceIcon os={desktop ? 'windows' : 'android'} />
              </span>
              <span className="flex min-w-0 flex-1 flex-col gap-0.5 opacity-70">
                <span className="truncate text-[16px] font-bold text-white">{c.instance_name}</span>
                <span className="truncate text-[13px] text-white/55">
                  {c.mc_version} · {desktop ? t('sync.remote.onPc') : t('sync.remote.onPhone')}
                </span>
              </span>
              <span className="shrink-0 text-[13px] font-semibold text-[rgb(245_200_115)]">
                {installableOnPhone(c) ? t('sync.remote.install') : t('sync.remote.editSettings')}
              </span>
            </button>
          )
        })}
      </div>
    </section>
  )
}
