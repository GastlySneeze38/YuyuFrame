import { Fragment, useEffect, useRef, type CSSProperties, type ElementType } from 'react'

/**
 * Les effets de la page Soutenir (`support.css`).
 */

/**
 * Un titre qui monte mot à mot à son entrée dans l'écran. Les mots que
 * désigne `accent` portent le dégradé de l'accent (par défaut : ceux qui
 * contiennent un chiffre ou « € », le montant d'un titre). Le texte reste un
 * seul nœud pour les lecteurs d'écran (`aria-label`), les mots découpés sont
 * décoratifs.
 */
export function Words({
  as: Tag = 'h2',
  text,
  className = '',
  accent = (w) => /[\d€]/.test(w),
  delay = 0,
}: {
  as?: ElementType
  text: string
  className?: string
  accent?: (word: string) => boolean
  delay?: number
}) {
  // Espaces insécables comprises : « 454 € » reste un seul mot.
  const words = text.split(/ (?![€%])/)
  return (
    <Tag className={`da-words ${className}`} aria-label={text} data-reveal="text" style={{ '--d': `${delay}ms` } as CSSProperties}>
      {/* L'espace reste hors du masque du mot : dans un bloc en ligne qui
          coupe ce qui déborde, une espace finale est écrasée. */}
      {words.map((w, i) => (
        <Fragment key={i}>
          <span aria-hidden className="da-word">
            <span style={{ '--w': i } as CSSProperties} className={accent(w) ? 'da-accent-text' : undefined}>
              {w}
            </span>
          </span>
          {i < words.length - 1 && ' '}
        </Fragment>
      ))}
    </Tag>
  )
}

/**
 * Un halo de l'accent qui suit la souris dans `container`. La position est
 * écrite directement sur l'élément, et suit le pointeur avec un léger
 * retard (interpolation à chaque image) : un halo collé au curseur paraît
 * mécanique. Souris seulement ; rien sur un écran tactile.
 */
export function useSpotlight() {
  const container = useRef<HTMLElement | null>(null)
  const spot = useRef<HTMLDivElement | null>(null)
  useEffect(() => {
    const box = container.current
    const el = spot.current
    if (!box || !el || !window.matchMedia('(hover: hover) and (pointer: fine)').matches) return
    let tx = 0, ty = 0, x = 0, y = 0, raf = 0, running = false
    const loop = () => {
      x += (tx - x) * 0.12
      y += (ty - y) * 0.12
      el.style.transform = `translate3d(${x}px, ${y}px, 0)`
      if (Math.abs(tx - x) > 0.5 || Math.abs(ty - y) > 0.5) raf = requestAnimationFrame(loop)
      else running = false
    }
    const onMove = (e: PointerEvent) => {
      const r = box.getBoundingClientRect()
      tx = e.clientX - r.left
      ty = e.clientY - r.top
      if (!running) {
        running = true
        raf = requestAnimationFrame(loop)
      }
    }
    box.addEventListener('pointermove', onMove)
    return () => {
      box.removeEventListener('pointermove', onMove)
      cancelAnimationFrame(raf)
    }
  }, [])
  return { container, spot }
}
