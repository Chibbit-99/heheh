import { Plus, X } from 'lucide-react'
import { isCodeChat, type ChatSummary } from '@scbrowser/shared'
import { Button, cx, IconButton } from '@scbrowser/ui'
import { useActivity } from './CodeSessions'

const folderName = (folder: string | undefined) => (folder ? (folder.split(/[\\/]/).filter(Boolean).at(-1) ?? folder) : 'No folder')

function ago(time: number): string {
  const minutes = Math.max(0, Math.round((Date.now() - time) / 60_000))
  if (minutes < 1) return 'just now'
  if (minutes < 60) return `${minutes} min ago`
  if (minutes < 60 * 24) return `${Math.round(minutes / 60)} h ago`
  return `${Math.round(minutes / (60 * 24))} d ago`
}

/**
 * Every Terra Code session at a glance, in three columns: the ones waiting for an answer, the ones
 * working, and the rest by when they last changed. For running several at once, as Claude's
 * desktop app and Conductor do; a card opens its session.
 */
export function SessionsBoard({ chats, onClose }: { chats: ChatSummary[]; onClose: () => void }) {
  const { running, waiting } = useActivity()
  const sessions = chats.filter((chat) => isCodeChat(chat.id) && !chat.archived).sort((a, b) => b.updatedAt - a.updatedAt)
  const columns: { title: string; hint: string; list: ChatSummary[]; tone: 'waiting' | 'running' | 'done' }[] = [
    { title: 'Needs you', hint: 'Waiting for your answer', list: sessions.filter((chat) => waiting.has(chat.id)), tone: 'waiting' },
    { title: 'Working', hint: 'Running now', list: sessions.filter((chat) => running.has(chat.id) && !waiting.has(chat.id)), tone: 'running' },
    { title: 'Recent', hint: 'Done, newest first', list: sessions.filter((chat) => !running.has(chat.id) && !waiting.has(chat.id)).slice(0, 24), tone: 'done' }
  ]
  return (
    <section aria-label="All sessions" className="absolute inset-0 z-50 flex flex-col bg-bg">
      <header className="flex h-11 shrink-0 items-center gap-2 border-b border-border px-4">
        <h2 className="text-sm font-medium">All sessions</h2>
        <span className="text-xs text-text-faint">{sessions.length} in all</span>
        <Button size="sm" className="ml-auto" onClick={() => (location.href = 'sc://assistant/?mode=code')}>
          <Plus aria-hidden size={13} strokeWidth={1.75} />
          New session
        </Button>
        <IconButton size="sm" label="Close the board" onClick={onClose}>
          <X size={14} strokeWidth={1.75} />
        </IconButton>
      </header>
      {sessions.length === 0 ? (
        <div className="flex flex-1 flex-col items-center justify-center gap-1.5 p-8 text-center">
          <p className="text-sm font-medium">No sessions yet</p>
          <p className="max-w-80 text-xs text-text-muted">Sessions you start show here, sorted into the ones that need you, the ones working and the rest.</p>
        </div>
      ) : (
      <div className="sc-scroll-quiet grid min-h-0 flex-1 grid-cols-3 gap-3 overflow-y-auto p-4 max-[900px]:grid-cols-1">
        {columns.map((column) => (
          <section key={column.title} aria-label={column.title} className="flex min-h-48 flex-col gap-2 rounded-lg border border-border bg-surface/50 p-2.5">
            <div className="flex items-baseline gap-2 px-1 pb-0.5">
              <h3 className="text-xs font-medium">{column.title}</h3>
              <span className="text-2xs text-text-faint tabular-nums">{column.list.length}</span>
              <span className="ml-auto text-2xs text-text-faint">{column.hint}</span>
            </div>
            {column.list.length === 0 && <p className="px-1 py-4 text-center text-2xs text-text-faint">None</p>}
            {column.list.map((chat) => (
              <a
                key={chat.id}
                href={`sc://assistant/?chat=${encodeURIComponent(chat.id)}`}
                className="group flex flex-col gap-1.5 rounded-md border border-border bg-surface px-3 py-2.5 transition-colors hover:border-border-strong"
              >
                <span className="flex items-start gap-2">
                  <span aria-hidden className={cx('mt-1.5 size-1.5 shrink-0 rounded-full', column.tone === 'waiting' ? 'bg-accent ring-2 ring-accent/25' : column.tone === 'running' ? 'animate-pulse bg-accent' : 'bg-border-strong')} />
                  <span className="line-clamp-2 min-w-0 flex-1 text-sm leading-snug">{chat.name ?? chat.title}</span>
                </span>
                <span className="flex min-w-0 items-center gap-1.5 pl-3.5 text-2xs text-text-faint">
                  <span className="truncate font-mono">{folderName(chat.folder)}</span>
                  <span aria-hidden>·</span>
                  <span className="shrink-0 tabular-nums">{ago(chat.updatedAt)}</span>
                </span>
              </a>
            ))}
          </section>
        ))}
      </div>
      )}
    </section>
  )
}
