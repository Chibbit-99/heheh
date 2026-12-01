import { CornerDownLeft, MessageSquareText, Search, type LucideIcon } from 'lucide-react'
import { useEffect, useMemo, useRef, useState } from 'react'
import { cx } from '@scbrowser/ui'
import type { MessageHit } from '@scbrowser/shared'

export interface PaletteEntry {
  id: string
  group: string
  label: string
  hint?: string
  icon: LucideIcon
  /** The keys that do the same, shown at the end of the row. */
  keys?: string
  disabled?: boolean
  run: () => void
}

/** Every word typed must appear in the row's label, hint or group. */
const matches = (entry: PaletteEntry, words: string[]) => {
  const text = `${entry.label} ${entry.hint ?? ''} ${entry.group}`.toLowerCase()
  return words.every((word) => text.includes(word))
}

/**
 * Terra Code's command palette (Ctrl Shift P), as in Claude's desktop app and editors: one box that
 * reaches every action, mode and session by typing a few letters. Enter runs the highlighted row.
 */
export function CodePalette({ entries, onClose, searchMessages, onOpenMessage }: { entries: PaletteEntry[]; onClose: () => void; /** What was said in earlier sessions, found as you type. */ searchMessages?: (query: string) => Promise<MessageHit[]>; onOpenMessage?: (hit: MessageHit) => void }) {
  const [query, setQuery] = useState('')
  const [selected, setSelected] = useState(0)
  const [hits, setHits] = useState<MessageHit[]>([])
  const list = useRef<HTMLUListElement>(null)
  // A moment after typing stops, so each key doesn't read every session.
  useEffect(() => {
    if (!searchMessages || query.trim().length < 2) return setHits([])
    let current = true
    const timer = setTimeout(() => void searchMessages(query).then((found) => current && setHits(found), () => undefined), 160)
    return () => {
      current = false
      clearTimeout(timer)
    }
  }, [query, searchMessages])
  const shown = useMemo(() => {
    const words = query.toLowerCase().split(/\s+/).filter(Boolean)
    const found: PaletteEntry[] = hits.map((hit, index) => ({
      id: `message:${hit.chatId}:${index}`,
      group: 'In earlier messages',
      label: hit.snippet,
      hint: `${hit.mine ? 'You' : 'Terra Code'}, in ${hit.title}`,
      icon: MessageSquareText,
      run: () => onOpenMessage?.(hit)
    }))
    return [...entries.filter((entry) => !entry.disabled && matches(entry, words)).slice(0, 60), ...found]
  }, [entries, query, hits, onOpenMessage])
  const at = Math.min(selected, Math.max(0, shown.length - 1))
  useEffect(() => {
    list.current?.querySelector<HTMLElement>(`[data-index="${at}"]`)?.scrollIntoView({ block: 'nearest' })
  }, [at])
  const run = (entry: PaletteEntry | undefined) => {
    if (!entry) return
    onClose()
    entry.run()
  }
  return (
    <div className="absolute inset-0 z-50 flex justify-center bg-bg/60 px-4 pt-[12vh]" onMouseDown={(e) => e.target === e.currentTarget && onClose()}>
      <div role="dialog" aria-modal="true" aria-label="Command palette" className="sc-glass-strong flex max-h-[min(30rem,70vh)] w-full max-w-xl flex-col overflow-hidden rounded-xl text-text shadow-3">
        <label className="flex h-12 shrink-0 items-center gap-2.5 border-b border-border px-4">
          <Search aria-hidden size={15} strokeWidth={1.75} className="shrink-0 text-text-faint" />
          <input
            autoFocus
            role="combobox"
            aria-expanded
            aria-controls="terra-palette-list"
            aria-label="Search actions and sessions"
            value={query}
            placeholder="Search actions, sessions and what was said"
            onChange={(e) => {
              setQuery(e.target.value)
              setSelected(0)
            }}
            onKeyDown={(e) => {
              if (e.key === 'Escape') {
                e.preventDefault()
                onClose()
              } else if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
                e.preventDefault()
                setSelected((at + (e.key === 'ArrowDown' ? 1 : -1) + shown.length) % Math.max(1, shown.length))
              } else if (e.key === 'Enter') {
                e.preventDefault()
                run(shown[at])
              }
            }}
            className="min-w-0 flex-1 bg-transparent text-sm outline-none placeholder:text-text-faint"
          />
          <kbd className="sc-kbd">Esc</kbd>
        </label>
        <ul ref={list} id="terra-palette-list" role="listbox" aria-label="Actions and sessions" className="sc-scroll-quiet min-h-0 flex-1 overflow-y-auto p-1.5">
          {shown.length === 0 && <li className="px-3 py-6 text-center text-xs text-text-faint">Nothing matches that.</li>}
          {shown.map((entry, index) => {
            const heading = index === 0 || shown[index - 1]!.group !== entry.group
            return (
              <li key={entry.id} role="presentation">
                {heading && <p className="px-2.5 pt-2 pb-1 text-2xs font-medium text-text-faint">{entry.group}</p>}
                <div
                  role="option"
                  data-index={index}
                  aria-selected={index === at}
                  onMouseEnter={() => setSelected(index)}
                  onMouseDown={(e) => {
                    e.preventDefault()
                    run(entry)
                  }}
                  className={cx('flex min-h-9 cursor-default items-center gap-2.5 rounded-md px-2.5 py-1 text-sm', index === at && 'bg-surface-hover')}
                >
                  <entry.icon aria-hidden size={14} strokeWidth={1.75} className="shrink-0 text-text-muted" />
                  <span className="min-w-0 flex-1 truncate">
                    {entry.label}
                    {entry.hint && <span className="text-xs text-text-faint"> · {entry.hint}</span>}
                  </span>
                  {entry.keys && (
                    <span className="flex shrink-0 gap-1">
                      {entry.keys.split(' ').map((key) => (
                        <kbd key={key} className="sc-kbd" data-mark={/^[^\w\s]$/.test(key) || undefined}>
                          {key}
                        </kbd>
                      ))}
                    </span>
                  )}
                  {index === at && !entry.keys && <CornerDownLeft aria-hidden size={13} strokeWidth={1.75} className="shrink-0 text-text-faint" />}
                </div>
              </li>
            )
          })}
        </ul>
      </div>
    </div>
  )
}
