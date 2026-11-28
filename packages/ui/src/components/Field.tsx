import { forwardRef, type InputHTMLAttributes, type ReactNode, type SelectHTMLAttributes, type TextareaHTMLAttributes } from 'react'
import { cx } from '../cx'

const control =
  'h-8 rounded-md border border-border bg-field px-2.5 text-sm text-text outline-none placeholder:text-text-faint ' +
  'focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-focus-ring'

export const Input = forwardRef<HTMLInputElement, InputHTMLAttributes<HTMLInputElement>>(function Input(
  { className, ...rest },
  ref
) {
  return <input ref={ref} spellCheck={false} className={cx(control, className)} {...rest} />
})

/** A text box of several lines, styled as `Input`. */
export const Textarea = forwardRef<HTMLTextAreaElement, TextareaHTMLAttributes<HTMLTextAreaElement>>(function Textarea(
  { className, ...rest },
  ref
) {
  return (
    <textarea
      ref={ref}
      className={cx(
        'min-h-16 resize-y rounded-md border border-border bg-field px-2.5 py-2 text-sm leading-relaxed text-text outline-none placeholder:text-text-faint',
        'focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-focus-ring',
        className
      )}
      {...rest}
    />
  )
})

export const Select = forwardRef<HTMLSelectElement, SelectHTMLAttributes<HTMLSelectElement>>(function Select(
  { className, ...rest },
  ref
) {
  return <select ref={ref} className={cx(control, 'sc-select', className)} {...rest} />
})

interface SwitchProps {
  checked: boolean
  onChange: (checked: boolean) => void
  label: string
  disabled?: boolean
}

export function Switch({ checked, onChange, label, disabled }: SwitchProps) {
  return (
    <button
      type="button"
      role="switch"
      aria-checked={checked}
      aria-label={label}
      disabled={disabled}
      onClick={() => onChange(!checked)}
      className={cx(
        'relative h-5 w-9 shrink-0 rounded-full transition-colors disabled:pointer-events-none',
        'focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-focus-ring',
        checked ? 'bg-accent' : 'bg-border-strong'
      )}
    >
      <span
        className={cx(
          'absolute top-0.5 left-0.5 size-4 rounded-full bg-surface shadow-1 transition-transform',
          checked && 'translate-x-4'
        )}
      />
    </button>
  )
}

interface CheckboxProps {
  checked: boolean
  onChange: (checked: boolean) => void
  /** What it's for, beside the box; also its accessible name. */
  children: ReactNode
  /** A quieter line under the label. */
  hint?: ReactNode
  disabled?: boolean
  className?: string
}

/**
 * theme.html's checkbox: a 16 px box with a hairline border, filled teal with a white tick once
 * checked. A real input underneath, so it takes the keyboard and Playwright's `check()`.
 */
export function Checkbox({ checked, onChange, children, hint, disabled, className }: CheckboxProps) {
  return (
    <label className={cx('flex min-w-0 items-start gap-2 text-xs text-text', disabled ? 'opacity-50' : 'cursor-pointer', className)}>
      <span className="relative mt-px grid size-4 shrink-0 place-items-center">
        <input
          type="checkbox"
          checked={checked}
          disabled={disabled}
          onChange={(e) => onChange(e.target.checked)}
          className={cx(
            'peer size-4 cursor-[inherit] appearance-none rounded-sm border border-border-strong bg-field transition-colors',
            'checked:border-accent checked:bg-accent',
            'focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-focus-ring'
          )}
        />
        <svg aria-hidden viewBox="0 0 16 16" className="pointer-events-none absolute hidden size-3 text-on-accent peer-checked:block">
          <path d="M3.5 8.5l3 3 6-7" fill="none" stroke="currentColor" strokeWidth="2.2" strokeLinecap="round" strokeLinejoin="round" />
        </svg>
      </span>
      <span className="flex min-w-0 flex-col gap-0.5">
        <span>{children}</span>
        {hint && <span className="text-2xs text-text-faint">{hint}</span>}
      </span>
    </label>
  )
}
