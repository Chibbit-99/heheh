import type { ReactNode } from 'react'
import { cx } from '../cx'

/**
 * A quiet line that tells the person something about the page: a hairline box with a small icon,
 * an optional action at the end and an optional close. `problem` turns the icon and text red.
 */
export function Notice({ tone = 'info', icon, action, onClose, closeLabel = 'Close this note', className, children }: { tone?: 'info' | 'problem'; icon?: ReactNode; action?: ReactNode; onClose?: () => void; closeLabel?: string; className?: string; children: ReactNode }) {
  return (
    <div role={tone === 'problem' ? 'alert' : 'note'} className={cx('flex min-h-9 items-center gap-2.5 rounded-md border px-3 py-1.5 text-xs', tone === 'problem' ? 'border-danger/30 text-danger' : 'border-border text-text-muted', className)}>
      {icon && <span className={cx('flex shrink-0', tone === 'problem' ? 'text-danger' : 'text-text-faint')}>{icon}</span>}
      <span className="min-w-0 flex-1">{children}</span>
      {action && <span className="flex shrink-0 items-center gap-1 font-medium text-text">{action}</span>}
      {onClose && (
        <button type="button" aria-label={closeLabel} onClick={onClose} className="-mr-1 grid size-6 shrink-0 place-items-center rounded-md text-text-faint transition-colors hover:bg-surface-hover hover:text-text">
          <svg aria-hidden viewBox="0 0 16 16" className="size-3">
            <path d="M4 4l8 8M12 4l-8 8" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round" />
          </svg>
        </button>
      )}
    </div>
  )
}
