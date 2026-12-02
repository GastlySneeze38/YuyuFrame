import { ModalShell } from '@/components/ui/ModalShell'
import { useT } from '@/i18n'
import { RankTile } from './RankCard'
import {
  CHAMPION,
  DIVISIONS_PER_TIER,
  DIVISION_POINTS,
  TIER_COLORS,
  TIER_KEYS,
  type Standing,
} from '@/lib/competitive'

/**
 * Tous les rangs, du plus haut au plus bas : chaque matériau avec ses trois
 * divisions (Champion n'en a qu'une). Le rang du joueur dans le mode affiché
 * est entouré, pour qu'il voie où il en est sur l'échelle entière.
 */
export function AllRanksModal({ standing, onClose }: { standing: Standing; onClose: () => void }) {
  const t = useT()
  const current = standing.placed ? standing.division : -1

  return (
    <ModalShell onClose={onClose} title={t('competitive.allRanks.title')} maxWidth="max-w-[560px]">
      <p className="mb-4 text-[12px] leading-relaxed text-txt-secondary">
        {t('competitive.allRanks.explain', { points: DIVISION_POINTS })}
      </p>
      <div className="flex flex-col gap-2">
        {[...TIER_KEYS].reverse().map((tier) => {
          const tierIndex = TIER_KEYS.indexOf(tier)
          const first = tierIndex * DIVISIONS_PER_TIER
          const divisions = first >= CHAMPION ? [CHAMPION] : [first + 2, first + 1, first]
          const color = TIER_COLORS[tier]
          const here = divisions.includes(current)
          return (
            <div
              key={tier}
              className="flex items-center gap-4 rounded-xl border px-4 py-2.5"
              style={{
                borderColor: here ? `rgb(${color} / 0.55)` : 'rgb(255 255 255 / 0.06)',
                background: here ? `rgb(${color} / 0.08)` : 'rgb(255 255 255 / 0.02)',
              }}
            >
              <p className="w-[110px] shrink-0 text-[15px] font-black" style={{ color: `rgb(${color})` }}>
                {t(`competitive.tiers.${tier}`)}
              </p>
              <div className="flex flex-1 items-center justify-end gap-2.5">
                {divisions.map((d) => (
                  <div
                    key={d}
                    className="rounded-[26%] p-[3px]"
                    style={{ boxShadow: d === current ? `0 0 0 2px rgb(${color}), 0 0 16px rgb(${color} / 0.5)` : undefined }}
                    title={d === current ? t('competitive.allRanks.you') : undefined}
                  >
                    <RankTile division={d} placed size={40} />
                  </div>
                ))}
              </div>
            </div>
          )
        })}
      </div>
      {!standing.placed && (
        <p className="mt-4 text-center text-[11.5px] text-txt-muted">{t('competitive.allRanks.unplaced')}</p>
      )}
    </ModalShell>
  )
}
