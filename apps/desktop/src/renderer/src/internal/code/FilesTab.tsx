import { AtSign, ChevronRight, File, Folder, FolderOpen, Pin, PinOff, SquareArrowOutUpRight } from 'lucide-react'
import { useCallback, useEffect, useState } from 'react'
import { cx, IconButton, Spinner } from '@scbrowser/ui'
import type { CoderChange, CoderDirEntry } from '@scbrowser/shared'
import { api } from '../api'

/**
 * The project as a tree, as the Files view of Claude's desktop app: folders open in place, a dot on
 * what this session changed, and a click attaches a file to the message.
 */
export function FilesTab({ sessionId, changes, pins, onPin, onAttach, onOpenFile }: { sessionId: string; changes: CoderChange[]; pins: string[]; onPin: (path: string) => void; onAttach: (path: string) => void; onOpenFile: (path: string) => void }) {
  const [entries, setEntries] = useState<Record<string, CoderDirEntry[] | 'loading' | 'failed'>>({})
  const [open, setOpen] = useState<Set<string>>(new Set())
  const load = useCallback(
    (path: string) => {
      setEntries((current) => ({ ...current, [path]: current[path] && current[path] !== 'failed' ? current[path] : 'loading' }))
      void api()
        .invoke('coder:list-dir', sessionId, path)
        .then(
          (list) => setEntries((current) => ({ ...current, [path]: list })),
          () => setEntries((current) => ({ ...current, [path]: 'failed' }))
        )
    },
    [sessionId]
  )
  useEffect(() => {
    setEntries({})
    setOpen(new Set())
    load('')
  }, [load])
  const changed = new Set(changes.map((change) => change.path))
  const holdsChange = (dir: string) => changes.some((change) => change.path.startsWith(`${dir}/`))
  const toggle = (path: string) => {
    const next = new Set(open)
    if (next.has(path)) next.delete(path)
    else {
      next.add(path)
      load(path)
    }
    setOpen(next)
  }

  const level = (path: string, depth: number) => {
    const list = entries[path]
    if (list === 'loading' || list === undefined) return <Spinner label="Loading" className="my-1.5" />
    if (list === 'failed') return <p className="px-2 py-1 text-2xs text-danger">This folder couldn’t be read.</p>
    if (list.length === 0) return <p className="py-1 text-2xs text-text-faint" style={{ paddingLeft: 8 + depth * 12 }}>Empty</p>
    return (
      <ul role="group" className="flex flex-col">
        {list.map((entry) => (
          <li key={entry.path} role="treeitem" aria-expanded={entry.dir ? open.has(entry.path) : undefined}>
            <div className="group/file flex h-7 min-w-0 items-center rounded-md pr-0.5 hover:bg-surface-hover" style={{ paddingLeft: 4 + depth * 12 }}>
              <button
                type="button"
                title={entry.dir ? entry.path : `${entry.path}\nAttach it to your message`}
                onClick={() => (entry.dir ? toggle(entry.path) : onAttach(entry.path))}
                className="flex h-7 min-w-0 flex-1 items-center gap-1.5 text-left text-xs"
              >
                <ChevronRight aria-hidden size={12} strokeWidth={1.75} className={cx('shrink-0 text-text-faint transition-transform', !entry.dir && 'invisible', open.has(entry.path) && 'rotate-90')} />
                {entry.dir ? open.has(entry.path) ? <FolderOpen aria-hidden size={13} strokeWidth={1.75} className="shrink-0 text-text-faint" /> : <Folder aria-hidden size={13} strokeWidth={1.75} className="shrink-0 text-text-faint" /> : <File aria-hidden size={13} strokeWidth={1.75} className="shrink-0 text-text-faint" />}
                <span className={cx('min-w-0 truncate', entry.dir ? 'text-text' : 'font-mono text-2xs text-text')}>{entry.name}</span>
                {pins.includes(entry.path) && <Pin role="img" aria-label="Pinned" size={11} strokeWidth={1.75} className="shrink-0 text-text-muted" />}
                {(changed.has(entry.path) || (entry.dir && !open.has(entry.path) && holdsChange(entry.path))) && <span role="img" aria-label="Changed in this session" className="size-1.5 shrink-0 rounded-full bg-accent" />}
              </button>
              {!entry.dir && (
                <span className="flex shrink-0 opacity-0 group-hover/file:opacity-100 focus-within:opacity-100">
                  <IconButton size="sm" label={`Attach ${entry.name}`} onClick={() => onAttach(entry.path)}>
                    <AtSign size={12} strokeWidth={1.75} />
                  </IconButton>
                  <IconButton size="sm" label={pins.includes(entry.path) ? `Unpin ${entry.name}` : `Pin ${entry.name} to every message`} aria-pressed={pins.includes(entry.path)} onClick={() => onPin(entry.path)}>
                    {pins.includes(entry.path) ? <PinOff size={12} strokeWidth={1.75} /> : <Pin size={12} strokeWidth={1.75} />}
                  </IconButton>
                  <IconButton size="sm" label={`Open ${entry.name} in your editor`} onClick={() => onOpenFile(entry.path)}>
                    <SquareArrowOutUpRight size={12} strokeWidth={1.75} />
                  </IconButton>
                </span>
              )}
            </div>
            {entry.dir && open.has(entry.path) && level(entry.path, depth + 1)}
          </li>
        ))}
      </ul>
    )
  }

  return (
    <div role="region" aria-label="Files" className="flex flex-col gap-1 px-2 py-2.5">
      <p className="px-2 pb-1 text-2xs text-text-faint">Click a file to attach it to your message, or pin it to send it with every message. A dot marks what this session changed.</p>
      <div role="tree" aria-label="Project files">
        {level('', 0)}
      </div>
    </div>
  )
}
