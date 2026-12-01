import { ChevronDown, Eraser, RotateCw, Send, SquareTerminal } from 'lucide-react'
import { useCallback, useEffect, useRef, useState } from 'react'
import { Terminal } from '@xterm/xterm'
import { FitAddon } from '@xterm/addon-fit'
import '@xterm/xterm/css/xterm.css'
import { cx, IconButton } from '@scbrowser/ui'
import { terminalFileRefs } from '@scbrowser/shared'
import { api } from '../api'

const MIN_HEIGHT = 140
const HEIGHT_KEY = 'terra-code:terminal-height'
/** The last lines sent with "Send to Terra Code": enough for an error and what led to it. */
const SENT_LINES = 80

const savedHeight = () => {
  try {
    return Math.max(MIN_HEIGHT, Number(localStorage.getItem(HEIGHT_KEY)) || 260)
  } catch {
    return 260
  }
}

/** The page's colours, so the terminal suits light and dark like everything else. */
function themeColours() {
  const css = getComputedStyle(document.documentElement)
  const token = (name: string) => css.getPropertyValue(name).trim()
  return {
    background: token('--sc-bg'),
    foreground: token('--sc-text'),
    cursor: token('--sc-text'),
    cursorAccent: token('--sc-bg'),
    selectionBackground: token('--sc-accent-soft') || 'rgba(64, 160, 160, 0.25)'
  }
}

/**
 * A shell in the project folder, under the conversation, for watching a dev server or poking around
 * by hand (`!` runs one command; this stays). "Send to Terra Code" puts what it last printed in the box.
 */
export function TerminalDrawer({ onClose, onSend, onFileLink }: { onClose: () => void; onSend: (text: string) => void; onFileLink?: (path: string, line: number) => void }) {
  const holder = useRef<HTMLDivElement>(null)
  const term = useRef<Terminal | null>(null)
  const fit = useRef<FitAddon | null>(null)
  const session = useRef<string | null>(null)
  // Read by the link provider, which is set up once.
  const folderRef = useRef<string | null>(null)
  const fileLink = useRef(onFileLink)
  fileLink.current = onFileLink
  const [height, setHeight] = useState(savedHeight)
  const [info, setInfo] = useState<{ kind: 'pty' | 'script' | 'pipes'; folder: string } | null>(null)
  const [ended, setEnded] = useState<number | null | false>(false)
  const [problem, setProblem] = useState<string | null>(null)

  const start = useCallback(() => {
    const terminal = term.current
    if (!terminal) return
    setEnded(false)
    setProblem(null)
    void api()
      .invoke('coder:terminal-start', terminal.cols, terminal.rows)
      .then(
        (started) => {
          session.current = started.id
          folderRef.current = started.folder
          setInfo({ kind: started.kind, folder: started.folder })
          terminal.focus()
        },
        (error: Error) => setProblem(error.message.replace(/^.*Error: /, ''))
      )
  }, [])

  useEffect(() => {
    const terminal = new Terminal({ fontFamily: getComputedStyle(document.documentElement).getPropertyValue('--sc-font-mono').trim() || 'monospace', fontSize: 12.5, lineHeight: 1.25, cursorBlink: true, scrollback: 5000, allowProposedApi: false, theme: themeColours() })
    const fitter = new FitAddon()
    terminal.loadAddon(fitter)
    terminal.open(holder.current!)
    fitter.fit()
    term.current = terminal
    fit.current = fitter
    // `src/app.ts:12` and the like in what it prints are links that attach that file to the box.
    const links = terminal.registerLinkProvider({
      provideLinks: (y, callback) => {
        const text = terminal.buffer.active.getLine(y - 1)?.translateToString(true) ?? ''
        const found = folderRef.current ? terminalFileRefs(text, folderRef.current) : []
        callback(
          found.length === 0
            ? undefined
            : found.map((ref) => ({
                range: { start: { x: ref.start + 1, y }, end: { x: ref.end, y } },
                text: text.slice(ref.start, ref.end),
                activate: () => fileLink.current?.(ref.path, ref.line)
              }))
        )
      }
    })
    const typed = terminal.onData((data) => session.current && void api().invoke('coder:terminal-write', session.current, data))
    const sized = terminal.onResize(({ cols, rows }) => session.current && void api().invoke('coder:terminal-resize', session.current, cols, rows))
    const off = api().onTerminal((event) => {
      if (event.id !== session.current) return
      if (event.type === 'data') terminal.write(event.data)
      else {
        session.current = null
        setEnded(event.code)
      }
    })
    // Light and dark follow the page's own switch.
    const recolour = new MutationObserver(() => (terminal.options.theme = themeColours()))
    recolour.observe(document.documentElement, { attributes: true, attributeFilter: ['data-theme', 'class', 'style'] })
    const resize = new ResizeObserver(() => fitter.fit())
    resize.observe(holder.current!)
    start()
    return () => {
      links.dispose()
      typed.dispose()
      sized.dispose()
      off()
      recolour.disconnect()
      resize.disconnect()
      if (session.current) void api().invoke('coder:terminal-stop', session.current)
      terminal.dispose()
    }
  }, [start])

  /** The last lines on screen and above, without the blank ones at the end. */
  const printed = () => {
    const buffer = term.current?.buffer.active
    if (!buffer) return ''
    const lines: string[] = []
    for (let i = Math.max(0, buffer.length - SENT_LINES); i < buffer.length; i++) lines.push(buffer.getLine(i)?.translateToString(true) ?? '')
    while (lines.length && !lines.at(-1)!.trim()) lines.pop()
    return lines.join('\n').trim()
  }

  const drag = (event: React.PointerEvent) => {
    const startY = event.clientY
    const from = height
    const move = (e: PointerEvent) => setHeight(Math.max(MIN_HEIGHT, Math.min(innerHeight * 0.75, from + startY - e.clientY)))
    const up = () => {
      removeEventListener('pointermove', move)
      removeEventListener('pointerup', up)
      setHeight((last) => {
        try {
          localStorage.setItem(HEIGHT_KEY, String(Math.round(last)))
        } catch {
          // Remembered for next time only where storage works.
        }
        return last
      })
    }
    addEventListener('pointermove', move)
    addEventListener('pointerup', up)
  }

  return (
    <section aria-label="Terminal" className="relative flex shrink-0 flex-col border-t border-border bg-bg" style={{ height }}>
      <div role="separator" aria-orientation="horizontal" aria-label="Terminal height" onPointerDown={drag} className="absolute inset-x-0 -top-1 z-10 h-2 cursor-row-resize" />
      <header className="flex h-9 shrink-0 items-center gap-2 border-b border-border pr-1.5 pl-3 text-xs">
        <SquareTerminal aria-hidden size={13} strokeWidth={1.75} className="shrink-0 text-text-muted" />
        <span className="font-medium">Terminal</span>
        {info && <span className="min-w-0 truncate font-mono text-2xs text-text-faint">{info.folder.split(/[\\/]/).filter(Boolean).at(-1)}</span>}
        {info?.kind === 'pipes' && <span className="shrink-0 text-2xs text-text-faint">Basic: full-screen programs won’t draw here</span>}
        {ended !== false && <span className="shrink-0 text-2xs text-text-faint">Ended{ended ? ` with code ${ended}` : ''}</span>}
        <span className="ml-auto flex shrink-0 items-center gap-0.5">
          <button
            type="button"
            onClick={() => {
              const text = printed()
              if (text) onSend(`Here's what the terminal printed:\n\`\`\`\n${text}\n\`\`\`\n`)
            }}
            className="flex h-6 items-center gap-1.5 rounded-md px-2 text-text-muted transition-colors hover:bg-surface-hover hover:text-text"
          >
            <Send aria-hidden size={12} strokeWidth={1.75} />
            Send to Terra Code
          </button>
          <IconButton size="sm" label="Clear the terminal" onClick={() => term.current?.clear()}>
            <Eraser size={13} strokeWidth={1.75} />
          </IconButton>
          {ended !== false && (
            <IconButton size="sm" label="Start a new shell" onClick={start}>
              <RotateCw size={13} strokeWidth={1.75} />
            </IconButton>
          )}
          <IconButton size="sm" label="Close the terminal" shortcut="Ctrl `" onClick={onClose}>
            <ChevronDown size={14} strokeWidth={1.75} />
          </IconButton>
        </span>
      </header>
      {problem && (
        <p role="alert" className="px-3 py-2 text-xs text-danger">
          {problem}
        </p>
      )}
      <div ref={holder} aria-label="Terminal output" className={cx('min-h-0 flex-1 px-2 pt-1.5 [&_.xterm-viewport]:bg-transparent!', problem && 'hidden')} />
    </section>
  )
}
