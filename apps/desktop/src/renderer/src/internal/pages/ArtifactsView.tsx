import { AppWindow, FileCode2, LayoutTemplate, Search, Shapes } from 'lucide-react'
import { useEffect, useState } from 'react'
import { cx, Input, Segmented } from '@scbrowser/ui'
import { calendarDaysBetween, type ArtifactSummary, type ProjectSummary } from '@scbrowser/shared'
import { api } from '../api'

type Kind = 'all' | ArtifactSummary['kind']
const KINDS: { value: Kind; label: string }[] = [
  { value: 'all', label: 'All' },
  { value: 'report', label: 'Reports' },
  { value: 'file', label: 'Files' },
  { value: 'app', label: 'Apps' }
]
const ICONS = { report: LayoutTemplate, file: FileCode2, app: AppWindow }
const KIND_NAMES = { report: 'Report', file: 'File', app: 'App' }

const when = (time: number) => {
  const days = calendarDaysBetween(time, Date.now())
  return days === 0 ? 'Today' : days === 1 ? 'Yesterday' : new Date(time).toLocaleDateString(undefined, { day: 'numeric', month: 'short' })
}

/** Opens what was made where it was made: the chat, with the report or file open beside it. Apps open in their own window. */
function open(artifact: ArtifactSummary) {
  if (artifact.kind === 'app') return void api().invoke('mini-apps:open', artifact.id.slice('app:'.length))
  const url = new URL('sc://assistant/')
  url.searchParams.set('chat', artifact.chatId!)
  url.searchParams.set('open', artifact.title)
  url.searchParams.set('kind', artifact.kind)
  location.href = url.href
}

/**
 * Everything the assistant has made, from every saved chat, as Claude's Artifacts page has it:
 * reports, files and pages kept as apps, newest first, each opening where it was made.
 */
export function ArtifactsView({ projects }: { projects: ProjectSummary[] }) {
  const [artifacts, setArtifacts] = useState<ArtifactSummary[] | null>(null)
  const [kind, setKind] = useState<Kind>('all')
  const [query, setQuery] = useState('')
  useEffect(() => void api().invoke('artifacts:list').then(setArtifacts), [])
  const words = query.toLowerCase().split(/\s+/).filter(Boolean)
  const shown = (artifacts ?? []).filter((one) => (kind === 'all' || one.kind === kind) && words.every((word) => `${one.title} ${one.preview} ${one.chatTitle ?? ''}`.toLowerCase().includes(word)))
  const counts = (value: Kind) => (artifacts ?? []).filter((one) => value === 'all' || one.kind === value).length

  return (
    <div className="sc-scroll-quiet min-h-0 flex-1 overflow-y-auto">
      <div className="mx-auto flex w-full max-w-232 flex-col gap-6 px-8 pt-6 pb-16">
        <header className="flex flex-col gap-1">
          <h1 className="text-xl font-semibold tracking-[-0.03em]">Artifacts</h1>
          <p className="text-sm text-text-muted">Reports, files and apps the assistant made in your chats, kept to find again.</p>
        </header>
        {artifacts && artifacts.length > 0 && (
          <div className="flex flex-wrap items-center gap-2">
            <label className="relative min-w-60 flex-1">
              <Search aria-hidden size={15} strokeWidth={1.75} className="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-text-faint" />
              <Input type="search" aria-label="Search artifacts" placeholder="Search artifacts" className="h-9 w-full pl-9" value={query} onChange={(e) => setQuery(e.target.value)} />
            </label>
            <Segmented<Kind> label="Kind" size="sm" fill={false} value={kind} onChange={setKind} options={KINDS.filter(({ value }) => value === 'all' || counts(value) > 0).map(({ value, label }) => [value, `${label} ${counts(value)}`])} />
          </div>
        )}
        {artifacts === null ? null : artifacts.length === 0 ? (
          <div className="flex flex-col items-center gap-2 rounded-lg border border-dashed border-border px-6 py-12 text-center">
            <Shapes aria-hidden size={18} strokeWidth={1.5} className="text-text-faint" />
            <p className="font-medium">Nothing made yet</p>
            <p className="max-w-96 text-xs text-text-muted">Ask the assistant for a report, a web page or a document, and it shows here once the chat is saved.</p>
          </div>
        ) : shown.length === 0 ? (
          <p className="px-1 text-sm text-text-muted">Nothing matches that.</p>
        ) : (
          <ul aria-label="Artifacts" className="grid grid-cols-3 gap-3 max-[1100px]:grid-cols-2 max-[700px]:grid-cols-1">
            {shown.map((artifact) => {
              const Icon = ICONS[artifact.kind]
              const project = projects.find((one) => one.id === artifact.project)
              return (
                <li key={artifact.id}>
                  <button type="button" onClick={() => open(artifact)} className="group flex h-full w-full flex-col overflow-hidden rounded-lg border border-border bg-surface text-left transition-colors hover:border-border-strong focus-visible:outline-2 focus-visible:outline-focus-ring">
                    {/* A page-like preview: the first words, faded at the foot. */}
                    <span aria-hidden className="relative h-24 overflow-hidden border-b border-border bg-bg px-3.5 pt-3 text-2xs leading-relaxed text-text-faint">
                      <span className={cx('line-clamp-5', artifact.kind === 'file' && 'font-mono')}>{artifact.preview || ' '}</span>
                      <span className="absolute inset-x-0 bottom-0 h-8 bg-linear-to-t from-bg to-transparent" />
                    </span>
                    <span className="flex flex-col gap-1 px-3.5 py-3">
                      <span className="flex items-center gap-2">
                        <Icon aria-hidden size={14} strokeWidth={1.75} className="shrink-0 text-text-muted" />
                        <span className="min-w-0 truncate text-sm font-medium">{artifact.title}</span>
                      </span>
                      <span className="truncate text-2xs text-text-faint">
                        {KIND_NAMES[artifact.kind]} · {when(artifact.updatedAt)}
                        {artifact.chatTitle && ` · ${artifact.chatTitle}`}
                        {project && ` · ${project.name}`}
                      </span>
                    </span>
                  </button>
                </li>
              )
            })}
          </ul>
        )}
      </div>
    </div>
  )
}
