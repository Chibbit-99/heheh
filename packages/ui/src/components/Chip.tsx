import { forwardRef, type ButtonHTMLAttributes } from 'react'
import { cx } from '../cx'

/**
 * A small toggle under a message box (Web, Tabs, Act on page): a hairline chip that fills grey while
 * it's on. Teal stays for focus and progress, as in theme.html.
 */
export const Chip = forwardRef<HTMLButtonElement, ButtonHTMLAttributes<HTMLButtonElement> & { on: boolean; size?: 'sm' | 'md' }>(function Chip({ on, size = 'md', className, ...rest }, ref) {
  return (
    <button
      ref={ref}
      type="button"
      aria-pressed={on}
      className={cx(
        'flex shrink-0 items-center gap-1.5 rounded-md border text-xs transition-colors',
        'focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-focus-ring disabled:pointer-events-none disabled:opacity-50',
        size === 'md' ? 'h-7 px-2' : 'h-6 px-1.5',
        on ? 'border-border-strong bg-surface-active text-text' : 'border-border text-text-muted hover:bg-surface-hover hover:text-text',
        className
      )}
      {...rest}
    />
  )
})
