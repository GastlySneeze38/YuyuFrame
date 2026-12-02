import { useState } from 'react'
import { createPortal } from 'react-dom'
import { Reorder, useDragControls } from 'framer-motion'
import { ModalShell } from '@/components/ui/ModalShell'
import { Toggle } from '@/components/ui/Toggle'
import { useT } from '@/i18n'
import { NAV, NAV_TREE, RAIL_ICONS, type NavDest } from './navCatalog'
import { entryKey, hasItem, useNavLayout, type NavEntry, type NavPrefs, type Zone } from '@/stores/useNavLayout'

/**
 * L'éditeur de la barre de navigation du PC (2026-12-02), ouvert par le
 * crayon de l'en-tête du rail ou par un clic droit sur le rail.
 *
 * À gauche, la barre telle qu'elle est : le haut et le pied, chaque ligne se
 * déplace en la tirant par sa poignée, passe de l'autre côté ou se retire ;
 * les titres de groupe se renomment sur place. À droite, tout le catalogue
 * (`navCatalog.ts`), écrans et raccourcis : un clic ajoute. En dessous, le
 * comportement (menu au survol, son délai, raccourcis sous les écrans,
 * lignes serrées, pastilles).
 *
 * Chaque geste s'applique tout de suite : le rail, derrière la fenêtre, se
 * redessine en direct. Il n'y a donc rien à enregistrer ; « Revenir à la
 * barre d'origine » confirme sur le bouton lui-même.
 */
export function NavEditor({ onClose }: { onClose: () => void }) {
  const t = useT()
  const top = useNavLayout((s) => s.top)
  const bottom = useNavLayout((s) => s.bottom)
  const prefs = useNavLayout((s) => s.prefs)
  const { setZone, add, addGroup, setPref, reset } = useNavLayout.getState()
  const [confirmReset, setConfirmReset] = useState(false)

  // Dans `document.body` : rendue dans le rail, la fenêtre restait sous les
  // panneaux Mods et Packs de l'accueil (z-50), au-dessus du rail.
  return createPortal(
    <ModalShell title={t('navbar.editor.title')} onClose={onClose} maxWidth="max-w-4xl">
      <div className="grid min-h-0 grid-cols-[1fr_1fr] gap-5">
        {/* ── Ta barre ── */}
        <section className="flex min-h-0 flex-col gap-3">
          <h3 className="text-[12px] font-bold uppercase tracking-[0.12em] text-[rgba(255,255,255,0.45)]">{t('navbar.editor.yourBar')}</h3>
          <div className="flex max-h-[52vh] flex-col gap-4 overflow-y-auto pr-1 [scrollbar-width:thin]">
            <ZoneList zone="top" label={t('navbar.editor.top')} entries={top} onReorder={(v) => setZone('top', v)} />
            <button
              onClick={() => addGroup(t('navbar.editor.groupPlaceholder'))}
              className="-mt-2 flex h-9 items-center justify-center gap-2 rounded-xl border border-dashed border-line text-[12.5px] font-semibold text-[rgba(255,255,255,0.55)] transition-[background-color,color,transform] duration-150 hover:bg-[rgba(255,255,255,0.04)] hover:text-white active:scale-[0.98]"
            >
              <Glyph d={RAIL_ICONS.edit} />
              {t('navbar.editor.addGroup')}
            </button>
            <ZoneList zone="bottom" label={t('navbar.editor.bottom')} entries={bottom} onReorder={(v) => setZone('bottom', v)} />
          </div>
        </section>

        {/* ── Le catalogue ── */}
        <section className="flex min-h-0 flex-col gap-3">
          <h3 className="text-[12px] font-bold uppercase tracking-[0.12em] text-[rgba(255,255,255,0.45)]">{t('navbar.editor.add')}</h3>
          <div className="flex max-h-[52vh] flex-col gap-1 overflow-y-auto pr-1 [scrollbar-width:thin]">
            {NAV_TREE.map(({ dest, children }) => (
              <div key={dest.id} className="flex flex-col">
                <CatalogRow dest={dest} onAdd={() => add(dest.id)} />
                {children.map((c) => (
                  <CatalogRow key={`${dest.id}-${c.id}`} dest={c} child onAdd={() => add(c.id)} />
                ))}
              </div>
            ))}
          </div>
        </section>
      </div>

      {/* ── Comportement ── */}
      <section className="flex flex-col gap-1 border-t border-line-soft pt-4">
        <h3 className="pb-1 text-[12px] font-bold uppercase tracking-[0.12em] text-[rgba(255,255,255,0.45)]">{t('navbar.editor.options')}</h3>
        <div className="grid grid-cols-2 gap-x-6 gap-y-1">
          <PrefRow label={t('navbar.editor.flyout')} hint={t('navbar.editor.flyoutText')} on={prefs.flyout} onToggle={() => setPref('flyout', !prefs.flyout)} />
          <div className={`flex items-center justify-between gap-4 py-2 transition-opacity duration-150 ${prefs.flyout ? '' : 'pointer-events-none opacity-40'}`}>
            <span className="text-[13px] font-semibold text-white">{t('navbar.editor.delay')}</span>
            <div className="flex gap-1 rounded-lg bg-[rgba(255,255,255,0.05)] p-0.5">
              {(['instant', 'normal', 'slow'] as NavPrefs['delay'][]).map((d) => (
                <button
                  key={d}
                  onClick={() => setPref('delay', d)}
                  aria-pressed={prefs.delay === d}
                  className={`h-7 rounded-md px-2.5 text-[12px] font-semibold transition-colors duration-150 ${prefs.delay === d ? 'bg-[rgba(255,255,255,0.12)] text-white' : 'text-[rgba(255,255,255,0.5)] hover:text-white'}`}
                >
                  {t(`navbar.editor.delay_${d}`)}
                </button>
              ))}
            </div>
          </div>
          <PrefRow label={t('navbar.editor.subLinks')} hint={t('navbar.editor.subLinksText')} on={prefs.subLinks} onToggle={() => setPref('subLinks', !prefs.subLinks)} />
          <PrefRow label={t('navbar.editor.compact')} on={prefs.compact} onToggle={() => setPref('compact', !prefs.compact)} />
          <PrefRow label={t('navbar.editor.badges')} on={prefs.badges} onToggle={() => setPref('badges', !prefs.badges)} />
        </div>
      </section>

      <div className="flex items-center justify-between gap-3">
        <button
          onClick={() => {
            if (!confirmReset) { setConfirmReset(true); return }
            reset()
            setConfirmReset(false)
          }}
          onBlur={() => setConfirmReset(false)}
          className={`h-10 rounded-xl px-4 text-[13px] font-semibold transition-[background-color,color,transform] duration-150 active:scale-[0.97] ${confirmReset ? 'bg-[rgba(239,68,68,0.15)] text-[#fca5a5]' : 'text-[rgba(255,255,255,0.55)] hover:bg-[rgba(255,255,255,0.06)] hover:text-white'}`}
        >
          {confirmReset ? t('navbar.editor.resetConfirm') : t('navbar.editor.reset')}
        </button>
        <button
          onClick={onClose}
          className="h-10 rounded-xl bg-accent px-6 text-[13.5px] font-bold text-white transition-[background-color,transform] duration-150 hover:bg-accent-hover active:scale-[0.97]"
        >
          {t('navbar.editor.done')}
        </button>
      </div>
    </ModalShell>,
    document.body,
  )
}

function Glyph({ d }: { d: string }) {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.8} strokeLinecap="round" strokeLinejoin="round" className="h-4 w-4 flex-shrink-0">
      <path d={d} />
    </svg>
  )
}

/** Une zone de la barre (haut ou pied), rangée en la tirant. */
function ZoneList({ zone, label, entries, onReorder }: { zone: Zone; label: string; entries: NavEntry[]; onReorder: (v: NavEntry[]) => void }) {
  const t = useT()
  return (
    <div className="flex flex-col gap-1.5">
      <span className="text-[11.5px] font-semibold text-[rgba(255,255,255,0.4)]">{label}</span>
      {entries.length === 0 ? (
        <span className="rounded-xl border border-dashed border-line-soft px-3 py-3 text-[12px] text-[rgba(255,255,255,0.4)]">{t('navbar.editor.empty')}</span>
      ) : (
        <Reorder.Group axis="y" values={entries} onReorder={onReorder} className="flex flex-col gap-1">
          {entries.map((e) => <EntryRow key={entryKey(e)} entry={e} zone={zone} />)}
        </Reorder.Group>
      )}
    </div>
  )
}

function EntryRow({ entry, zone }: { entry: NavEntry; zone: Zone }) {
  const t = useT()
  const controls = useDragControls()
  const { remove, moveAcross, renameGroup } = useNavLayout.getState()
  const dest: NavDest | undefined = entry.kind === 'item' ? NAV[entry.id] : undefined
  if (entry.kind === 'item' && !dest) return null
  const groupLabel = entry.kind === 'group' ? entry.label ?? (entry.key ? t(`navbar.groups.${entry.key}`) : '') : ''

  return (
    <Reorder.Item
      value={entry}
      dragListener={false}
      dragControls={controls}
      className="group relative flex h-10 items-center gap-2 rounded-xl border border-line-soft bg-bg-secondary pl-1 pr-1.5"
      whileDrag={{ scale: 1.02, boxShadow: '0 12px 32px -12px rgba(0,0,0,0.7)', zIndex: 10 }}
    >
      <button
        onPointerDown={(e) => controls.start(e)}
        aria-label={t('navbar.editor.drag')}
        title={t('navbar.editor.drag')}
        className="flex h-8 w-6 cursor-grab touch-none items-center justify-center text-[rgba(255,255,255,0.3)] hover:text-white active:cursor-grabbing"
      >
        <Glyph d={RAIL_ICONS.grip} />
      </button>
      {entry.kind === 'item' && dest ? (
        <>
          <span className="text-[rgba(255,255,255,0.6)]"><Glyph d={dest.icon} /></span>
          <span className="min-w-0 flex-1 truncate text-[13px] font-medium text-white">{t(`navbar.items.${dest.id}`)}</span>
        </>
      ) : (
        // Un titre de groupe se renomme sur place.
        <input
          value={groupLabel}
          onChange={(e) => entry.kind === 'group' && renameGroup(entry.uid, e.target.value.slice(0, 24))}
          placeholder={t('navbar.editor.groupPlaceholder')}
          className="min-w-0 flex-1 rounded-md bg-transparent px-1 text-[11.5px] font-bold uppercase tracking-wider text-[rgba(255,255,255,0.6)] outline-none focus:bg-[rgba(255,255,255,0.05)]"
        />
      )}
      <button
        onClick={() => moveAcross(entry)}
        title={zone === 'top' ? t('navbar.editor.moveDown') : t('navbar.editor.moveUp')}
        aria-label={zone === 'top' ? t('navbar.editor.moveDown') : t('navbar.editor.moveUp')}
        className="flex h-7 w-7 items-center justify-center rounded-lg text-[rgba(255,255,255,0.4)] opacity-0 transition-[opacity,background-color,color] duration-150 hover:bg-[rgba(255,255,255,0.08)] hover:text-white group-hover:opacity-100 focus-visible:opacity-100"
      >
        <Glyph d={zone === 'top' ? RAIL_ICONS.down : RAIL_ICONS.up} />
      </button>
      <button
        onClick={() => remove(entry)}
        title={t('navbar.editor.remove')}
        aria-label={t('navbar.editor.remove')}
        className="flex h-7 w-7 items-center justify-center rounded-lg text-[rgba(255,255,255,0.4)] transition-[background-color,color] duration-150 hover:bg-[rgba(239,68,68,0.15)] hover:text-[#fca5a5]"
      >
        <Glyph d={RAIL_ICONS.close} />
      </button>
    </Reorder.Item>
  )
}

/** Une ligne du catalogue : un clic l'ajoute en haut de la barre. */
function CatalogRow({ dest, child = false, onAdd }: { dest: NavDest; child?: boolean; onAdd: () => void }) {
  const t = useT()
  const top = useNavLayout((s) => s.top)
  const bottom = useNavLayout((s) => s.bottom)
  const inBar = hasItem({ top, bottom }, dest.id)
  return (
    <button
      onClick={onAdd}
      disabled={inBar}
      title={inBar ? t('navbar.editor.added') : undefined}
      className={`flex h-9 items-center gap-2.5 rounded-xl pr-2 text-left transition-[background-color,color,transform] duration-150 enabled:active:scale-[0.98] ${child ? 'pl-9' : 'pl-3'} ${
        inBar ? 'text-[rgba(255,255,255,0.35)]' : 'text-[rgba(255,255,255,0.75)] hover:bg-[rgba(255,255,255,0.06)] hover:text-white'
      }`}
    >
      <Glyph d={dest.icon} />
      <span className={`min-w-0 flex-1 truncate ${child ? 'text-[12.5px]' : 'text-[13px] font-semibold'}`}>{t(`navbar.items.${dest.id}`)}</span>
      <span className={inBar ? 'text-[rgb(var(--accent-text))]' : 'text-[rgba(255,255,255,0.4)]'}>
        <Glyph d={inBar ? RAIL_ICONS.check : RAIL_ICONS.plus} />
      </span>
    </button>
  )
}

function PrefRow({ label, hint, on, onToggle }: { label: string; hint?: string; on: boolean; onToggle: () => void }) {
  return (
    <div className="flex items-center justify-between gap-4 py-2">
      <span className="flex min-w-0 flex-col">
        <span className="text-[13px] font-semibold text-white">{label}</span>
        {hint && <span className="text-[11.5px] leading-snug text-[rgba(255,255,255,0.45)]">{hint}</span>}
      </span>
      <Toggle checked={on} onChange={onToggle} size="sm" />
    </div>
  )
}
