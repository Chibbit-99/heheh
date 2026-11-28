import { cx } from '../cx'

/**
 * The one spinner: a thin ring with a teal arc, sized by `className` (12 px unless told). `inverse`
 * draws it in the text's own colour, for inside a filled button.
 */
export function Spinner({ label = 'Working', inverse = false, className }: { label?: string; inverse?: boolean; className?: string }) {
  return <span role="status" aria-label={label} className={cx('block size-3 shrink-0 animate-spin rounded-full border-2 motion-reduce:animate-none', inverse ? 'border-current/30 border-t-current' : 'border-border-strong border-t-accent', className)} />
}
