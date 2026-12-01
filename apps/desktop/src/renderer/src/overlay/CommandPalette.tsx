import { Search } from 'lucide-react'
import { Fragment, useEffect, useMemo, useRef, useState } from 'react'
import { cx } from '@scbrowser/ui'
import { comboLabel, matchPalette, PALETTE_POPUP, shortcutLabel } from '@scbrowser/shared'

const ROW_HEIGHT = 36

export function CommandPalette({ x, y, recent, skills, hidden, keys }: { x: number; y: number; recent: string[]; skills: { id: string; name: string }[]; hidden: string[]; keys: Record<string, string> }) {
  const [query, setQuery] = useState('')
  const [selected, setSelected] = useState(0)
  const inputRef = useRef<HTMLInputElement>(null)
  const listRef = useRef<HTMLUListElement>(null)
  const byKeyboard = useRef(false)
  const commands = useMemo(() => matchPalette(query, { recent, skills, hidden }), [query, recent, skills, hidden])

  const close = () => void window.scbOverlay.invoke('overlay:palette-close')
  const run = (id: string | undefined) => {
    if (id) void window.scbOverlay.invoke('overlay:palette-run', id)
  }

  useEffect(() => {
    inputRef.current?.focus()
    window.addEventListener('blur', close)
    return () => window.removeEventListener('blur', close)
  }, [])

  // Only the keyboard scrolls the list: following the pointer would move rows out from under it.
  useEffect(() => {
    if (byKeyboard.current) listRef.current?.querySelector(`[data-item="${selected}"]`)?.scrollIntoView({ block: 'nearest' })
  }, [selected])
  // With the box empty, the commands used most lead, under their own heading.
  const favourites = query.trim() ? 0 : commands.filter((command) => recent.includes(command.id)).length

  return (
    <div
      role="dialog"
      aria-label="Command palette"
      className="sc-glass-strong sc-tooltip absolute flex flex-col overflow-hidden rounded-lg shadow-3"
      style={{ left: x, top: y, width: PALETTE_POPUP.width, height: PALETTE_POPUP.height }}
    >
      <Search aria-hidden size={15} strokeWidth={1.75} className="pointer-events-none absolute top-3.5 left-3.5 text-text-faint" />
      <input
        ref={inputRef}
        role="combobox"
        aria-expanded
        aria-label="Type a command"
        placeholder="Type a command"
        spellCheck={false}
        value={query}
        onChange={(e) => {
          setQuery(e.target.value)
          setSelected(0)
        }}
        onKeyDown={(e) => {
          if (e.key === 'Escape') close()
          if (e.key === 'Enter') run(commands[selected]?.id)
          if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
            e.preventDefault()
            byKeyboard.current = true
            if (commands.length > 0) {
              setSelected((selected + (e.key === 'ArrowDown' ? 1 : -1) + commands.length) % commands.length)
            }
          }
        }}
        className="h-11 shrink-0 border-b border-border bg-transparent pr-3 pl-10 text-md text-text outline-none placeholder:text-text-faint"
      />
      <ul ref={listRef} role="listbox" aria-label="Commands" className="sc-scroll-quiet min-h-0 flex-1 overflow-y-auto p-1">
        {commands.length === 0 && <li className="px-2.5 py-2 text-text-muted">No matching commands.</li>}
        {commands.map((command, index) => (
          <Fragment key={command.id}>
          {favourites > 0 && (index === 0 || index === favourites) && (
            <li role="presentation" className={cx('px-2.5 pb-1 text-2xs font-medium text-text-faint', index === 0 ? 'pt-1.5' : 'pt-2.5')}>
              {index === 0 ? 'Used often' : 'All commands'}
            </li>
          )}
          <li
            role="option"
            data-item={index}
            aria-selected={index === selected}
            style={{ height: ROW_HEIGHT }}
            // Rows sliding under a still pointer fire mouse events too; only real movement counts.
            onMouseMove={(e) => {
              if (e.movementX === 0 && e.movementY === 0) return
              byKeyboard.current = false
              setSelected(index)
            }}
            onClick={() => run(command.id)}
            className={cx('flex items-center justify-between rounded-lg px-2.5', index === selected && 'bg-accent-soft')}
          >
            <span className="min-w-0 truncate">{command.label}</span>
            {(() => {
              // The key as the person has it now, when it's one they can change.
              const platform = window.scbOverlay.platform
              const key = command.id in keys ? keys[command.id] && comboLabel(keys[command.id]!, platform) : command.shortcut && shortcutLabel(command.shortcut, platform)
              return key ? <kbd className="font-sans text-2xs text-text-faint">{key}</kbd> : null
            })()}
            {command.setting && <span className="text-2xs text-text-faint">Setting</span>}
            {command.ai && <span className="text-2xs text-text-faint">AI</span>}
          </li>
          </Fragment>
        ))}
      </ul>
    </div>
  )
}
