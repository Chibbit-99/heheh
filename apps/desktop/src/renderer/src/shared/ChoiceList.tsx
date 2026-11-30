import { Check } from 'lucide-react'
import type { ReactNode } from 'react'
import { cx } from '@scbrowser/ui'

/**
 * A set of choices drawn one way everywhere, as theme.html draws lists: rows in one hairline box,
 * the chosen row on `surface-active` with a teal mark. Radios by default; `multiple` makes ticks.
 */
export function ChoiceList({ label, multiple = false, className, children }: { label: string; multiple?: boolean; className?: string; children: ReactNode }) {
  return (
    <div role={multiple ? 'group' : 'radiogroup'} aria-label={label} className={cx('flex flex-col divide-y divide-border rounded-lg border border-border bg-surface', className)}>
      {children}
    </div>
  )
}

/** The mark at a choice's start: a ring with a dot for one of several, a box with a tick for any of several. */
export function ChoiceMark({ on, multiple = false }: { on: boolean; multiple?: boolean }) {
  return (
    <span
      aria-hidden
      className={cx(
        'grid size-3.5 shrink-0 place-items-center border transition-colors',
        multiple ? 'rounded-[4px]' : 'rounded-full',
        on ? (multiple ? 'border-accent bg-accent text-on-accent' : 'border-accent') : 'border-border-strong bg-field'
      )}
    >
      {on && (multiple ? <Check size={10} strokeWidth={3} /> : <span className="size-1.5 rounded-full bg-accent" />)}
    </span>
  )
}

export function Choice({
  checked,
  label,
  note,
  disabled,
  multiple = false,
  trailing,
  onSelect
}: {
  checked: boolean
  label: ReactNode
  note?: ReactNode
  disabled?: boolean
  multiple?: boolean
  /** Something after the words, such as a field that goes with the choice. */
  trailing?: ReactNode
  onSelect: () => void
}) {
  return (
    <button
      type="button"
      role={multiple ? 'checkbox' : 'radio'}
      aria-checked={checked}
      disabled={disabled}
      onClick={onSelect}
      className={cx(
        'flex w-full min-w-0 items-start gap-3 px-3 py-2.5 text-left transition-colors first:rounded-t-[inherit] last:rounded-b-[inherit]',
        'focus-visible:outline-2 focus-visible:-outline-offset-2 focus-visible:outline-focus-ring disabled:opacity-55',
        checked ? 'bg-surface-active' : 'enabled:hover:bg-surface-hover'
      )}
    >
      <span className="pt-[3px]">
        <ChoiceMark on={checked} multiple={multiple} />
      </span>
      <span className="flex min-w-0 flex-1 flex-col gap-0.5">
        <span className={cx('text-sm', checked && 'font-medium')}>{label}</span>
        {note && <span className="text-xs text-text-muted">{note}</span>}
      </span>
      {trailing}
    </button>
  )
}
