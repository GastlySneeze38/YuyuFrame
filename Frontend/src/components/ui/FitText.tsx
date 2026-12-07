import { useLayoutEffect, useRef, type ReactNode } from 'react'

/** Les textes d'un même groupe, qui prennent tous la plus petite taille. */
const groups = new Map<string, Set<HTMLElement>>()

/** La taille qui fait tenir `el` sur une ligne, sans descendre sous `min`. */
function fittedSize(el: HTMLElement, min: number): number {
  el.style.fontSize = ''
  el.style.whiteSpace = 'nowrap'
  const base = parseFloat(getComputedStyle(el).fontSize)
  const avail = el.clientWidth
  const need = el.scrollWidth
  if (avail === 0 || need <= avail + 0.5) return base
  return Math.max(min, Math.floor(((base * avail) / need) * 10) / 10)
}

function apply(el: HTMLElement, size: number) {
  el.style.fontSize = `${size}px`
  el.style.whiteSpace = el.scrollWidth > el.clientWidth + 0.5 ? 'normal' : 'nowrap'
}

/**
 * Un texte d'une ligne qui rapetisse pour tenir dans sa place, au lieu de
 * passer à la ligne ou d'être coupé en « … » (2026-12-07 : boutons du premier
 * démarrage sur les petits téléphones, et les traductions plus longues).
 *
 * La taille de départ est celle des classes ; elle ne descend que du strict
 * nécessaire, jamais sous `min`. Si même à `min` le texte ne tient pas, il
 * passe à la ligne, équilibré, plutôt que d'être coupé ou de déborder.
 *
 * `group` : des textes côte à côte (deux boutons, deux onglets) prennent
 * tous la taille du plus serré, sinon l'un paraît plus gros que l'autre.
 *
 * Recalculé quand la place change (rotation, fenêtre) et une fois les
 * polices chargées. Écrit directement sur l'élément : aucun rendu React.
 */
export function FitText({ children, min = 11, group, className = '' }: {
  children: ReactNode
  /** Taille la plus petite acceptée, en pixels. */
  min?: number
  /** Nom partagé par les textes qui doivent avoir la même taille. */
  group?: string
  className?: string
}) {
  const ref = useRef<HTMLSpanElement>(null)

  useLayoutEffect(() => {
    const el = ref.current
    if (!el) return
    const members = group ? groups.get(group) ?? new Set<HTMLElement>() : new Set([el])
    if (group) {
      members.add(el)
      groups.set(group, members)
    }
    const fit = () => {
      const list = [...members].filter((m) => m.isConnected)
      const size = Math.min(...list.map((m) => fittedSize(m, min)))
      for (const m of list) apply(m, size)
    }
    fit()
    const observer = new ResizeObserver(fit)
    observer.observe(el.parentElement ?? el)
    let alive = true
    void document.fonts?.ready.then(() => { if (alive) fit() })
    return () => {
      alive = false
      observer.disconnect()
      if (group) {
        members.delete(el)
        if (members.size === 0) groups.delete(group)
      }
    }
  }, [children, min, group])

  return (
    <span ref={ref} className={`block max-w-full overflow-hidden [text-wrap:balance] ${className}`}>
      {children}
    </span>
  )
}
