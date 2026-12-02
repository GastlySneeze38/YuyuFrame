import { useEffect, type RefObject } from 'react'

/**
 * Apparitions au défilement de la page Soutenir (`support.css`) : chaque
 * élément `[data-reveal]` sous `root` reçoit `data-in` quand il entre dans
 * l'écran, une seule fois, ce qui lance son animation CSS. Le
 * `IntersectionObserver` tient compte de la zone qui défile autour de la
 * page (son ancêtre `overflow-y-auto`) : rien à lui passer.
 *
 * Sans `IntersectionObserver`, tout est montré d'emblée.
 */
export function useReveal(root: RefObject<HTMLElement | null>) {
  useEffect(() => {
    const el = root.current
    if (!el) return
    const targets = Array.from(el.querySelectorAll<HTMLElement>('[data-reveal]'))
    if (typeof IntersectionObserver === 'undefined') {
      targets.forEach((t) => t.setAttribute('data-in', ''))
      return
    }
    const io = new IntersectionObserver(
      (entries) => {
        for (const e of entries) {
          if (!e.isIntersecting) continue
          e.target.setAttribute('data-in', '')
          io.unobserve(e.target)
        }
      },
      // Un peu avant le bas de l'écran : l'élément monte sous les yeux.
      { rootMargin: '0px 0px -8% 0px', threshold: 0.12 },
    )
    targets.forEach((t) => io.observe(t))
    return () => io.disconnect()
  }, [root])
}
