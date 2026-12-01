import { ArrowDownToLine, Copy, File, FolderOpen, Pause, Play, SquareArrowOutUpRight, X } from 'lucide-react'
import { useEffect } from 'react'
import { cx } from '@scbrowser/ui'
import { DOWNLOADS_POPUP, downloadLine, downloadsPopupHeight, isPictureFile, type DownloadAction, type DownloadInfo, type DownloadsPopupState } from '@scbrowser/shared'

const act = (id: string, action: DownloadAction) => void window.scbOverlay.invoke('overlay:downloads-action', id, action)
const close = () => void window.scbOverlay.invoke('overlay:downloads-close')

const SMALL = 'grid size-7 shrink-0 place-items-center rounded-md text-text-muted transition-colors hover:bg-surface-active hover:text-text'

function Row({ download, preview }: { download: DownloadInfo; preview?: string }) {
  const running = download.state === 'progressing' || download.state === 'paused'
  const done = download.state === 'completed'
  const fraction = download.totalBytes > 0 ? Math.min(1, download.receivedBytes / download.totalBytes) : null
  return (
    <li
      className="group flex items-center gap-3 rounded-md px-2.5 hover:bg-surface-hover"
      style={{ height: DOWNLOADS_POPUP.row }}
      // A finished file can be dragged out, into a folder, an email or a chat.
      draggable={done}
      onDragStart={(e) => {
        e.preventDefault()
        void window.scbOverlay.invoke('overlay:downloads-drag', download.id)
      }}
    >
      <button
        type="button"
        disabled={!done}
        onClick={() => act(download.id, 'open')}
        title={done ? `Open ${download.filename}` : undefined}
        className="flex min-w-0 flex-1 items-center gap-3 text-left disabled:cursor-default"
      >
        <span aria-hidden className={cx('grid size-8 shrink-0 place-items-center overflow-hidden rounded-md border border-border', running ? 'bg-surface text-accent' : 'bg-bg text-text-muted')}>
          {running ? (
            <ArrowDownToLine size={15} strokeWidth={1.75} />
          ) : preview ? (
            <img src={preview} alt="" draggable={false} data-testid="download-preview" className={isPictureFile(download.filename) ? 'size-full object-cover' : 'size-5 object-contain'} />
          ) : (
            <File size={15} strokeWidth={1.75} />
          )}
        </span>
        <span className="flex min-w-0 flex-1 flex-col gap-1">
          <span className={cx('truncate text-sm', download.state === 'cancelled' || download.state === 'interrupted' ? 'text-text-muted line-through decoration-text-faint' : 'text-text')}>{download.filename}</span>
          {running && (
            <span role="progressbar" aria-label={`${download.filename} progress`} aria-valuemin={0} aria-valuemax={100} aria-valuenow={fraction === null ? undefined : Math.round(fraction * 100)} className="block h-1 overflow-hidden rounded-full bg-surface-active">
              <span className={cx('block h-full rounded-full', download.state === 'paused' ? 'bg-text-faint' : 'bg-accent', fraction === null && 'sc-indeterminate w-1/3')} style={fraction === null ? undefined : { width: `${Math.max(2, fraction * 100)}%` }} />
            </span>
          )}
          <span className="truncate text-2xs text-text-faint tabular-nums">{downloadLine(download)}</span>
        </span>
      </button>
      <span className="flex shrink-0 items-center">
        {running && (
          <button
            type="button"
            aria-label={`Open ${download.filename} when it's done`}
            aria-pressed={!!download.openWhenDone}
            title={download.openWhenDone ? 'Opens when it’s done' : 'Open when it’s done'}
            onClick={() => act(download.id, 'open-when-done')}
            className={cx(SMALL, download.openWhenDone ? 'bg-surface-active text-accent' : 'opacity-0 group-hover:opacity-100 focus-visible:opacity-100')}
          >
            <SquareArrowOutUpRight size={13} strokeWidth={1.75} />
          </button>
        )}
        {download.state === 'progressing' && (
          <button type="button" aria-label={`Pause ${download.filename}`} onClick={() => act(download.id, 'pause')} className={SMALL}>
            <Pause size={13} strokeWidth={2} />
          </button>
        )}
        {download.state === 'paused' && (
          <button type="button" aria-label={`Resume ${download.filename}`} onClick={() => act(download.id, 'resume')} className={SMALL}>
            <Play size={13} strokeWidth={2} />
          </button>
        )}
        {running && (
          <button type="button" aria-label={`Cancel ${download.filename}`} onClick={() => act(download.id, 'cancel')} className={SMALL}>
            <X size={14} strokeWidth={2} />
          </button>
        )}
        {done && isPictureFile(download.filename) && (
          <button type="button" aria-label={`Copy ${download.filename}`} title="Copy picture" onClick={() => act(download.id, 'copy-image')} className={cx(SMALL, 'opacity-0 group-hover:opacity-100 focus-visible:opacity-100')}>
            <Copy size={14} strokeWidth={1.75} />
          </button>
        )}
        {done && (
          <button type="button" aria-label={`Show ${download.filename} in its folder`} title="Show in folder" onClick={() => act(download.id, 'show')} className={cx(SMALL, 'opacity-0 group-hover:opacity-100 focus-visible:opacity-100')}>
            <FolderOpen size={14} strokeWidth={1.75} />
          </button>
        )}
        {download.state === 'interrupted' && (
          <button type="button" aria-label={`Remove ${download.filename} from the list`} onClick={() => act(download.id, 'remove')} className={SMALL}>
            <X size={14} strokeWidth={2} />
          </button>
        )}
      </span>
    </li>
  )
}

/**
 * The downloads panel under the toolbar's button, as in Firefox: it opens by itself when a download
 * starts, shows how each is going, and opens the file or its folder when done.
 */
export function DownloadsPanel({ popup, x, y }: { popup: DownloadsPopupState; x: number; y: number }) {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') close()
    }
    window.addEventListener('blur', close)
    window.addEventListener('keydown', onKey)
    return () => {
      window.removeEventListener('blur', close)
      window.removeEventListener('keydown', onKey)
    }
  }, [])
  const running = popup.items.filter((item) => item.state === 'progressing' || item.state === 'paused').length
  return (
    <div role="dialog" aria-label="Downloads" className="sc-glass-strong sc-tooltip absolute flex flex-col overflow-hidden rounded-lg shadow-3" style={{ left: x, top: y, width: DOWNLOADS_POPUP.width, height: downloadsPopupHeight(popup) }}>
      <header className="flex shrink-0 items-center gap-2 border-b border-border px-3.5" style={{ height: DOWNLOADS_POPUP.header }}>
        <span className="font-medium">Downloads</span>
        {running > 0 && <span className="text-xs text-text-faint">{running} in progress</span>}
        {popup.items.some((item) => item.state !== 'progressing' && item.state !== 'paused') && (
          <button type="button" onClick={() => void window.scbOverlay.invoke('overlay:downloads-clear')} className="ml-auto h-7 rounded-md px-2 text-xs text-text-muted transition-colors hover:bg-surface-active hover:text-text">
            Clear finished
          </button>
        )}
        <button type="button" aria-label="Close downloads" onClick={close} className={cx(SMALL, '-mr-1.5', !popup.items.some((item) => item.state !== 'progressing' && item.state !== 'paused') && 'ml-auto')}>
          <X size={14} strokeWidth={1.75} />
        </button>
      </header>
      {popup.items.length === 0 ? (
        <p className="flex flex-1 items-center justify-center px-6 text-center text-xs text-text-muted">Files you download show here with their progress.</p>
      ) : (
        <ul aria-label="Recent downloads" className="sc-scroll-quiet min-h-0 flex-1 overflow-y-auto p-1">
          {popup.items.map((download) => (
            <Row key={download.id} download={download} preview={popup.previews?.[download.id]} />
          ))}
        </ul>
      )}
      <button type="button" onClick={() => void window.scbOverlay.invoke('overlay:downloads-all')} className="flex shrink-0 items-center justify-center border-t border-border text-sm text-text-muted transition-colors hover:bg-surface-hover hover:text-text" style={{ height: DOWNLOADS_POPUP.footer }}>
        Show all downloads
      </button>
    </div>
  )
}
