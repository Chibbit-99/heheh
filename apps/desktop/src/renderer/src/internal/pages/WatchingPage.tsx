import { Eye, RefreshCw, X } from 'lucide-react'
import { Fragment, useCallback, useEffect, useRef, useState } from 'react'
import { Button, cx, IconButton, Input, Select } from '@scbrowser/ui'
import { intervalLabel, wordChanges, WATCH_INTERVALS, type PageWatch, type WatchInterval, type WordChange } from '@scbrowser/shared'
import { api } from '../api'
import { EmptyState } from '../EmptyState'

type Watch = Omit<PageWatch, 'lastText'>

const hostOf = (url: string) => (URL.canParse(url) ? new URL(url).host.replace(/^www\./, '') : url)
const when = (time: number) => {
  const minutes = Math.round((Date.now() - time) / 60_000)
  if (minutes < 1) return 'just now'
  if (minutes < 60) return `${minutes} min ago`
  if (minutes < 1440) return `${Math.round(minutes / 60)} h ago`
  return new Date(time).toLocaleDateString(undefined, { day: 'numeric', month: 'short' })
}

/** The watched number over time, as a small line with its lowest and highest. */
function History({ watch }: { watch: Watch }) {
  const points = watch.history ?? []
  if (points.length < 2) return null
  const values = points.map((point) => point.value)
  const low = Math.min(...values)
  const high = Math.max(...values)
  const span = high - low || 1
  const first = points[0]!.at
  const width = Math.max(1, points.at(-1)!.at - first)
  const path = points.map((point, index) => `${index === 0 ? 'M' : 'L'}${(((point.at - first) / width) * 240).toFixed(1)},${(36 - ((point.value - low) / span) * 32).toFixed(1)}`).join(' ')
  const target = watch.target
  const targetY = target && target.value >= low && target.value <= high ? 36 - ((target.value - low) / span) * 32 : null
  const date = (time: number) => new Date(time).toLocaleDateString(undefined, { day: 'numeric', month: 'short' })
  return (
    <div className="flex items-center gap-4 text-xs text-text-muted">
      <svg role="img" aria-label={`From ${points[0]!.value} on ${date(first)} to ${points.at(-1)!.value} now, lowest ${low}, highest ${high}`} viewBox="0 0 240 40" className="h-10 w-60 shrink-0 overflow-visible">
        {targetY !== null && <line x1="0" x2="240" y1={targetY} y2={targetY} strokeDasharray="3 3" className="stroke-border-strong" />}
        <path d={path} fill="none" strokeWidth="1.75" strokeLinejoin="round" className="stroke-accent" />
        <circle cx={(((points.at(-1)!.at - first) / width) * 240).toFixed(1)} cy={(36 - ((points.at(-1)!.value - low) / span) * 32).toFixed(1)} r="2.5" className="fill-accent" />
      </svg>
      <div className="flex flex-col tabular-nums">
        <span>
          Lowest <span className="font-medium text-text">{low}</span> · highest <span className="font-medium text-text">{high}</span>
        </span>
        <span className="text-text-faint">
          {points.length} readings since {date(first)}
        </span>
      </div>
    </div>
  )
}

/** For a watched price or count: only say so when the number passes a figure. */
function NumberAlert({ watch, reload }: { watch: Watch; reload: () => void }) {
  const [direction, setDirection] = useState(watch.target?.direction ?? 'below')
  const [figure, setFigure] = useState(watch.target ? String(watch.target.value) : '')
  const save = (nextDirection: 'below' | 'above', text: string) => {
    const value = Number(text)
    const target = text.trim() && Number.isFinite(value) ? { direction: nextDirection, value } : null
    void api().invoke('watch:set-target', watch.id, target).then(reload)
  }
  return (
    <div className="flex flex-wrap items-center gap-2 text-xs text-text-muted">
      <span>
        Number on the page: <span className="font-medium text-text tabular-nums">{watch.value}</span>. Only tell me when it goes
      </span>
      <Select
        aria-label="Above or below"
        className="w-24"
        value={direction}
        onChange={(e) => {
          const next = e.target.value as 'below' | 'above'
          setDirection(next)
          if (figure.trim()) save(next, figure)
        }}
      >
        <option value="below">below</option>
        <option value="above">above</option>
      </Select>
      <Input aria-label="Target number" className="w-28" inputMode="decimal" placeholder="any change" value={figure} onChange={(e) => setFigure(e.target.value.replace(/[^\d.-]/g, ''))} onBlur={() => save(direction, figure)} onKeyDown={(e) => e.key === 'Enter' && e.currentTarget.blur()} />
      {watch.target && watch.hit && <span className="font-medium text-success">Reached</span>}
    </div>
  )
}

/**
 * What changed last time: a line that was edited shows once, its new words marked and the old ones
 * struck through; lines that came or went whole show as they were.
 */
function ChangedLines({ added, removed }: { added: string[]; removed: string[] }) {
  const pairs: { before: string; after: string; words: WordChange[] }[] = []
  const gone: string[] = []
  const fresh = [...added]
  for (const line of removed) {
    const at = fresh.findIndex((candidate) => wordChanges(line, candidate) !== null)
    if (at === -1) gone.push(line)
    else pairs.push({ before: line, after: fresh[at]!, words: wordChanges(line, fresh.splice(at, 1)[0]!)! })
  }
  return (
    <div aria-label="What changed" className="flex max-h-72 flex-col overflow-y-auto rounded-md border border-border text-xs leading-relaxed select-text">
      {pairs.map(({ words }, i) => (
        <div key={`p${i}`} className="border-l-2 border-border-strong px-2 py-1 text-text">
          {words.map((part, k) =>
            part.kind === 'same' ? (
              <span key={k}>{part.text}</span>
            ) : part.kind === 'added' ? (
              <ins key={k} className="sc-diff-add no-underline">
                {part.text}
              </ins>
            ) : (
              <Fragment key={k}>
                <del className="sc-diff-del">{part.text}</del>
                {/* Old and new side by side at a line's end need a space between them to read apart. */}
                {words[k + 1]?.kind === 'added' && !/\s$/.test(part.text) && ' '}
              </Fragment>
            )
          )}
        </div>
      ))}
      {gone.map((line, i) => (
        <div key={`r${i}`} className="border-l-2 border-danger px-2 py-1 text-text-muted line-through decoration-text-faint">
          {line}
        </div>
      ))}
      {fresh.map((line, i) => (
        <div key={`a${i}`} className="border-l-2 border-success px-2 py-1 text-text">
          {line}
        </div>
      ))}
    </div>
  )
}

function WatchCard({ watch, reload, focused = false }: { watch: Watch; reload: () => void; focused?: boolean }) {
  const [checking, setChecking] = useState(false)
  const [open, setOpen] = useState(watch.unseen || focused)
  const card = useRef<HTMLLIElement>(null)
  // From its notification: in view, opened, and seen.
  useEffect(() => {
    if (!focused) return
    card.current?.scrollIntoView({ block: 'center' })
    if (watch.unseen) void api().invoke('watch:seen', watch.id).then(reload)
  }, [focused]) // eslint-disable-line react-hooks/exhaustive-deps
  const changed = watch.added.length + watch.removed.length > 0
  return (
    <li ref={card} data-focused={focused || undefined} className={cx('flex flex-col gap-2 rounded-lg bg-surface p-3 shadow-1', focused && 'outline-2 outline-focus-ring')}>
      <div className="flex flex-wrap items-start gap-x-3 gap-y-2">
        <div className="min-w-0 flex-1 basis-56">
          <div className="flex items-center gap-2">
            {watch.unseen && <span aria-label="Changed" className="size-1.5 shrink-0 rounded-full bg-accent" />}
            <a href={watch.url} className="truncate font-medium" onClick={() => void api().invoke('watch:seen', watch.id)}>
              {watch.title || hostOf(watch.url)}
            </a>
          </div>
          <div className="truncate text-xs text-text-faint">
            {hostOf(watch.url)}
            {watch.selector && ' · one part of the page'}
            {' · '}
            {watch.changedAt ? `Changed ${when(watch.changedAt)}` : 'No changes yet'}
            {watch.lastCheckedAt && ` · Checked ${when(watch.lastCheckedAt)}`}
          </div>
          {watch.error && <div role="alert" className="text-xs text-danger">{watch.error}</div>}
        </div>
        <Select
          aria-label="How often to check"
          className="w-36 shrink-0"
          value={watch.everyMinutes}
          onChange={(e) => void api().invoke('watch:set-interval', watch.id, Number(e.target.value) as WatchInterval).then(reload)}
        >
          {WATCH_INTERVALS.map((minutes) => (
            <option key={minutes} value={minutes}>
              {intervalLabel(minutes)}
            </option>
          ))}
        </Select>
        <IconButton
          size="sm"
          label={checking ? 'Checking…' : 'Check now'}
          disabled={checking}
          onClick={() => {
            setChecking(true)
            void api()
              .invoke('watch:check', watch.id)
              .finally(() => {
                setChecking(false)
                reload()
              })
          }}
        >
          <RefreshCw size={12} strokeWidth={1.75} className={checking ? 'animate-spin' : undefined} />
        </IconButton>
        <IconButton size="sm" label="Stop watching" onClick={() => void api().invoke('watch:remove', watch.id).then(reload)}>
          <X size={12} strokeWidth={2} />
        </IconButton>
      </div>
      {watch.selector && typeof watch.value === 'number' && <NumberAlert watch={watch} reload={reload} />}
      {watch.selector && <History watch={watch} />}
      {watch.summary && <p className="text-text-muted select-text">{watch.summary}</p>}
      {changed && (
        <div className="flex flex-col gap-1">
          <button
            type="button"
            aria-expanded={open}
            className="self-start text-xs text-text-muted hover:text-text"
            onClick={() => {
              setOpen(!open)
              if (watch.unseen) void api().invoke('watch:seen', watch.id).then(reload)
            }}
          >
            {open ? 'Hide what changed' : 'Show what changed'}
          </button>
          {open && <ChangedLines added={watch.added} removed={watch.removed} />}
        </div>
      )}
    </li>
  )
}

/** Pages checked now and then for changes, with what changed last time. */
export function WatchingPage() {
  const [watches, setWatches] = useState<Watch[] | null>(null)
  const [focusedId] = useState(() => new URLSearchParams(location.search).get('watch'))
  const load = useCallback(() => void api().invoke('watch:list').then(setWatches), [])
  useEffect(() => {
    load()
    const refresh = () => document.visibilityState === 'visible' && load()
    document.addEventListener('visibilitychange', refresh)
    const timer = setInterval(load, 30_000)
    return () => {
      document.removeEventListener('visibilitychange', refresh)
      clearInterval(timer)
    }
  }, [load])
  if (!watches) return null
  const unseen = watches.filter((watch) => watch.unseen).length
  return (
    <>
      <div className="flex items-center justify-between gap-3">
        <p className="text-xs text-text-muted">
          scTerra loads each page out of sight now and then, and tells you when its words change. To watch one, right-click it and pick Watch for changes.
        </p>
        {unseen > 0 && (
          <Button className="shrink-0" onClick={() => void api().invoke('watch:seen', null).then(load)}>
            Mark all as seen
          </Button>
        )}
      </div>
      {watches.length === 0 && <EmptyState icon={Eye} title="Not watching anything yet">Handy for prices, stock, results and changelogs.</EmptyState>}
      <ul className="flex flex-col gap-2">
        {[...watches]
          .sort((a, b) => Number(b.unseen) - Number(a.unseen) || (b.changedAt ?? 0) - (a.changedAt ?? 0))
          .map((watch) => (
            <WatchCard key={watch.id} watch={watch} reload={load} focused={watch.id === focusedId} />
          ))}
      </ul>
    </>
  )
}
