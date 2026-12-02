import { useMemo, useState, type ReactNode } from 'react'
import { Reorder, useDragControls } from 'framer-motion'
import { Toggle } from '@/components/ui/Toggle'
import { useT } from '@/i18n'
import { NAV, NAV_TREE, RAIL_ICONS, parentOf, type NavDest } from './navCatalog'
import { entryKey, hasItem, useNavLayout, type NavEntry, type NavPrefs, type Zone } from '@/stores/useNavLayout'

/**
 * Les trois panneaux de la page « Personnaliser la barre »
 * (`pages/NavbarSettings.tsx`, 2026-12-02) — la vraie barre est affichée à
 * gauche de la page et se redessine à chaque geste :
 *
 * - `BarPanel` : la barre telle qu'elle est, ligne par ligne. On tire une
 *   ligne par sa poignée, on l'envoie en bas ou en haut, on la retire ; les
 *   titres de groupe se renomment sur place.
 * - `CatalogPanel` : tout ce qu'on peut ajouter, une carte par écran avec ses
 *   raccourcis en pastilles, et une recherche.
 * - `BehaviorPanel` : menu au survol et son délai, raccourcis en étiquettes,
 *   lignes serrées, pastilles.
 *
 * Tout s'applique tout de suite : il n'y a rien à enregistrer.
 */

function Glyph({ d, className = 'h-4 w-4' }: { d: string; className?: string }) {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.8} strokeLinecap="round" strokeLinejoin="round" className={`${className} flex-shrink-0`}>
      <path d={d} />
    </svg>
  )
}

/** Un panneau de la page : titre, phrase d'aide, contenu. */
export function Panel({ title, hint, action, children, className = '' }: {
  title: string
  hint?: string
  action?: ReactNode
  children: ReactNode
  className?: string
}) {
  return (
    <section className={`flex min-h-0 flex-col gap-4 rounded-2xl border border-line bg-bg-secondary p-5 ${className}`}>
      <div className="flex items-start justify-between gap-4">
        <div className="flex min-w-0 flex-col gap-1">
          <h2 className="text-[15px] font-bold text-white">{title}</h2>
          {hint && <p className="text-[12.5px] leading-relaxed text-[rgba(255,255,255,0.5)]">{hint}</p>}
        </div>
        {action}
      </div>
      {children}
    </section>
  )
}

// ── Ta barre ────────────────────────────────────────────────────────────────

export function BarPanel() {
  const t = useT()
  const top = useNavLayout((s) => s.top)
  const bottom = useNavLayout((s) => s.bottom)
  const addGroup = useNavLayout((s) => s.addGroup)

  return (
    <Panel title={t('navbar.editor.yourBar')} hint={t('navbar.editor.barHint')} className="h-full">
      <div className="soft-scroll -mr-3 flex min-h-0 flex-1 flex-col gap-5 overflow-y-auto pr-2">
        <ZoneList zone="top" label={t('navbar.editor.top')} entries={top} />
        <button
          onClick={() => addGroup(t('navbar.editor.groupPlaceholder'))}
          className="-mt-2 flex h-10 flex-shrink-0 items-center justify-center gap-2 rounded-xl border border-dashed border-line text-[12.5px] font-semibold text-[rgba(255,255,255,0.55)] transition-[background-color,color,transform] duration-150 hover:bg-[rgba(255,255,255,0.04)] hover:text-white active:scale-[0.98]"
        >
          <Glyph d={RAIL_ICONS.plus} />
          {t('navbar.editor.addGroup')}
        </button>
        <ZoneList zone="bottom" label={t('navbar.editor.bottom')} entries={bottom} />
      </div>
    </Panel>
  )
}

/** Un groupe : son titre et les écrans qui le suivent jusqu'au titre suivant. */
interface Block {
  head: NavEntry
  items: NavEntry[]
}

/** Découpe une zone en écrans d'avant le premier titre, puis en groupes. */
function split(entries: NavEntry[]): { lead: NavEntry[]; groups: Block[] } {
  const lead: NavEntry[] = []
  const groups: Block[] = []
  for (const e of entries) {
    if (e.kind === 'group') groups.push({ head: e, items: [] })
    else (groups.length ? groups[groups.length - 1].items : lead).push(e)
  }
  return { lead, groups }
}

/**
 * Une zone de la barre, rangée par groupes : tirer un titre de groupe
 * emporte tout le groupe ; les écrans se tirent à l'intérieur de leur
 * groupe, et changent de groupe par leurs flèches (un cran à la fois).
 *
 * Les valeurs données à `Reorder` sont les entrées du magasin elles-mêmes
 * (les titres pour les groupes) : leur identité ne change pas d'un rendu à
 * l'autre, ce que `Reorder` exige pendant un glissé.
 */
function ZoneList({ zone, label, entries }: { zone: Zone; label: string; entries: NavEntry[] }) {
  const t = useT()
  const setZone = useNavLayout((s) => s.setZone)
  const { lead, groups } = split(entries)
  const commit = (l: NavEntry[], g: Block[]) => setZone(zone, [...l, ...g.flatMap((b) => [b.head, ...b.items])])

  return (
    <div className="flex flex-shrink-0 flex-col gap-2">
      <span className="text-[11px] font-bold uppercase tracking-[0.12em] text-[rgba(255,255,255,0.4)]">{label}</span>
      {entries.length === 0 ? (
        <span className="rounded-xl border border-dashed border-line-soft px-4 py-4 text-center text-[12px] text-[rgba(255,255,255,0.4)]">
          {zone === 'top' ? t('navbar.editor.empty') : t('navbar.editor.emptyBottom')}
        </span>
      ) : (
        <div className="flex flex-col gap-3">
          {lead.length > 0 && <ItemList items={lead} onReorder={(v) => commit(v, groups)} />}
          <Reorder.Group
            axis="y"
            values={groups.map((g) => g.head)}
            onReorder={(heads) => commit(lead, heads.map((h) => groups.find((g) => g.head === h)!))}
            className="flex flex-col gap-3"
          >
            {groups.map((g, i) => (
              <GroupBlock
                key={entryKey(g.head)}
                block={g}
                onItems={(v) => commit(lead, groups.map((b, j) => (j === i ? { ...b, items: v } : b)))}
              />
            ))}
          </Reorder.Group>
        </div>
      )}
    </div>
  )
}

/** La poignée : six points bien ronds (au trait fin, elle ne se voyait pas). */
function Handle({ onStart, label }: { onStart: (e: React.PointerEvent) => void; label: string }) {
  return (
    <button
      onPointerDown={onStart}
      aria-label={label}
      title={label}
      className="flex h-9 w-7 flex-shrink-0 cursor-grab touch-none items-center justify-center rounded-lg text-[rgba(255,255,255,0.45)] transition-colors duration-150 hover:bg-[rgba(255,255,255,0.06)] hover:text-white active:cursor-grabbing"
    >
      <svg viewBox="0 0 24 24" fill="currentColor" className="h-4 w-4">
        {[6, 12, 18].flatMap((y) => [9, 15].map((x) => <circle key={`${x}-${y}`} cx={x} cy={y} r={1.6} />))}
      </svg>
    </button>
  )
}

/** Un groupe entier, déplaçable d'un bloc par la poignée de son titre. */
function GroupBlock({ block, onItems }: { block: Block; onItems: (v: NavEntry[]) => void }) {
  const t = useT()
  const controls = useDragControls()
  const remove = useNavLayout((s) => s.remove)
  const renameGroup = useNavLayout((s) => s.renameGroup)
  const head = block.head
  if (head.kind !== 'group') return null
  const label = head.label ?? (head.key ? t(`navbar.groups.${head.key}`) : '')

  return (
    <Reorder.Item
      value={head}
      dragListener={false}
      dragControls={controls}
      whileDrag={{ scale: 1.015, boxShadow: '0 20px 48px -16px rgba(0,0,0,0.9)', zIndex: 20 }}
      className="relative flex flex-col gap-1.5 rounded-2xl border border-line-soft bg-bg-secondary p-1.5"
    >
      <div className="group flex h-9 items-center gap-1.5 pr-1">
        <Handle onStart={(e) => controls.start(e)} label={t('navbar.editor.dragGroup')} />
        {/* Le titre se renomme sur place. */}
        <input
          value={label}
          onChange={(e) => renameGroup(head.uid, e.target.value.slice(0, 24))}
          placeholder={t('navbar.editor.groupPlaceholder')}
          aria-label={t('navbar.editor.groupPlaceholder')}
          className="h-8 min-w-0 flex-1 rounded-lg bg-transparent px-2 text-[11.5px] font-bold uppercase tracking-[0.12em] text-[rgba(255,255,255,0.6)] outline-none transition-colors duration-150 hover:bg-[rgba(255,255,255,0.04)] focus:bg-[rgba(255,255,255,0.06)] focus:text-white"
        />
        <RowAction onClick={() => remove(head)} label={t('navbar.editor.removeGroup')} icon={RAIL_ICONS.close} danger />
      </div>
      {block.items.length > 0 ? (
        <ItemList items={block.items} onReorder={onItems} />
      ) : (
        <span className="px-3 pb-2 text-[12px] text-[rgba(255,255,255,0.4)]">{t('navbar.editor.emptyGroup')}</span>
      )}
    </Reorder.Item>
  )
}

function ItemList({ items, onReorder }: { items: NavEntry[]; onReorder: (v: NavEntry[]) => void }) {
  return (
    <Reorder.Group axis="y" values={items} onReorder={onReorder} className="flex flex-col gap-1.5">
      {items.map((e) => <EntryRow key={entryKey(e)} entry={e} />)}
    </Reorder.Group>
  )
}

/** Un écran de la barre : se tire dans son groupe, change de groupe par ses flèches. */
function EntryRow({ entry }: { entry: NavEntry }) {
  const t = useT()
  const controls = useDragControls()
  const remove = useNavLayout((s) => s.remove)
  const step = useNavLayout((s) => s.step)
  const first = useNavLayout((s) => s.top[0] === entry)
  const last = useNavLayout((s) => s.bottom.length > 0 && s.bottom[s.bottom.length - 1] === entry)
  const dest: NavDest | undefined = entry.kind === 'item' ? NAV[entry.id] : undefined
  if (!dest) return null
  const parent = parentOf(dest.id)

  return (
    <Reorder.Item
      value={entry}
      dragListener={false}
      dragControls={controls}
      whileDrag={{ scale: 1.02, boxShadow: '0 14px 36px -12px rgba(0,0,0,0.8)', zIndex: 10 }}
      className="group relative flex h-12 items-center gap-2 rounded-xl border border-line-soft bg-bg-card pl-1 pr-1"
    >
      <Handle onStart={(e) => controls.start(e)} label={t('navbar.editor.drag')} />
      <span className="flex h-8 w-8 flex-shrink-0 items-center justify-center rounded-lg bg-[rgba(255,255,255,0.05)] text-[rgba(255,255,255,0.75)]">
        <Glyph d={dest.icon} />
      </span>
      <span className="flex min-w-0 flex-1 flex-col leading-tight">
        <span className="truncate text-[13.5px] font-semibold text-white">{t(`navbar.items.${dest.id}`)}</span>
        {/* Un raccourci dit de quel écran il vient. */}
        {parent && <span className="truncate text-[11.5px] text-[rgba(255,255,255,0.4)]">{t(`navbar.items.${parent.id}`)}</span>}
      </span>
      <RowAction onClick={() => step(entry, -1)} label={t('navbar.editor.moveUp')} icon={RAIL_ICONS.up} disabled={first} />
      <RowAction onClick={() => step(entry, 1)} label={t('navbar.editor.moveDown')} icon={RAIL_ICONS.down} disabled={last} />
      <RowAction onClick={() => remove(entry)} label={t('navbar.editor.remove')} icon={RAIL_ICONS.close} danger />
    </Reorder.Item>
  )
}

/** Les gestes d'une ligne : discrets, plus nets au survol de la ligne. */
function RowAction({ onClick, label, icon, danger = false, disabled = false }: { onClick: () => void; label: string; icon: string; danger?: boolean; disabled?: boolean }) {
  return (
    <button
      onClick={onClick}
      disabled={disabled}
      title={label}
      aria-label={label}
      className={`flex h-8 w-7 flex-shrink-0 items-center justify-center rounded-lg text-[rgba(255,255,255,0.3)] transition-[background-color,color,transform,opacity] duration-150 group-hover:text-[rgba(255,255,255,0.6)] enabled:active:scale-[0.92] disabled:pointer-events-none disabled:opacity-0 ${
        danger ? 'hover:!text-[#fca5a5] hover:bg-[rgba(239,68,68,0.15)]' : 'hover:!text-white hover:bg-[rgba(255,255,255,0.08)]'
      }`}
    >
      <Glyph d={icon} />
    </button>
  )
}

// ── Ajouter ─────────────────────────────────────────────────────────────────

export function CatalogPanel() {
  const t = useT()
  const [query, setQuery] = useState('')
  const q = query.trim().toLocaleLowerCase()

  // Un écran qui correspond garde tous ses raccourcis ; sinon seuls les
  // raccourcis qui correspondent restent, sous leur écran.
  const cards = useMemo(() => {
    const label = (d: NavDest) => t(`navbar.items.${d.id}`).toLocaleLowerCase()
    return NAV_TREE.map(({ dest, children }) => {
      if (!q || label(dest).includes(q)) return { dest, children, show: true }
      const kids = children.filter((c) => label(c).includes(q))
      return { dest, children: kids, show: kids.length > 0 }
    }).filter((c) => c.show)
  }, [q, t])

  return (
    <Panel
      // Dans une colonne qui défile : à sa hauteur naturelle, jamais tassé.
      className="flex-shrink-0"
      title={t('navbar.editor.add')}
      hint={t('navbar.editor.addHint')}
      action={
        <label className="relative flex w-56 flex-shrink-0 items-center">
          <span className="pointer-events-none absolute left-3 text-[rgba(255,255,255,0.4)]">
            <Glyph d="M11 18a7 7 0 100-14 7 7 0 000 14zM20 20l-4-4" />
          </span>
          <input
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder={t('navbar.editor.search')}
            className="h-9 w-full rounded-xl border border-line bg-bg-card pl-9 pr-3 text-[13px] text-white outline-none transition-colors duration-150 placeholder:text-[rgba(255,255,255,0.35)] focus:border-[rgb(var(--accent)/0.6)]"
          />
        </label>
      }
    >
      {cards.length === 0 ? (
        <p className="py-6 text-center text-[13px] text-[rgba(255,255,255,0.45)]">{t('navbar.editor.noResults')}</p>
      ) : (
        <div className="grid grid-cols-[repeat(auto-fill,minmax(230px,1fr))] gap-3">
          {cards.map(({ dest, children }) => (
            <ScreenCard key={dest.id} dest={dest} shortcuts={children} />
          ))}
        </div>
      )}
    </Panel>
  )
}

/** Une carte du catalogue : l'écran en tête, ses raccourcis en dessous. */
function ScreenCard({ dest, shortcuts }: { dest: NavDest; shortcuts: NavDest[] }) {
  const t = useT()
  return (
    <div className="flex flex-col gap-2 rounded-xl border border-line-soft bg-bg-card p-2">
      <AddRow dest={dest} strong />
      {shortcuts.length > 0 && (
        <div className="flex flex-col gap-0.5 border-t border-line-soft pt-2">
          <span className="px-2 pb-0.5 text-[10.5px] font-bold uppercase tracking-[0.12em] text-[rgba(255,255,255,0.35)]">{t('navbar.editor.shortcuts')}</span>
          {shortcuts.map((c) => <AddRow key={c.id} dest={c} />)}
        </div>
      )}
    </div>
  )
}

/** Un clic ajoute en haut de la barre ; déjà dedans, la ligne le dit. */
function AddRow({ dest, strong = false }: { dest: NavDest; strong?: boolean }) {
  const t = useT()
  const top = useNavLayout((s) => s.top)
  const bottom = useNavLayout((s) => s.bottom)
  const add = useNavLayout((s) => s.add)
  const inBar = hasItem({ top, bottom }, dest.id)
  return (
    <button
      onClick={() => add(dest.id)}
      disabled={inBar}
      title={inBar ? t('navbar.editor.added') : undefined}
      className={`flex items-center gap-2.5 rounded-lg px-2 text-left transition-[background-color,color,transform] duration-150 enabled:active:scale-[0.98] ${strong ? 'h-10' : 'h-8'} ${
        inBar ? 'text-[rgba(255,255,255,0.4)]' : 'text-[rgba(255,255,255,0.8)] hover:bg-[rgba(255,255,255,0.06)] hover:text-white'
      }`}
    >
      <Glyph d={dest.icon} />
      <span className={`min-w-0 flex-1 truncate ${strong ? 'text-[13.5px] font-semibold' : 'text-[12.5px]'}`}>{t(`navbar.items.${dest.id}`)}</span>
      <span
        className={`flex h-6 w-6 items-center justify-center rounded-md ${
          inBar ? 'text-[rgb(var(--accent-text))]' : 'bg-[rgba(255,255,255,0.06)] text-[rgba(255,255,255,0.6)]'
        }`}
      >
        <Glyph d={inBar ? RAIL_ICONS.check : RAIL_ICONS.plus} className="h-3.5 w-3.5" />
      </span>
    </button>
  )
}

// ── Comportement ────────────────────────────────────────────────────────────

export function BehaviorPanel() {
  const t = useT()
  const prefs = useNavLayout((s) => s.prefs)
  const setPref = useNavLayout((s) => s.setPref)

  return (
    <Panel title={t('navbar.editor.options')} className="flex-shrink-0">
      <div className="flex flex-col divide-y divide-[rgba(255,255,255,0.06)]">
        <PrefRow label={t('navbar.editor.flyout')} hint={t('navbar.editor.flyoutText')}>
          <Toggle checked={prefs.flyout} onChange={() => setPref('flyout', !prefs.flyout)} size="sm" />
        </PrefRow>
        <PrefRow label={t('navbar.editor.delay')} dim={!prefs.flyout}>
          <div className="flex gap-1 rounded-lg bg-[rgba(255,255,255,0.05)] p-0.5">
            {(['instant', 'normal', 'slow'] as NavPrefs['delay'][]).map((d) => (
              <button
                key={d}
                onClick={() => setPref('delay', d)}
                aria-pressed={prefs.delay === d}
                className={`h-7 rounded-md px-3 text-[12px] font-semibold transition-colors duration-150 ${prefs.delay === d ? 'bg-[rgba(255,255,255,0.12)] text-white' : 'text-[rgba(255,255,255,0.5)] hover:text-white'}`}
              >
                {t(`navbar.editor.delay_${d}`)}
              </button>
            ))}
          </div>
        </PrefRow>
        <PrefRow label={t('navbar.editor.subLinks')} hint={t('navbar.editor.subLinksText')}>
          <Toggle checked={prefs.subLinks} onChange={() => setPref('subLinks', !prefs.subLinks)} size="sm" />
        </PrefRow>
        <PrefRow label={t('navbar.editor.compact')}>
          <Toggle checked={prefs.compact} onChange={() => setPref('compact', !prefs.compact)} size="sm" />
        </PrefRow>
        <PrefRow label={t('navbar.editor.badges')}>
          <Toggle checked={prefs.badges} onChange={() => setPref('badges', !prefs.badges)} size="sm" />
        </PrefRow>
      </div>
    </Panel>
  )
}

function PrefRow({ label, hint, dim = false, children }: { label: string; hint?: string; dim?: boolean; children: ReactNode }) {
  return (
    <div className={`flex items-center justify-between gap-4 py-3 transition-opacity duration-150 first:pt-0 last:pb-0 ${dim ? 'pointer-events-none opacity-40' : ''}`}>
      <span className="flex min-w-0 flex-col gap-0.5">
        <span className="text-[13px] font-semibold text-white">{label}</span>
        {hint && <span className="text-[12px] leading-snug text-[rgba(255,255,255,0.45)]">{hint}</span>}
      </span>
      {children}
    </div>
  )
}

/** Revenir à la barre d'origine : la confirmation est dans le bouton. */
export function ResetButton() {
  const t = useT()
  const reset = useNavLayout((s) => s.reset)
  const [confirm, setConfirm] = useState(false)
  return (
    <button
      onClick={() => {
        if (!confirm) { setConfirm(true); return }
        reset()
        setConfirm(false)
      }}
      onBlur={() => setConfirm(false)}
      className={`h-10 rounded-xl px-4 text-[13px] font-semibold transition-[background-color,color,transform] duration-150 active:scale-[0.97] ${
        confirm ? 'bg-[rgba(239,68,68,0.15)] text-[#fca5a5]' : 'text-[rgba(255,255,255,0.6)] hover:bg-[rgba(255,255,255,0.06)] hover:text-white'
      }`}
    >
      {confirm ? t('navbar.editor.resetConfirm') : t('navbar.editor.reset')}
    </button>
  )
}
