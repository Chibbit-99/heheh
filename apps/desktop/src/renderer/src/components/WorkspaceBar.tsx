import { Plus } from 'lucide-react'
import { cx, IconButton } from '@scbrowser/ui'
import { useTabs } from '../state/tabs'

const POPUP_GAP = 8

/** One letter for each workspace. Right-click to rename one or switch its Focus Mode. */
export function WorkspaceBar({ direction, showAdd }: { direction: 'row' | 'column'; showAdd: boolean }) {
  const workspaces = useTabs((s) => s.workspaces)
  const active = useTabs((s) => s.activeWorkspace)
  const edit = (id: string | null, element: HTMLElement) => {
    const { left, top, bottom } = element.getBoundingClientRect()
    void window.scb.invoke('workspaces:edit', id, left, direction === 'row' ? top - 188 - POPUP_GAP : bottom + POPUP_GAP)
  }
  if (!showAdd && workspaces.length < 2) return null

  // With one workspace a letter in a box says little, so across the foot it shows the name.
  const single = workspaces.length === 1 && direction === 'row' ? workspaces[0]! : null
  return (
    <div role="toolbar" aria-label="Workspaces" className={cx('sc-no-drag flex shrink-0 items-center gap-0.5', direction === 'column' && 'flex-col')}>
      {single && (
        <button
          type="button"
          aria-pressed
          title={`${single.name}. Right-click to rename it or set its Focus Mode`}
          onClick={() => void window.scb.invoke('workspaces:switch', single.id)}
          onContextMenu={(e) => edit(single.id, e.currentTarget)}
          className="flex h-8 max-w-28 min-w-0 items-center gap-1.5 rounded-md px-2 text-xs font-medium text-text-muted transition-colors hover:bg-surface-hover hover:text-text focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-focus-ring"
        >
          <span aria-hidden className={cx('size-1.5 shrink-0 rounded-full', single.focus ? 'bg-accent' : 'bg-text-faint')} />
          <span className="truncate">{single.name}</span>
        </button>
      )}
      {!single && workspaces.map((workspace, index) => (
        <IconButton
          key={workspace.id}
          label={workspace.name}
          shortcut={index < 9 ? `Ctrl Alt ${index + 1}` : undefined}
          aria-pressed={workspace.id === active}
          className={cx('relative text-xs font-medium', workspace.id === active && 'bg-surface text-text shadow-1')}
          onClick={() => void window.scb.invoke('workspaces:switch', workspace.id)}
          onContextMenu={(e) => edit(workspace.id, e.currentTarget)}
        >
          {[...workspace.name][0]?.toUpperCase()}
          {workspace.focus && <span aria-hidden className="absolute top-1 right-1 size-1 rounded-full bg-accent" />}
        </IconButton>
      ))}
      {showAdd && (
        <IconButton label="New workspace" onClick={(e) => edit(null, e.currentTarget)}>
          <Plus size={14} strokeWidth={1.75} />
        </IconButton>
      )}
    </div>
  )
}
