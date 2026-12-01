import { motion } from 'framer-motion'
import { press } from '@/lib/motion'
import { useT } from '@/i18n'
import { GlowPulse } from '@/components/ui/GlowPulse'

/**
 * Carte « Soutenir YuyuFrame », dernière de la rangée du bas (2026-12-01 :
 * l'ancienne carte « YuyuFrame Pro -50% » vendait un plan ; l'association n'en
 * a plus, elle invite à cotiser ou à donner).
 *
 * Elle occupait auparavant une colonne entière du pied de page, en face de la
 * marque — deux blocs de texte qui encadraient la barre de navigation et la
 * repoussaient au centre d'une zone déjà chargée. Ramenée au format des
 * cartes voisines, elle tient la même place qu'un serveur et le pied de page
 * n'a plus qu'un seul rôle : naviguer.
 *
 * Discrète par construction : elle ne clignote pas, sa lueur enfle et
 * retombe sur plusieurs secondes.
 */

export function ProCard({ onOpen }: { onOpen: () => void }) {
  const t = useT()

  return (
    <div
      className="relative flex min-w-0 flex-1 flex-col gap-1.5 rounded-xl border border-[rgb(var(--accent-hover)/0.28)] bg-[rgb(var(--accent)/0.08)] px-[clamp(8px,1.4vh,12px)] py-[clamp(6px,1.1vh,10px)]"
    >
      <GlowPulse shadow="0 0 22px rgb(var(--accent-hover)/0.18)" duration={4.5} radius="rounded-xl" />
      <div className="flex items-center gap-1.5">
        {/* Un cœur : la carte invite à soutenir l'association, elle ne vend rien. */}
        <svg viewBox="0 0 24 24" fill="currentColor" width={13} height={13} className="flex-shrink-0 text-[rgb(var(--accent-text))]">
          <path d="M12 21.35l-1.45-1.32C5.4 15.36 2 12.28 2 8.5 2 5.42 4.42 3 7.5 3c1.74 0 3.41.81 4.5 2.09C13.09 3.81 14.76 3 16.5 3 19.58 3 22 5.42 22 8.5c0 3.78-3.4 6.86-8.55 11.54L12 21.35z" />
        </svg>
        <span className="truncate text-[clamp(9px,1.3vh,11px)] font-bold text-white">{t('home.proTitle')}</span>
      </div>

      <p className="m-0 line-clamp-2 text-[clamp(8px,1.15vh,10px)] leading-[1.55] text-[rgba(255,255,255,0.28)]">
        {t('home.proTagline')}
      </p>

      <motion.button {...press}
        onClick={onOpen}
        title={t('home.proSeePlansTitle')}
        className="mt-auto flex h-7 items-center justify-center gap-1.5 rounded-lg bg-[rgb(var(--accent)/0.35)] text-[11px] font-semibold text-[rgba(255,255,255,0.88)] transition-colors duration-150 hover:bg-[rgb(var(--accent)/0.55)]"
      >
        {t('home.proSeePlans')}
      </motion.button>
    </div>
  )
}
