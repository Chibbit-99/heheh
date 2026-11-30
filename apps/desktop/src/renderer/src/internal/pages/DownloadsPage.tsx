import { ArrowDownToLine, Download, File, FolderOpen, Pause, Pencil, Play, Sparkles, SquareArrowOutUpRight, X } from 'lucide-react'
import { useCallback, useEffect, useState } from 'react'
import { Button, cx, IconButton, Input } from '@scbrowser/ui'
import { downloadLine, type DownloadAction, type DownloadInfo } from '@scbrowser/shared'
import { api } from '../api'
import { EmptyState } from '../EmptyState'

const POLL_MS = 1000

/** Renaming a finished file in place, with an optional name suggested by the AI from its name and address. */
function RenameForm({ download, onDone }: { download: DownloadInfo; onDone: () => void }) {
  const dot = download.filename.lastIndexOf('.')
  const [name, setName] = useState(dot > 0 ? download.filename.slice(0, dot) : download.filename)
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const extension = dot > 0 ? download.filename.slice(dot) : ''
  const fail = (failure: Error) => setError(failure.message.replace(/^.*Error: /, ''))
  return (
    <form
      className="flex min-w-0 flex-1 flex-col gap-1"
      onSubmit={(e) => {
        e.preventDefault()
        if (!name.trim()) return
        void api().invoke('downloads:rename', download.id, `${name.trim()}${extension}`).then(onDone, fail)
      }}
    >
      <div className="flex items-center gap-1.5">
        <Input autoFocus aria-label={`New name for ${download.filename}`} className="min-w-0 flex-1" value={name} onChange={(e) => setName(e.target.value)} onKeyDown={(e) => e.key === 'Escape' && onDone()} />
        {extension && <span className="text-xs text-text-faint">{extension}</span>}
        <IconButton
          size="md"
          label="Suggest a name with AI"
          disabled={busy}
          onClick={() => {
            setBusy(true)
            setError(null)
            void api()
              .invoke('downloads:suggest-name', download.id)
              .then((suggested) => setName(suggested.slice(0, suggested.length - extension.length) || suggested), fail)
              .finally(() => setBusy(false))
          }}
        >
          <Sparkles size={14} strokeWidth={1.75} />
        </IconButton>
        <Button type="submit" variant="primary" disabled={!name.trim()}>
          Rename
        </Button>
        <Button variant="ghost" onClick={onDone}>
          Cancel
        </Button>
      </div>
      <span className={error ? 'text-xs text-danger' : 'text-xs text-text-faint'}>{error ?? (busy ? 'Asking your AI…' : 'The AI only sees the file’s name and address.')}</span>
    </form>
  )
}

export function DownloadsPage() {
  const [renaming, setRenaming] = useState<string | null>(null)
  const [downloads, setDownloads] = useState<DownloadInfo[]>([])

  const load = useCallback(() => void api().invoke('downloads:list').then(setDownloads), [])
  useEffect(() => {
    load()
    const timer = setInterval(load, POLL_MS)
    return () => clearInterval(timer)
  }, [load])

  const act = (id: string, action: DownloadAction) => void api().invoke('downloads:action', id, action).then(load)
  const running = (d: DownloadInfo) => d.state === 'progressing' || d.state === 'paused'

  if (downloads.length === 0) return <EmptyState icon={Download} title="No downloads yet">Files you download appear here, with their progress.</EmptyState>

  return (
    <>
      <div className="flex items-center justify-between gap-2">
        <span className="px-1 text-xs text-text-faint">
          {downloads.length} {downloads.length === 1 ? 'file' : 'files'}
          {downloads.some(running) && `, ${downloads.filter(running).length} in progress`}
        </span>
        <span className="flex items-center gap-1">
          <Button variant="ghost" size="sm" onClick={() => void api().invoke('browser:open', 'sc://settings/#browsing')}>
            Folders and rules
          </Button>
          <Button size="sm" disabled={downloads.every(running)} onClick={() => void api().invoke('downloads:clear').then(load)}>
            Clear finished
          </Button>
        </span>
      </div>
      {/* Rows in one box, as the panel under the toolbar's button draws them. */}
      <ul aria-label="Downloads" className="flex flex-col divide-y divide-border rounded-lg border border-border bg-surface">
        {downloads.map((d) => {
          const fraction = d.totalBytes > 0 ? Math.min(1, d.receivedBytes / d.totalBytes) : null
          const failed = d.state === 'cancelled' || d.state === 'interrupted'
          return (
            <li
              key={d.id}
              // A finished file can be dragged out into another app, as from Chrome's downloads.
              draggable={d.state === 'completed' && renaming !== d.id}
              onDragStart={(e) => {
                e.preventDefault()
                void api().invoke('downloads:drag', d.id)
              }}
              title={d.state === 'completed' ? 'Drag the file into another app' : undefined}
              className={cx('group flex min-h-16 items-center gap-3 px-3 py-2.5 first:rounded-t-[inherit] last:rounded-b-[inherit] hover:bg-surface-hover', d.state === 'completed' && 'cursor-grab active:cursor-grabbing')}
            >
              {renaming === d.id ? (
                <RenameForm
                  download={d}
                  onDone={() => {
                    setRenaming(null)
                    load()
                  }}
                />
              ) : (
                <>
                  <span aria-hidden className={cx('grid size-9 shrink-0 place-items-center rounded-md border border-border', running(d) ? 'bg-surface text-accent' : 'bg-bg text-text-muted')}>
                    {running(d) ? <ArrowDownToLine size={16} strokeWidth={1.75} /> : <File size={16} strokeWidth={1.75} />}
                  </span>
                  <div className="flex min-w-0 flex-1 flex-col gap-1">
                    <span className={cx('truncate', failed ? 'text-text-muted line-through decoration-text-faint' : 'font-medium')}>{d.filename}</span>
                    {running(d) && (
                      <span className="block h-1 overflow-hidden rounded-full bg-surface-active">
                        <span className={cx('block h-full rounded-full', d.state === 'paused' ? 'bg-text-faint' : 'bg-accent')} style={{ width: `${Math.max(2, (fraction ?? 0.3) * 100)}%` }} />
                      </span>
                    )}
                    <span className="truncate text-xs text-text-faint tabular-nums">{downloadLine(d)}</span>
                  </div>
                  {running(d) && (
                    <IconButton label={d.openWhenDone ? 'Opens when it’s done' : 'Open when it’s done'} aria-pressed={!!d.openWhenDone} className={d.openWhenDone ? 'bg-surface-active text-accent' : undefined} onClick={() => act(d.id, 'open-when-done')}>
                      <SquareArrowOutUpRight size={14} strokeWidth={1.75} />
                    </IconButton>
                  )}
                  {d.state === 'progressing' && (
                    <IconButton label="Pause" onClick={() => act(d.id, 'pause')}>
                      <Pause size={14} strokeWidth={2} />
                    </IconButton>
                  )}
                  {d.state === 'paused' && (
                    <IconButton label="Resume" onClick={() => act(d.id, 'resume')}>
                      <Play size={14} strokeWidth={2} />
                    </IconButton>
                  )}
                  {running(d) && (
                    <IconButton label="Cancel" onClick={() => act(d.id, 'cancel')}>
                      <X size={15} strokeWidth={2} />
                    </IconButton>
                  )}
                  {d.state === 'completed' && (
                    <span className="flex items-center gap-0.5 opacity-0 transition-opacity group-hover:opacity-100 group-focus-within:opacity-100">
                      <IconButton label="Rename" onClick={() => setRenaming(d.id)}>
                        <Pencil size={14} strokeWidth={1.75} />
                      </IconButton>
                      <IconButton label="Show in folder" onClick={() => act(d.id, 'show')}>
                        <FolderOpen size={14} strokeWidth={1.75} />
                      </IconButton>
                    </span>
                  )}
                  {d.state === 'completed' && (
                    <Button size="sm" onClick={() => act(d.id, 'open')}>
                      Open
                    </Button>
                  )}
                  {!running(d) && (
                    <IconButton label="Remove from list" className="opacity-0 transition-opacity group-hover:opacity-100 focus-visible:opacity-100" onClick={() => act(d.id, 'remove')}>
                      <X size={14} strokeWidth={1.75} />
                    </IconButton>
                  )}
                </>
              )}
            </li>
          )
        })}
      </ul>
    </>
  )
}
