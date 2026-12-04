import { useEffect, useRef, useState } from 'react'
import { createPortal } from 'react-dom'
import { AnimatePresence, motion } from 'framer-motion'
import { useT } from '@/i18n'
import { SNAP } from '@/lib/motion'
import { loaderColor } from '@/lib/loader'
import { isPhoneOnly } from '@/lib/syncShared'
import { MenuItem } from '@/components/instances/MenuItem'
import { ButtonSpinner } from '@/components/ui/ButtonSpinner'
import { CloudGlyph } from './SyncMark'
import type { SyncInstance } from '@/types'

/**
 * Une instance d'un autre appareil dans la liste de l'écran Instances
 * (2026-12-04) : la même carte qu'une instance d'ici (`InstanceCard`), sans
 * voile ni boutons au survol. Un clic l'ouvre dans le panneau de droite
 * (`CloudInstancePanel`) ; le menu « ⋯ » mène aux paramètres et, quand ce PC
 * peut la lancer, la télécharge. Le nuage dit d'où elle vient, à la place de
 * l'étoile des favoris (un favori vit dans la base de l'appareil qui l'a).
 */
export function CloudInstanceCard({ entry, selected, downloading, onOpen, onSettings, onDownload }: {
  entry: SyncInstance
  selected: boolean
  downloading: boolean
  onOpen: () => void
  onSettings: () => void
  /** Absent quand ce PC ne peut pas la lancer (instance de téléphone). */
  onDownload?: () => void
}) {
  const t = useT()
  const [menuOpen, setMenuOpen] = useState(false)
  const [menuAt, setMenuAt] = useState({ top: 0, right: 0 })
  const buttonRef = useRef<HTMLButtonElement>(null)
  const panelRef = useRef<HTMLDivElement>(null)
  const phone = isPhoneOnly(entry)

  // Même fermeture que le menu d'une instance d'ici : clic dehors, défilement,
  // redimensionnement (il est posé une fois, en coordonnées de fenêtre).
  useEffect(() => {
    if (!menuOpen) return
    const close = () => setMenuOpen(false)
    const onDown = (e: MouseEvent) => {
      const target = e.target as Node
      if (buttonRef.current?.contains(target) || panelRef.current?.contains(target)) return
      close()
    }
    document.addEventListener('mousedown', onDown)
    document.addEventListener('scroll', close, true)
    window.addEventListener('resize', close)
    return () => {
      document.removeEventListener('mousedown', onDown)
      document.removeEventListener('scroll', close, true)
      window.removeEventListener('resize', close)
    }
  }, [menuOpen])

  const toggleMenu = () => {
    if (menuOpen) {
      setMenuOpen(false)
      return
    }
    const r = buttonRef.current?.getBoundingClientRect()
    if (r) setMenuAt({ top: r.bottom + 4, right: window.innerWidth - r.right })
    setMenuOpen(true)
  }

  return (
    <motion.div
      whileHover={{ x: 3 }}
      whileTap={{ scale: 0.99 }}
      transition={SNAP}
      onClick={onOpen}
      className={`group relative flex cursor-pointer items-start gap-3 rounded-2xl border px-4 py-3.5 transition-colors duration-150 ${
        selected
          ? 'border-[rgb(var(--accent)/0.55)] bg-[rgb(var(--accent)/0.18)] shadow-[0_0_20px_rgb(var(--accent)/0.18)]'
          : 'border-[rgba(255,255,255,0.06)] bg-[rgba(255,255,255,0.04)] hover:bg-[rgba(255,255,255,0.06)]'
      }`}
    >
      <span className={`flex h-9 w-9 shrink-0 items-center justify-center rounded-xl text-white/70 ${selected ? 'bg-[rgb(var(--accent)/0.3)]' : 'bg-[rgba(255,255,255,0.05)]'}`}>
        {phone ? <PhoneGlyph /> : <CloudGlyph state={null} size={16} />}
      </span>
      {/* `pr-[30px]` sur tout le bloc : ni le nom ni la ligne d'infos ne
          doivent passer sous le nuage et les trois points. */}
      <span className="flex min-w-0 flex-1 flex-col pr-[30px]">
        <span className={`truncate text-[13px] font-bold ${selected ? 'text-white' : 'text-[rgba(255,255,255,0.85)]'}`}>{entry.instance_name}</span>
        <span className="mt-0.5 flex min-w-0 items-center gap-2">
          <span className="text-[11px] text-[rgba(255,255,255,0.3)]">{entry.mc_version}</span>
          <span className="text-[10px] font-semibold" style={{ color: loaderColor(entry.loader) }}>{entry.loader}</span>
          <span className="truncate text-[10px] text-[rgba(255,255,255,0.3)]">{phone ? t('sync.remote.onPhone') : t('sync.remote.onOtherPc')}</span>
        </span>
      </span>

      {/* À la place de l'étoile et des trois points d'une instance d'ici :
          le nuage (elle n'est pas sur ce PC) et le menu. */}
      <span className="absolute right-3 top-1/2 z-[1] flex -translate-y-1/2 flex-col items-center gap-0.5">
        <span className="flex h-6 w-6 items-center justify-center text-[rgb(245_200_115)]" title={t('sync.remote.notOnPc')}>
          {downloading ? <ButtonSpinner size={11} color="rgb(245 200 115)" trackColor="rgba(245,200,115,0.2)" /> : <CloudGlyph state={null} size={13} />}
        </span>
        <motion.button
          ref={buttonRef}
          onClick={(e) => { e.stopPropagation(); toggleMenu() }}
          whileHover={{ scale: 1.15 }}
          whileTap={{ scale: 0.88 }}
          animate={{ rotate: menuOpen ? 90 : 0 }}
          transition={SNAP}
          title={t('instancesPage.moreActions')}
          className={`flex h-6 w-6 items-center justify-center rounded-lg transition-colors duration-150 ${
            menuOpen
              ? 'bg-[rgba(255,255,255,0.1)] text-[rgba(255,255,255,0.85)]'
              : 'text-[rgba(255,255,255,0.45)] group-hover:text-[rgba(255,255,255,0.7)] hover:!text-white hover:bg-[rgba(255,255,255,0.08)]'
          }`}
        >
          <svg viewBox="0 0 24 24" fill="currentColor" width={14} height={14}><circle cx="5" cy="12" r="2" /><circle cx="12" cy="12" r="2" /><circle cx="19" cy="12" r="2" /></svg>
        </motion.button>
      </span>

      {createPortal(
        <AnimatePresence>
          {menuOpen && (
            <motion.div
              ref={panelRef}
              onClick={(e) => e.stopPropagation()}
              initial={{ opacity: 0, y: -6, scale: 0.96 }}
              animate={{ opacity: 1, y: 0, scale: 1 }}
              exit={{ opacity: 0, y: -4, scale: 0.97, transition: { duration: 0.12 } }}
              transition={SNAP}
              style={{ transformOrigin: 'top right', top: menuAt.top, right: menuAt.right }}
              className="fixed z-[60] flex w-[210px] flex-col gap-0.5 rounded-xl border border-[rgba(255,255,255,0.1)] bg-[rgb(var(--bg-raised))] p-1 shadow-[0_12px_32px_rgba(0,0,0,0.5)]"
            >
              <MenuItem
                onClick={() => { setMenuOpen(false); onSettings() }}
                label={t('instancesPage.settings')}
                icon={<svg viewBox="0 0 24 24" fill="currentColor" width={13} height={13}><path d="M19.14 12.94a7.07 7.07 0 000-1.88l2.03-1.58a.5.5 0 00.12-.64l-1.92-3.32a.5.5 0 00-.6-.22l-2.39.96a7.03 7.03 0 00-1.63-.94l-.36-2.54a.5.5 0 00-.5-.42h-3.84a.5.5 0 00-.5.42l-.36 2.54c-.59.24-1.13.56-1.63.94l-2.39-.96a.5.5 0 00-.6.22L2.65 8.84a.5.5 0 00.12.64l2.03 1.58a7.07 7.07 0 000 1.88l-2.03 1.58a.5.5 0 00-.12.64l1.92 3.32c.13.22.39.3.6.22l2.39-.96c.5.38 1.04.7 1.63.94l.36 2.54c.04.24.25.42.5.42h3.84c.25 0 .46-.18.5-.42l.36-2.54c.59-.24 1.13-.56 1.63-.94l2.39.96c.21.08.47 0 .6-.22l1.92-3.32a.5.5 0 00-.12-.64l-2.03-1.58zM12 15.6A3.6 3.6 0 1112 8.4a3.6 3.6 0 010 7.2z" /></svg>}
              />
              {onDownload && (
                <MenuItem
                  onClick={() => { setMenuOpen(false); onDownload() }}
                  label={t('sync.remote.download')}
                  icon={<svg viewBox="0 0 24 24" fill="currentColor" width={13} height={13}><path d="M19 9h-4V3H9v6H5l7 7 7-7zM5 18v2h14v-2H5z" /></svg>}
                />
              )}
            </motion.div>
          )}
        </AnimatePresence>,
        document.body,
      )}
    </motion.div>
  )
}

function PhoneGlyph() {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.8} strokeLinecap="round" className="h-4 w-4">
      <rect x="6.5" y="2.5" width="11" height="19" rx="2.5" />
      <path d="M11 18.5h2" />
    </svg>
  )
}
