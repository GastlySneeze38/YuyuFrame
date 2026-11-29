import { useMemo, useState } from 'react'
import { formatBytes } from '@/lib/format'
import { useT } from '@/i18n'
import type { SyncFile } from '@/types'

/**
 * Ce qui est réellement stocké sur le serveur, présenté comme l'explorateur
 * de fichiers de Windows 11 (2026-11-29) : une barre de chemin cliquable,
 * puis le contenu du dossier en liste — dossiers en haut, fichiers en bas —
 * avec leurs colonnes Nom, Type, Taille. Cliquer un dossier y entre.
 *
 * Aucune barre de défilement à elle : la liste prend sa hauteur et c'est le
 * panneau qui défile, une seule barre pour tout l'écran.
 */

interface Node {
  name: string
  /** Chemin complet, pour les clés React. */
  path: string
  size: number
  /** Fichiers contenus (récursivement) ; 1 pour un fichier. */
  files: number
  children: Map<string, Node>
  isDir: boolean
}

function build(files: SyncFile[]): Node {
  const root: Node = { name: '', path: '', size: 0, files: 0, children: new Map(), isDir: true }
  for (const file of files) {
    const parts = file.path.split('/')
    let node = root
    node.size += file.size
    node.files += 1
    parts.forEach((part, i) => {
      const leaf = i === parts.length - 1
      let next = node.children.get(part)
      if (!next) {
        next = { name: part, path: parts.slice(0, i + 1).join('/'), size: 0, files: 0, children: new Map(), isDir: !leaf }
        node.children.set(part, next)
      }
      next.size += file.size
      next.files += 1
      node = next
    })
  }
  return root
}

type SortKey = 'name' | 'type' | 'size'

function extension(name: string): string {
  const dot = name.lastIndexOf('.')
  return dot > 0 ? name.slice(dot + 1).toUpperCase() : ''
}

export function FileTree({ files, rootLabel }: { files: SyncFile[]; rootLabel: string }) {
  const t = useT()
  const root = useMemo(() => build(files), [files])
  const [path, setPath] = useState<string[]>([])
  const [query, setQuery] = useState('')
  const [sort, setSort] = useState<{ key: SortKey; desc: boolean }>({ key: 'name', desc: false })

  // Le dossier ouvert ; un chemin devenu invalide (contenu changé) retombe
  // sur la racine.
  const folder = useMemo(() => {
    let node = root
    for (const part of path) {
      const next = node.children.get(part)
      if (!next || !next.isDir) return root
      node = next
    }
    return node
  }, [root, path])

  const typeOf = (n: Node) => (n.isDir ? t('sync.explorer.folder') : extension(n.name) ? t('sync.explorer.file', { ext: extension(n.name) }) : t('sync.explorer.fileNoExt'))

  // Une recherche parcourt tout le dossier ouvert, sous-dossiers compris, et
  // ne montre que des fichiers (avec leur chemin relatif).
  const needle = query.trim().toLowerCase()
  const rows = useMemo(() => {
    let list: Node[]
    if (needle) {
      list = []
      const walk = (n: Node) => n.children.forEach((c) => (c.isDir ? walk(c) : c.path.toLowerCase().includes(needle) && list.push(c)))
      walk(folder)
    } else {
      list = [...folder.children.values()]
    }
    const dir = sort.desc ? -1 : 1
    const by = (a: Node, b: Node) =>
      sort.key === 'size' ? (a.size - b.size) * dir
      : sort.key === 'type' ? typeOf(a).localeCompare(typeOf(b)) * dir || a.name.localeCompare(b.name)
      : a.name.localeCompare(b.name, undefined, { numeric: true, sensitivity: 'base' }) * dir
    // Dossiers en haut, fichiers en bas, quel que soit le tri.
    return list.sort((a, b) => Number(b.isDir) - Number(a.isDir) || by(a, b))
    // `typeOf` ne dépend que de la langue, stable pour ces données.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [folder, needle, sort])

  const toggleSort = (key: SortKey) => setSort((s) => (s.key === key ? { key, desc: !s.desc } : { key, desc: key === 'size' }))
  const crumbs = [rootLabel, ...path]

  if (files.length === 0) {
    return <p className="py-4 text-[12.5px] text-txt-secondary">{t('sync.nothingStored')}</p>
  }

  return (
    <section className="flex flex-col">
      {/* ── Barre d'adresse ── (le titre est l'onglet au-dessus, `CloudTabs`) */}
      <div className="flex items-center gap-2 border-b border-white/[0.08] py-1.5">
        <button
          onClick={() => setPath((p) => p.slice(0, -1))}
          disabled={path.length === 0}
          title={t('sync.explorer.up')}
          className="flex h-7 w-7 shrink-0 items-center justify-center rounded-md text-white/80 transition-colors duration-150 hover:bg-white/[0.08] active:scale-[0.96] disabled:pointer-events-none disabled:opacity-30"
        >
          <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2} strokeLinecap="round" strokeLinejoin="round" className="h-4 w-4">
            <path d="M12 19V5M5 12l7-7 7 7" />
          </svg>
        </button>
        <nav className="flex min-w-0 flex-1 items-center overflow-hidden rounded-md bg-white/[0.05] px-1.5 py-1">
          <FolderIcon className="mx-1 h-4 w-4 shrink-0" />
          {crumbs.map((c, i) => {
            const last = i === crumbs.length - 1
            return (
              <span key={i} className={`flex items-center ${last ? 'min-w-0' : 'shrink-0'}`}>
                <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={2} strokeLinecap="round" className="mx-0.5 h-3 w-3 shrink-0 text-white/45">
                  <path d="M9 6l6 6-6 6" />
                </svg>
                <button
                  onClick={() => { setPath(path.slice(0, i)); setQuery('') }}
                  className={`truncate rounded px-1.5 py-0.5 text-[12.5px] transition-colors duration-150 hover:bg-white/[0.08] ${last ? 'font-semibold text-txt-primary' : 'text-txt-secondary'}`}
                >
                  {c}
                </button>
              </span>
            )
          })}
        </nav>
        <input
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder={t('sync.explorer.searchIn', { name: crumbs[crumbs.length - 1] })}
          className="h-[30px] w-52 shrink-0 rounded-md bg-white/[0.05] px-2.5 text-[12px] text-txt-primary outline-none ring-1 ring-transparent transition-shadow duration-150 placeholder:text-txt-secondary/70 focus:ring-[rgb(var(--paid,var(--accent))/0.6)]"
        />
      </div>

      {/* ── En-têtes de colonnes ── */}
      <div className="grid grid-cols-[minmax(0,1fr)_150px_90px] border-b border-white/[0.08] text-[11.5px] text-txt-secondary">
        <ColumnHead label={t('sync.explorer.name')} active={sort.key === 'name'} desc={sort.desc} onClick={() => toggleSort('name')} />
        <ColumnHead label={t('sync.explorer.type')} active={sort.key === 'type'} desc={sort.desc} onClick={() => toggleSort('type')} />
        <ColumnHead label={t('sync.explorer.size')} active={sort.key === 'size'} desc={sort.desc} onClick={() => toggleSort('size')} right />
      </div>

      {/* ── Contenu ── */}
      {rows.length === 0 ? (
        <p className="py-6 text-center text-[12.5px] text-txt-secondary">{needle ? t('sync.noFileMatches') : t('sync.explorer.empty')}</p>
      ) : (
        rows.map((n) => (
          <button
            key={n.path}
            onClick={() => n.isDir && (setPath(n.path.split('/')), setQuery(''))}
            className={`grid grid-cols-[minmax(0,1fr)_150px_90px] items-center rounded-[4px] text-left text-[12.5px] transition-colors duration-100 hover:bg-white/[0.06] ${n.isDir ? '' : 'cursor-default'}`}
          >
            <span className="flex min-w-0 items-center gap-2 px-2 py-[5px]">
              {n.isDir ? <FolderIcon className="h-4 w-4 shrink-0" /> : <FileIcon className="h-4 w-4 shrink-0" />}
              <span className="truncate text-txt-primary">{needle ? n.path.split('/').slice(path.length).join('/') : n.name}</span>
            </span>
            <span className="truncate px-2 text-txt-secondary">{n.isDir ? `${typeOf(n)} · ${t('sync.explorer.items', { count: n.files })}` : typeOf(n)}</span>
            <span className="px-2 text-right tabular-nums text-txt-secondary">{formatBytes(n.size)}</span>
          </button>
        ))
      )}
    </section>
  )
}

function ColumnHead({ label, active, desc, onClick, right }: { label: string; active: boolean; desc: boolean; onClick: () => void; right?: boolean }) {
  return (
    <button
      onClick={onClick}
      className={`flex items-center gap-1 px-2 py-1.5 transition-colors duration-150 hover:bg-white/[0.05] hover:text-txt-primary ${right ? 'justify-end' : ''} ${active ? 'text-txt-primary' : ''}`}
    >
      {label}
      <svg
        viewBox="0 0 24 24"
        fill="none"
        stroke="currentColor"
        strokeWidth={2.2}
        strokeLinecap="round"
        className={`h-3 w-3 transition-[opacity,transform] duration-150 ${active ? 'opacity-70' : 'opacity-0'} ${desc ? 'rotate-180' : ''}`}
      >
        <path d="M6 15l6-6 6 6" />
      </svg>
    </button>
  )
}

/// Le dossier jaune de l'explorateur, à l'or des écrans payants.
function FolderIcon({ className }: { className: string }) {
  return (
    <svg viewBox="0 0 24 24" className={className}>
      {/* Une variable CSS ne marche pas dans un attribut SVG : par `style`. */}
      <path d="M3 6.5A1.5 1.5 0 014.5 5h4.6l2 2H19.5A1.5 1.5 0 0121 8.5V18a1.5 1.5 0 01-1.5 1.5h-15A1.5 1.5 0 013 18z" style={{ fill: 'rgb(var(--paid, 245 200 115))' }} />
      <path d="M3 9h18v9a1.5 1.5 0 01-1.5 1.5h-15A1.5 1.5 0 013 18z" style={{ fill: 'rgb(var(--paid-light, 255 234 196))', opacity: 0.55 }} />
    </svg>
  )
}

function FileIcon({ className }: { className: string }) {
  return (
    <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={1.6} strokeLinejoin="round" className={`${className} text-white/70`}>
      <path d="M6 3h8l4 4v14H6z" />
      <path d="M14 3v4h4" />
    </svg>
  )
}
