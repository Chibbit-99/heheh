import { Archive, ArchiveRestore, ChevronRight, Ellipsis, FolderClosed, MessageSquarePlus, Pencil, Search, Settings, Shapes, SquareTerminal, Star, StarOff, Trash2, X, type LucideIcon } from 'lucide-react'
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import { cx, IconButton, MenuItem, MenuLabel, MenuPanel, MenuSeparator, useDismiss } from '@scbrowser/ui'
import { calendarDaysBetween, isCodeChat, type ChatSummary, type ProjectSummary } from '@scbrowser/shared'
import { api } from '../api'

export type AssistantSection = 'projects' | 'artifacts'

const dayLabel = (time: number) => {
  // By the calendar: a chat from last night is yesterday's, even a few hours on.
  const days = calendarDaysBetween(time, Date.now())
  return days === 0 ? 'Today' : days === 1 ? 'Yesterday' : days < 7 ? 'This week' : days < 31 ? 'This month' : 'Older'
}

/** A chat's own name, typed in place of its title. Empty gives it its first message back. */
function RenameField({ chat, onDone }: { chat: ChatSummary; onDone: (name: string | null | undefined) => void }) {
  const shown = chat.name ?? chat.title
  return (
    <input
      aria-label="Chat name"
      autoFocus
      defaultValue={shown}
      maxLength={80}
      onFocus={(e) => e.currentTarget.select()}
      onBlur={(e) => {
        const next = e.currentTarget.value.trim()
        onDone(next === shown ? undefined : next || null)
      }}
      onKeyDown={(e) => {
        if (e.key === 'Enter') e.currentTarget.blur()
        if (e.key === 'Escape') {
          e.currentTarget.value = shown
          e.currentTarget.blur()
        }
      }}
      className="h-7 min-w-0 flex-1 rounded-md border border-border-strong bg-field px-2 text-sm outline-none"
    />
  )
}

/**
 * A row's menu, placed against the window rather than the list, so the list's scrolling can't cut it
 * off: below the button, or above it near the bottom.
 */
function RowMenu({ label, anchor, onClose, children }: { label: string; anchor: HTMLElement; onClose: () => void; children: ReactNode }) {
  const ref = useRef<HTMLDivElement>(null)
  const [place, setPlace] = useState<{ top: number; left: number } | null>(null)
  useDismiss(ref, onClose)
  useLayoutEffect(() => {
    const at = anchor.getBoundingClientRect()
    const height = ref.current?.offsetHeight ?? 200
    const below = at.bottom + 4 + height < innerHeight - 8
    setPlace({ top: below ? at.bottom + 4 : Math.max(8, at.top - 4 - height), left: Math.max(8, Math.min(at.left, innerWidth - 232)) })
    ref.current?.querySelector<HTMLElement>('[role="menu"]')?.focus({ preventScroll: true })
  }, [anchor])
  return (
    <div ref={ref} className="fixed z-50" style={place ?? { visibility: 'hidden', top: 0, left: 0 }}>
      <MenuPanel label={label} className="w-56">
        {children}
      </MenuPanel>
    </div>
  )
}

function NavRow({ icon: Icon, label, active, onClick, trailing }: { icon: LucideIcon; label: string; active?: boolean; onClick: () => void; trailing?: ReactNode }) {
  return (
    <button
      type="button"
      aria-current={active ? 'page' : undefined}
      onClick={onClick}
      className={cx('flex h-8 w-full shrink-0 items-center gap-2.5 rounded-md px-2 text-left transition-colors', active ? 'bg-surface-active font-medium text-text' : 'text-text-muted hover:bg-surface-hover hover:text-text')}
    >
      <Icon aria-hidden size={15} strokeWidth={1.75} className="shrink-0" />
      <span className="min-w-0 flex-1 truncate">{label}</span>
      {trailing}
    </button>
  )
}

function ChatRow({ chat, current, projects, find, onDelete, onChanged }: { chat: ChatSummary; current: boolean; projects: ProjectSummary[]; find?: string; onDelete: (id: string) => void; onChanged: () => void }) {
  const [renaming, setRenaming] = useState(false)
  const [menu, setMenu] = useState<HTMLElement | null>(null)
  const flag = (patch: { pinned?: boolean; archived?: boolean; name?: string | null; project?: string | null }) => void api().invoke('chats:flag', chat.id, patch).then(onChanged)
  const project = projects.find((one) => one.id === chat.project)
  if (renaming)
    return (
      <li className="flex items-center rounded-md bg-surface-active px-1 py-0.5">
        <RenameField
          chat={chat}
          onDone={(name) => {
            setRenaming(false)
            if (name !== undefined) flag({ name })
          }}
        />
      </li>
    )
  return (
    <li className={cx('group relative flex items-center rounded-md transition-colors', current ? 'bg-surface-active' : 'hover:bg-surface-hover', menu && !current && 'bg-surface-hover')}>
      <a
        // Found by what was said, it opens on the message that matched (`find`).
        href={`sc://assistant/?chat=${encodeURIComponent(chat.id)}${find ? `&find=${encodeURIComponent(find)}` : ''}`}
        aria-current={current ? 'page' : undefined}
        title={project ? `${chat.title} · ${project.name}` : isCodeChat(chat.id) ? `Terra Code: ${chat.title}` : chat.title}
        className={cx('flex h-8 min-w-0 flex-1 items-center gap-2 px-2 group-hover:pr-8 group-focus-within:pr-8', menu && 'pr-8', current ? 'font-medium text-text' : 'text-text-muted group-hover:text-text')}
      >
        {isCodeChat(chat.id) && <SquareTerminal aria-label="Terra Code" size={13} strokeWidth={1.75} className="shrink-0 text-text-faint" />}
        <span className="min-w-0 flex-1 truncate">{chat.title}</span>
        {project && <FolderClosed aria-label={`In ${project.name}`} size={12} strokeWidth={1.75} className="shrink-0 text-text-faint group-hover:hidden" />}
      </a>
      <span className={cx('absolute right-1 flex items-center transition-opacity group-focus-within:opacity-100 group-hover:opacity-100', menu ? 'opacity-100' : 'opacity-0')}>
        <IconButton size="sm" label="Chat options" aria-haspopup="menu" aria-expanded={!!menu} className="size-6!" onClick={(e) => setMenu(menu ? null : e.currentTarget)}>
          <Ellipsis size={14} strokeWidth={1.75} />
        </IconButton>
      </span>
      {menu && (
        <RowMenu label={`Options for ${chat.title}`} anchor={menu} onClose={() => setMenu(null)}>
          <MenuItem
            icon={chat.pinned ? <StarOff size={14} strokeWidth={1.75} /> : <Star size={14} strokeWidth={1.75} />}
            label={chat.pinned ? 'Unstar' : 'Star'}
            onClick={() => {
              setMenu(null)
              flag({ pinned: !chat.pinned })
            }}
          />
          <MenuItem
            icon={<Pencil size={14} strokeWidth={1.75} />}
            label="Rename chat"
            onClick={() => {
              setMenu(null)
              setRenaming(true)
            }}
          />
          {!isCodeChat(chat.id) && projects.length > 0 && (
            <>
              <MenuSeparator />
              <MenuLabel>Project</MenuLabel>
              <div className="sc-scroll-quiet flex max-h-40 flex-col overflow-y-auto">
                <MenuItem
                  label="None"
                  checked={!chat.project}
                  onClick={() => {
                    setMenu(null)
                    flag({ project: null })
                  }}
                />
                {projects.map((one) => (
                  <MenuItem
                    key={one.id}
                    label={one.name}
                    checked={chat.project === one.id}
                    onClick={() => {
                      setMenu(null)
                      flag({ project: one.id })
                    }}
                  />
                ))}
              </div>
            </>
          )}
          <MenuSeparator />
          <MenuItem
            icon={chat.archived ? <ArchiveRestore size={14} strokeWidth={1.75} /> : <Archive size={14} strokeWidth={1.75} />}
            label={chat.archived ? 'Unarchive' : 'Archive'}
            hint={chat.archived ? undefined : 'Out of the list, kept to find again'}
            onClick={() => {
              setMenu(null)
              flag({ archived: !chat.archived, ...(chat.archived ? {} : { pinned: false }) })
            }}
          />
          <MenuItem
            danger
            icon={<Trash2 size={14} strokeWidth={1.75} />}
            label="Delete chat"
            onClick={() => {
              setMenu(null)
              onDelete(chat.id)
            }}
          />
        </RowMenu>
      )}
    </li>
  )
}

function Group({ label, children }: { label: string; children: ReactNode }) {
  return (
    <div role="group" aria-label={label} className="flex flex-col">
      <div className="px-2 pt-4 pb-1 text-2xs font-medium text-text-faint">{label}</div>
      <ul className="flex flex-col gap-px">{children}</ul>
    </div>
  )
}

/**
 * The assistant's sidebar, laid out as Claude's is: new chat, search, Projects and Artifacts at the
 * top; starred chats, then the rest by when; Settings and the model at the foot.
 */
export function ChatSidebar({
  chats,
  current,
  projects,
  section,
  model,
  onSection,
  onDelete,
  onChanged,
  newHref = 'sc://assistant/'
}: {
  chats: ChatSummary[]
  current: string | null
  projects: ProjectSummary[]
  section: AssistantSection | null
  model?: string
  onSection: (section: AssistantSection) => void
  onDelete: (id: string) => void
  onChanged: () => void
  newHref?: string
}) {
  const [searching, setSearching] = useState(false)
  const [showArchived, setShowArchived] = useState(false)
  const [query, setQuery] = useState('')
  const [inside, setInside] = useState<string[]>([])
  const words = query.toLowerCase().split(/\s+/).filter(Boolean)
  // What was said counts too, a moment after typing stops.
  useEffect(() => {
    if (words.join(' ').length < 2) return setInside([])
    let live = true
    const timer = setTimeout(() => void api().invoke('chats:search', query).then((ids) => live && setInside(ids), () => undefined), 180)
    return () => {
      live = false
      clearTimeout(timer)
    }
  }, [query]) // eslint-disable-line react-hooks/exhaustive-deps
  const matching = chats.filter((chat) => words.length === 0 || words.every((word) => chat.title.toLowerCase().includes(word)) || inside.includes(chat.id))
  const shown = matching.filter((chat) => !chat.archived)
  const archived = matching.filter((chat) => chat.archived)
  const starred = shown.filter((chat) => chat.pinned)
  const rest = shown.filter((chat) => !chat.pinned)
  const days = Map.groupBy(rest, (chat) => dayLabel(chat.updatedAt))
  const row = (chat: ChatSummary) => <ChatRow key={chat.id} chat={chat} current={chat.id === current} projects={projects} find={inside.includes(chat.id) && !isCodeChat(chat.id) ? query.trim() : undefined} onDelete={onDelete} onChanged={onChanged} />

  return (
    <div className="flex w-64 shrink-0 flex-col border-r border-border bg-bg text-sm">
      <nav aria-label="Assistant" className="flex shrink-0 flex-col gap-px px-2.5 pt-2.5">
        <NavRow icon={MessageSquarePlus} label="New chat" onClick={() => (location.href = newHref)} />
        <NavRow
          icon={Search}
          label="Search chats"
          active={searching}
          onClick={() => {
            setSearching(!searching)
            setQuery('')
          }}
        />
        <NavRow icon={FolderClosed} label="Projects" active={section === 'projects'} onClick={() => onSection('projects')} trailing={projects.length > 0 ? <span className="text-2xs text-text-faint tabular-nums">{projects.length}</span> : undefined} />
        <NavRow icon={Shapes} label="Artifacts" active={section === 'artifacts'} onClick={() => onSection('artifacts')} />
      </nav>
      {searching && (
        <div className="relative mx-2.5 mt-2 shrink-0">
          <Search aria-hidden size={13} strokeWidth={1.75} className="pointer-events-none absolute top-1/2 left-2.5 -translate-y-1/2 text-text-faint" />
          <input
            autoFocus
            type="search"
            aria-label="Search chats"
            placeholder="Titles and what was said"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Escape') {
                setSearching(false)
                setQuery('')
              }
            }}
            className="h-8 w-full rounded-md border border-border bg-field pr-7 pl-8 text-sm outline-none placeholder:text-text-faint focus:border-focus-ring"
          />
          {query && (
            <button type="button" aria-label="Clear search" onClick={() => setQuery('')} className="absolute top-1/2 right-1.5 grid size-5 -translate-y-1/2 place-items-center rounded-sm text-text-faint hover:text-text">
              <X size={12} strokeWidth={2} />
            </button>
          )}
        </div>
      )}
      <nav aria-label="Saved chats" className="sc-scroll-quiet min-h-0 flex-1 overflow-y-auto px-2.5 pb-3">
        {chats.length === 0 ? (
          <div className="mt-4 flex flex-col gap-1 rounded-lg border border-dashed border-border px-3 py-3.5">
            <p className="text-xs font-medium text-text">No chats yet</p>
            <p className="text-xs leading-relaxed text-text-faint">They’re kept on this device and listed here. A project keeps related chats together, with instructions and files they share.</p>
          </div>
        ) : shown.length === 0 ? (
          words.length > 0 && <p className="px-2 pt-4 text-xs text-text-faint">No chats match that.</p>
        ) : (
          <>
            {starred.length > 0 && <Group label="Starred">{starred.map(row)}</Group>}
            {[...days].map(([day, list]) => (
              <Group key={day} label={day}>
                {list.map(row)}
              </Group>
            ))}
          </>
        )}
        {/* Archived chats stay out of the way, a press away. */}
        {archived.length > 0 && (
          <div className="mt-3 border-t border-border pt-2">
            <button type="button" aria-expanded={showArchived} onClick={() => setShowArchived(!showArchived)} className="flex h-7 w-full items-center gap-1.5 rounded-md px-2 text-2xs font-medium text-text-faint transition-colors hover:bg-surface-hover hover:text-text-muted">
              <ChevronRight aria-hidden size={12} strokeWidth={2} className={cx('transition-transform duration-(--sc-duration-fast)', showArchived && 'rotate-90')} />
              Archived
              <span className="ml-auto font-normal tabular-nums">{archived.length}</span>
            </button>
            {showArchived && <ul aria-label="Archived chats" className="flex flex-col gap-px pt-1">{archived.map(row)}</ul>}
          </div>
        )}
      </nav>
      <div className="flex shrink-0 items-center gap-1 border-t border-border p-2.5">
        <a href="sc://settings/" className="flex h-8 min-w-0 items-center gap-2 rounded-md px-2 text-text-muted transition-colors hover:bg-surface-hover hover:text-text">
          <Settings aria-hidden size={14} strokeWidth={1.75} className="shrink-0" />
          Settings
        </a>
        {model && (
          <a href="sc://ai/" title="The model chats use. Change it in AI settings." className="ml-auto flex h-7 min-w-0 items-center rounded-md px-2 text-2xs text-text-faint transition-colors hover:bg-surface-hover hover:text-text-muted">
            <span className="truncate">{model}</span>
          </a>
        )}
      </div>
    </div>
  )
}
