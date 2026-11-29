import { useState, type ReactNode } from 'react'
import { PageHeader, PageHeaderSeparator } from '@/components/ui/PageHeader'
import backdrop from '@/assets/paid/redstone.webp'

/**
 * Le cadre des écrans réservés aux abonnés (2026-11-29).
 *
 * Ils se reconnaissent dès l'arrivée : en-tête doré, filet d'or, et une barre
 * latérale de navigation dont le fond est une image du jeu (sable et
 * redstone) sous un voile sombre. L'image vit là et seulement là : le
 * contenu reste sur le fond uni du launcher, pour que le texte garde tout son
 * contraste. Pas de cartes : le contenu se pose sur le fond, séparé par des
 * filets.
 *
 * Styles dans `index.css` (`.paid-*`), couleurs dans `.paid-scope` : un écran
 * payant de plus n'a qu'à s'envelopper dans ce composant.
 */
export function PaidScreen({
  title,
  subtitle,
  right,
  sidebar,
  children,
}: {
  title: string
  subtitle?: string
  /** À droite de l'en-tête : état… */
  right?: ReactNode
  /** La navigation de l'écran (`PaidSidebar`). */
  sidebar?: ReactNode
  children: ReactNode
}) {
  return (
    <div className="paid-scope relative flex h-full flex-col overflow-hidden bg-bg-primary text-txt-primary">
      <PageHeader>
        <PageHeaderSeparator />
        <div className="flex min-w-0 flex-1 items-center gap-3">
          <CrownMark />
          <div className="min-w-0">
            <h1 className="paid-title truncate text-[17px] font-black leading-[1.2] tracking-[-0.01em]">{title}</h1>
            {subtitle && <p className="mt-px truncate text-[11px] text-[rgb(var(--paid-light)/0.75)]">{subtitle}</p>}
          </div>
        </div>
        {right && <div className="flex shrink-0 items-center gap-3">{right}</div>}
      </PageHeader>
      <div className="paid-rule" />
      <div className="flex min-h-0 flex-1">
        {sidebar}
        <div className="min-h-0 min-w-0 flex-1">{children}</div>
      </div>
    </div>
  )
}

/** La marque des écrans payants, à côté du titre. */
function CrownMark() {
  return (
    <span className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-[rgb(var(--paid)/0.14)] text-[rgb(var(--paid))]">
      <svg viewBox="0 0 24 24" fill="currentColor" className="h-4 w-4">
        <path d="M3 7.5l4.5 3.5L12 4l4.5 7L21 7.5 19 18H5L3 7.5zM5 20h14v1.5H5z" />
      </svg>
    </span>
  )
}

export interface PaidNavItem<K extends string> {
  key: K
  label: string
  icon: ReactNode
  /** Petit nombre à droite du libellé (rouge si `hot`). */
  badge?: number
  hot?: boolean
}

/**
 * Navigation latérale repliable. Repliée, il ne reste que les icônes (le
 * libellé passe en bulle) ; le choix est gardé d'une visite à l'autre.
 */
export function PaidSidebar<K extends string>({
  items,
  active,
  onSelect,
  footer,
  storageKey,
  collapseLabel,
  expandLabel,
}: {
  items: PaidNavItem<K>[]
  active: K
  onSelect: (key: K) => void
  /** En bas de la barre (état de la sync…), masqué une fois repliée. */
  footer?: ReactNode
  storageKey: string
  collapseLabel: string
  expandLabel: string
}) {
  // Repliée tant qu'on ne l'a pas dépliée soi-même : le contenu d'abord.
  const [collapsed, setCollapsed] = useState(() => localStorage.getItem(storageKey) !== '0')
  const toggle = () => {
    setCollapsed((c) => {
      localStorage.setItem(storageKey, c ? '0' : '1')
      return !c
    })
  }

  return (
    <nav data-collapsed={collapsed} className="paid-sidebar relative flex shrink-0 flex-col overflow-hidden border-r border-[rgb(var(--paid)/0.14)]">
      {/* Le décor : l'image, puis un voile assez sombre pour que les
          libellés se lisent comme sur le fond uni. */}
      <div aria-hidden className="pointer-events-none absolute inset-0">
        <img src={backdrop} alt="" draggable={false} decoding="async" className="absolute inset-0 h-full w-full select-none object-cover object-[38%_50%]" />
        <div className="absolute inset-0 bg-[linear-gradient(180deg,rgb(10_10_13/0.72)_0%,rgb(10_10_13/0.86)_45%,rgb(10_10_13/0.95)_100%)]" />
      </div>

      <div className="relative flex min-h-0 flex-1 flex-col gap-1 px-3 py-4">
        {items.map((item) => {
          const on = item.key === active
          return (
            <button
              key={item.key}
              onClick={() => onSelect(item.key)}
              title={collapsed ? item.label : undefined}
              className={`paid-nav relative flex h-10 items-center gap-3 rounded-lg px-[11px] text-left ${
                on ? 'bg-[rgb(var(--paid)/0.16)] text-[rgb(var(--paid-light))]' : 'text-white/75 hover:bg-white/[0.06] hover:text-white'
              }`}
            >
              <span className={`flex h-[18px] w-[18px] shrink-0 items-center justify-center ${on ? 'text-[rgb(var(--paid))]' : ''}`}>{item.icon}</span>
              <span className="paid-fade min-w-0 flex-1 truncate text-[13px] font-semibold">{item.label}</span>
              {item.badge !== undefined && item.badge > 0 && (
                <span
                  className={`paid-fade shrink-0 rounded-md px-1.5 text-[10.5px] font-bold tabular-nums ${
                    item.hot ? 'bg-[rgb(var(--paid-hot)/0.2)] text-[rgb(var(--paid-hot))]' : 'bg-white/10 text-white/80'
                  }`}
                >
                  {item.badge}
                </span>
              )}
              {/* Repliée, un point remplace le nombre quand il faut regarder. */}
              {collapsed && item.hot && item.badge ? (
                <span className="absolute right-2 top-2 h-1.5 w-1.5 rounded-full bg-[rgb(var(--paid-hot))]" />
              ) : null}
            </button>
          )
        })}

        <div className="mt-auto flex flex-col gap-3">
          {footer && <div className="paid-fade px-[11px]">{footer}</div>}
          <button
            onClick={toggle}
            title={collapsed ? expandLabel : collapseLabel}
            className="paid-nav flex h-9 items-center gap-3 rounded-lg px-[11px] text-white/60 hover:bg-white/[0.06] hover:text-white"
          >
            <svg
              viewBox="0 0 24 24"
              fill="none"
              stroke="currentColor"
              strokeWidth={2}
              strokeLinecap="round"
              strokeLinejoin="round"
              className={`h-[18px] w-[18px] shrink-0 transition-transform duration-200 ease-[cubic-bezier(0.23,1,0.32,1)] ${collapsed ? 'rotate-180' : ''}`}
            >
              <path d="M15 18l-6-6 6-6" />
              <path d="M20 4v16" />
            </svg>
            <span className="paid-fade truncate text-[12px] font-semibold">{collapseLabel}</span>
          </button>
        </div>
      </div>
    </nav>
  )
}

/** Interrupteur aux couleurs des écrans payants. */
export function PaidSwitch({ checked, onChange, label }: { checked: boolean; onChange: () => void; label: string }) {
  return (
    <button role="switch" aria-checked={checked} aria-label={label} title={label} onClick={onChange} className="paid-switch">
      <span />
    </button>
  )
}
