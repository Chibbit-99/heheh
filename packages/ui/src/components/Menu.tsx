import { useCallback, useEffect, useRef, useState, type KeyboardEvent, type ReactNode, type RefObject } from 'react'
import { cx } from '../cx'

/** Closes something open when the pointer goes down outside `ref`, or on Escape. */
export function useDismiss(ref: RefObject<HTMLElement | null>, onClose: () => void, active = true) {
  useEffect(() => {
    if (!active) return
    const away = (event: MouseEvent) => {
      if (!ref.current?.contains(event.target as Node)) onClose()
    }
    const escape = (event: globalThis.KeyboardEvent) => {
      if (event.key !== 'Escape') return
      event.stopPropagation()
      onClose()
    }
    document.addEventListener('mousedown', away)
    document.addEventListener('keydown', escape, true)
    return () => {
      document.removeEventListener('mousedown', away)
      document.removeEventListener('keydown', escape, true)
    }
  }, [ref, onClose, active])
}

const ITEMS = '[role^="menuitem"]:not([disabled]),[role="option"]:not([aria-disabled="true"])'

/** Up and down (and Home and End) move between a menu's rows, wrapping round. */
export function menuKeys(event: KeyboardEvent<HTMLElement>) {
  if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) return
  const rows = [...event.currentTarget.querySelectorAll<HTMLElement>(ITEMS)]
  if (rows.length === 0) return
  event.preventDefault()
  const at = rows.indexOf(document.activeElement as HTMLElement)
  const next = event.key === 'Home' ? 0 : event.key === 'End' ? rows.length - 1 : event.key === 'ArrowDown' ? (at + 1) % rows.length : at <= 0 ? rows.length - 1 : at - 1
  rows[next]!.focus()
}

/** The floating box every menu and picker sits in: opaque, hairline edge, one shadow. */
export function MenuPanel({ label, role = 'menu', className, children }: { label: string; role?: 'menu' | 'dialog' | 'listbox'; className?: string; children: ReactNode }) {
  return (
    <div role={role} aria-label={label} tabIndex={-1} onKeyDown={menuKeys} className={cx('sc-glass-strong z-30 flex flex-col rounded-lg p-1 text-text shadow-3 outline-none', className)}>
      {children}
    </div>
  )
}

export interface MenuTriggerProps {
  'aria-haspopup': 'menu'
  'aria-expanded': boolean
  onClick: () => void
}

/**
 * A button and the menu it opens below or above it. Rows move with the arrow keys; Escape or a
 * click elsewhere closes it. Pass `open` and `onOpenChange` to open it from outside as well.
 */
export function Menu({
  label,
  trigger,
  align = 'start',
  placement = 'below',
  width = 'w-72',
  className,
  open: shown,
  onOpenChange,
  children
}: {
  label: string
  trigger: (props: MenuTriggerProps) => ReactNode
  align?: 'start' | 'end'
  placement?: 'below' | 'above'
  width?: string
  className?: string
  open?: boolean
  onOpenChange?: (open: boolean) => void
  children: (close: () => void) => ReactNode
}) {
  const [own, setOwn] = useState(false)
  const open = shown ?? own
  const ref = useRef<HTMLDivElement>(null)
  const panel = useRef<HTMLDivElement>(null)
  const set = useCallback(
    (next: boolean) => {
      setOwn(next)
      onOpenChange?.(next)
    },
    [onOpenChange]
  )
  const close = useCallback(() => set(false), [set])
  useDismiss(ref, close, open)
  // The panel takes focus so the arrow keys work at once, without ringing its first row.
  useEffect(() => {
    if (open) panel.current?.querySelector<HTMLElement>('[role="menu"],[role="dialog"]')?.focus({ preventScroll: true })
  }, [open])
  return (
    <div ref={ref} className={cx('relative', className)}>
      {trigger({ 'aria-haspopup': 'menu', 'aria-expanded': open, onClick: () => set(!open) })}
      {open && (
        <div ref={panel} className={cx('absolute z-30', placement === 'below' ? 'top-full mt-1' : 'bottom-full mb-1.5', align === 'start' ? 'left-0' : 'right-0')}>
          <MenuPanel label={label} className={cx(width, 'max-h-[min(28rem,70vh)] overflow-y-auto')}>
            {children(close)}
          </MenuPanel>
        </div>
      )}
    </div>
  )
}

/** One row: an optional icon, the words, a quieter line under them, and a tick when it's the chosen one. */
export function MenuItem({
  icon,
  label,
  hint,
  disabled,
  danger,
  checked,
  trailing,
  title,
  onClick
}: {
  icon?: ReactNode
  label: ReactNode
  hint?: ReactNode
  disabled?: boolean
  danger?: boolean
  /** Makes it one of a set of choices, ticked when chosen. */
  checked?: boolean
  trailing?: ReactNode
  title?: string
  onClick: () => void
}) {
  return (
    <button
      type="button"
      role={checked === undefined ? 'menuitem' : 'menuitemradio'}
      aria-checked={checked}
      disabled={disabled}
      title={title}
      onClick={onClick}
      className={cx(
        'flex min-h-8 w-full shrink-0 items-center gap-2.5 rounded-md px-2 py-1 text-left text-sm outline-none transition-colors',
        'enabled:hover:bg-surface-hover focus-visible:bg-surface-hover disabled:opacity-45',
        danger ? 'text-danger' : 'text-text'
      )}
    >
      {icon && <span className={cx('flex size-4 shrink-0 items-center justify-center', danger ? 'text-danger' : 'text-text-muted')}>{icon}</span>}
      <span className="flex min-w-0 flex-1 flex-col">
        <span className="truncate">{label}</span>
        {hint && <span className="text-2xs leading-snug text-text-faint">{hint}</span>}
      </span>
      {trailing}
      {checked && (
        <svg aria-hidden viewBox="0 0 16 16" className="size-3.5 shrink-0 text-accent">
          <path d="M3.5 8.5l3 3 6-7" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" />
        </svg>
      )}
    </button>
  )
}

/** A small heading over a group of rows. */
export const MenuLabel = ({ children }: { children: ReactNode }) => <p className="px-2 pt-2 pb-1 text-2xs font-medium text-text-faint">{children}</p>

export const MenuSeparator = () => <div role="separator" className="mx-1 my-1 h-px shrink-0 bg-border" />
