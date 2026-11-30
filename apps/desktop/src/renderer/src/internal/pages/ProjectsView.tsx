import { ArrowLeft, ArrowUp, FileText, FolderClosed, MessageSquare, Plus, Search, X } from 'lucide-react'
import { useCallback, useEffect, useState } from 'react'
import { Button, cx, IconButton, Input, Textarea } from '@scbrowser/ui'
import { calendarDaysBetween, knowledgeChars, MAX_PROJECT_INSTRUCTIONS, MAX_PROJECT_KNOWLEDGE_CHARS, type ChatSummary, type Project, type ProjectSummary } from '@scbrowser/shared'
import { api } from '../api'
import { ConfirmButton } from '../ConfirmButton'

const ago = (time: number) => {
  const days = calendarDaysBetween(time, Date.now())
  return days === 0 ? 'today' : days === 1 ? 'yesterday' : days < 30 ? `${days} days ago` : new Date(time).toLocaleDateString(undefined, { day: 'numeric', month: 'short', year: 'numeric' })
}
const size = (chars: number) => (chars < 1000 ? `${chars} characters` : `${Math.round(chars / 1000)}K characters`)
const plural = (count: number, one: string) => `${count} ${one}${count === 1 ? '' : 's'}`

/** The name and a line about it, for a project not made yet. */
function NewProject({ onMade, onCancel }: { onMade: (project: Project) => void; onCancel: () => void }) {
  const [name, setName] = useState('')
  const [description, setDescription] = useState('')
  return (
    <form
      aria-label="New project"
      className="flex flex-col gap-3 rounded-lg border border-border-strong bg-surface p-4"
      onSubmit={(e) => {
        e.preventDefault()
        void api()
          .invoke('projects:create', name)
          .then((made) => (description.trim() ? api().invoke('projects:update', made.id, { description }) : made))
          .then(onMade)
      }}
    >
      <Input autoFocus aria-label="Project name" placeholder="Name it, like Kitchen renovation or Biology exam" value={name} onChange={(e) => setName(e.target.value)} />
      <Input aria-label="What it's for" placeholder="What it’s for (optional)" value={description} onChange={(e) => setDescription(e.target.value)} />
      <div className="flex justify-end gap-1.5">
        <Button variant="ghost" onClick={onCancel}>
          Cancel
        </Button>
        <Button type="submit" variant="primary" disabled={!name.trim()}>
          Create project
        </Button>
      </div>
    </form>
  )
}

function ProjectList({ projects, chats, onOpen, onChanged }: { projects: ProjectSummary[]; chats: ChatSummary[]; onOpen: (id: string) => void; onChanged: () => void }) {
  const [making, setMaking] = useState(false)
  const [query, setQuery] = useState('')
  const words = query.toLowerCase().split(/\s+/).filter(Boolean)
  const shown = projects.filter((project) => words.every((word) => `${project.name} ${project.description}`.toLowerCase().includes(word)))
  return (
    <div className="flex flex-col gap-6">
      <header className="flex items-end justify-between gap-4">
        <div className="flex flex-col gap-1">
          <h1 className="text-xl font-semibold tracking-[-0.03em]">Projects</h1>
          <p className="text-sm text-text-muted">Keep related chats together, with instructions and files they all share.</p>
        </div>
        {/* With none yet, the empty card below has the button. */}
        {!making && projects.length > 0 && (
          <Button variant="primary" className="shrink-0" onClick={() => setMaking(true)}>
            <Plus aria-hidden size={14} strokeWidth={2} />
            New project
          </Button>
        )}
      </header>
      {making && (
        <NewProject
          onCancel={() => setMaking(false)}
          onMade={(project) => {
            setMaking(false)
            onChanged()
            onOpen(project.id)
          }}
        />
      )}
      {projects.length > 6 && (
        <label className="relative">
          <Search aria-hidden size={15} strokeWidth={1.75} className="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-text-faint" />
          <Input type="search" aria-label="Search projects" placeholder="Search projects" className="h-9 w-full pl-9" value={query} onChange={(e) => setQuery(e.target.value)} />
        </label>
      )}
      {projects.length === 0 && !making ? (
        <div className="flex flex-col items-center gap-2 rounded-lg border border-dashed border-border px-6 py-12 text-center">
          <FolderClosed aria-hidden size={18} strokeWidth={1.5} className="text-text-faint" />
          <p className="font-medium">No projects yet</p>
          <p className="max-w-96 text-xs text-text-muted">Make one for a trip, a course or a piece of work. Give it instructions and files, and every chat in it starts from them.</p>
          <Button size="sm" className="mt-2" onClick={() => setMaking(true)}>
            <Plus aria-hidden size={13} strokeWidth={2} />
            New project
          </Button>
        </div>
      ) : (
        <ul aria-label="Projects" className="grid grid-cols-2 gap-3 max-[820px]:grid-cols-1">
          {shown.map((project) => {
            const count = chats.filter((chat) => chat.project === project.id).length
            return (
              <li key={project.id}>
                <button type="button" onClick={() => onOpen(project.id)} className="flex h-full w-full flex-col gap-2 rounded-lg border border-border bg-surface p-4 text-left transition-colors hover:border-border-strong focus-visible:outline-2 focus-visible:outline-focus-ring">
                  <span className="flex items-center gap-2">
                    <FolderClosed aria-hidden size={15} strokeWidth={1.75} className="shrink-0 text-text-muted" />
                    <span className="min-w-0 truncate font-medium">{project.name}</span>
                  </span>
                  <span className="line-clamp-2 min-h-8 text-xs text-text-muted">{project.description || 'No description'}</span>
                  <span className="mt-auto text-2xs text-text-faint">
                    {plural(count, 'chat')} · {plural(project.files, 'file')} · updated {ago(project.updatedAt)}
                  </span>
                </button>
              </li>
            )
          })}
        </ul>
      )}
    </div>
  )
}

/** One project: start a chat in it, its chats, and on the side its instructions and files. */
function ProjectPage({ id, chats, onBack, onStartChat, onChanged }: { id: string; chats: ChatSummary[]; onBack: () => void; onStartChat: (project: string, text: string) => void; onChanged: () => void }) {
  const [project, setProject] = useState<Project | null>(null)
  const [draft, setDraft] = useState('')
  const [instructions, setInstructions] = useState<string | null>(null)
  const [note, setNote] = useState<string | null>(null)
  const [dropping, setDropping] = useState(false)
  const load = useCallback(() => void api().invoke('projects:get', id).then(setProject), [id])
  useEffect(load, [load])
  if (!project) return null
  const save = (patch: { name?: string; description?: string; instructions?: string }) =>
    void api()
      .invoke('projects:update', project.id, patch)
      .then((next) => {
        setProject(next)
        onChanged()
      })
  const inProject = chats.filter((chat) => chat.project === project.id)
  const used = knowledgeChars(project)
  const start = () => draft.trim() && onStartChat(project.id, draft.trim())
  /** Files dropped anywhere on the page join the project's files, read here as text. */
  const drop = async (files: FileList) => {
    const read = await Promise.all([...files].slice(0, 20).map(async (file) => ({ name: file.name, content: file.size > MAX_PROJECT_KNOWLEDGE_CHARS * 2 ? '\0' : await file.text().catch(() => '\0') })))
    const { project: next, skipped } = await api().invoke('projects:add-text', project.id, read)
    setProject(next)
    onChanged()
    setNote(skipped.length ? `Left out ${skipped.join(', ')}: only text files fit, up to ${size(MAX_PROJECT_KNOWLEDGE_CHARS)} in all.` : `Added ${read.length === 1 ? read[0]!.name : `${read.length} files`}.`)
  }

  return (
    <div
      className="relative flex flex-col gap-6"
      onDragOver={(e) => {
        if (![...e.dataTransfer.types].includes('Files')) return
        e.preventDefault()
        setDropping(true)
      }}
      onDragLeave={(e) => e.currentTarget === e.target && setDropping(false)}
      onDrop={(e) => {
        if (e.dataTransfer.files.length === 0) return
        e.preventDefault()
        setDropping(false)
        void drop(e.dataTransfer.files)
      }}
    >
      {dropping && (
        <div aria-hidden className="pointer-events-none absolute -inset-3 z-10 grid place-items-center rounded-xl border-2 border-dashed border-border-strong bg-bg/85 text-sm font-medium text-text-muted">
          Drop text files to add them to {project.name}
        </div>
      )}
      <button type="button" onClick={onBack} className="-ml-1 flex h-7 items-center gap-1.5 self-start rounded-md px-1.5 text-xs text-text-muted transition-colors hover:bg-surface-hover hover:text-text">
        <ArrowLeft aria-hidden size={13} strokeWidth={1.75} />
        All projects
      </button>
      <header className="-mt-3 flex flex-col gap-1">
        <input
          key={`name-${project.updatedAt}`}
          aria-label="Project name"
          defaultValue={project.name}
          maxLength={80}
          onBlur={(e) => e.target.value.trim() && e.target.value.trim() !== project.name && save({ name: e.target.value })}
          onKeyDown={(e) => e.key === 'Enter' && e.currentTarget.blur()}
          className="-mx-1.5 rounded-md bg-transparent px-1.5 text-xl font-semibold tracking-[-0.03em] outline-none hover:bg-surface-hover focus:bg-field focus:ring-1 focus:ring-border-strong"
        />
        <input
          key={`description-${project.updatedAt}`}
          aria-label="What it's for"
          defaultValue={project.description}
          placeholder="Add a line about what it’s for"
          maxLength={300}
          onBlur={(e) => e.target.value !== project.description && save({ description: e.target.value })}
          onKeyDown={(e) => e.key === 'Enter' && e.currentTarget.blur()}
          className="-mx-1.5 rounded-md bg-transparent px-1.5 py-0.5 text-sm text-text-muted outline-none placeholder:text-text-faint hover:bg-surface-hover focus:bg-field focus:ring-1 focus:ring-border-strong"
        />
      </header>
      <div className="grid grid-cols-[minmax(0,1fr)_17rem] items-start gap-6 max-[900px]:grid-cols-1">
        <div className="flex min-w-0 flex-col gap-6">
          <div className="flex flex-col rounded-xl border border-border bg-field transition-colors focus-within:border-border-strong">
            <textarea
              aria-label={`Start a chat in ${project.name}`}
              rows={2}
              value={draft}
              placeholder={`Start a chat in ${project.name}`}
              onChange={(e) => setDraft(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === 'Enter' && !e.shiftKey) {
                  e.preventDefault()
                  start()
                }
              }}
              className="min-h-14 w-full resize-none bg-transparent px-3.5 pt-3 text-sm leading-relaxed outline-none [field-sizing:content] placeholder:text-text-faint"
            />
            <div className="flex items-center gap-2 px-2 pb-2">
              <span className="min-w-0 flex-1 truncate px-1.5 text-2xs text-text-faint">
                {project.instructions.trim() || project.files.length ? `Uses the project’s ${[project.instructions.trim() && 'instructions', project.files.length && plural(project.files.length, 'file')].filter(Boolean).join(' and ')}` : 'Add instructions or files on the right, and every chat here uses them'}
              </span>
              <IconButton label="Start chat" disabled={!draft.trim()} className={cx('size-7', draft.trim() ? 'bg-text! text-surface! hover:opacity-85' : 'bg-surface-active! text-text-faint! opacity-100!')} onClick={start}>
                <ArrowUp size={15} strokeWidth={2} />
              </IconButton>
            </div>
          </div>
          <section aria-label="Chats in this project" className="flex flex-col gap-2">
            <h2 className="px-1 text-2xs font-semibold tracking-[0.06em] text-text-faint uppercase">Chats in this project</h2>
            {inProject.length === 0 ? (
              <p className="rounded-lg border border-dashed border-border px-3 py-3 text-xs text-text-faint">None yet. Ask something above to start one, or move a chat here from its menu in the sidebar.</p>
            ) : (
              <ul className="flex flex-col divide-y divide-border rounded-lg border border-border bg-surface">
                {inProject.map((chat) => (
                  <li key={chat.id}>
                    <a href={`sc://assistant/?chat=${encodeURIComponent(chat.id)}`} className="flex h-11 items-center gap-3 px-3 transition-colors first:rounded-t-[inherit] last:rounded-b-[inherit] hover:bg-surface-hover">
                      <MessageSquare aria-hidden size={14} strokeWidth={1.75} className="shrink-0 text-text-faint" />
                      <span className="min-w-0 flex-1 truncate text-sm">{chat.title}</span>
                      <span className="shrink-0 text-2xs text-text-faint">{ago(chat.updatedAt)}</span>
                    </a>
                  </li>
                ))}
              </ul>
            )}
          </section>
        </div>
        <aside aria-label="Project knowledge" className="flex flex-col divide-y divide-border rounded-lg border border-border bg-surface">
          <section aria-label="Instructions" className="flex flex-col gap-2 p-3.5">
            <div className="flex items-center justify-between gap-2">
              <h2 className="text-sm font-medium">Instructions</h2>
              {instructions === null && (
                <Button size="sm" variant="ghost" onClick={() => setInstructions(project.instructions)}>
                  {project.instructions ? 'Edit' : 'Add'}
                </Button>
              )}
            </div>
            {instructions !== null ? (
              <>
                <Textarea
                  autoFocus
                  aria-label="Project instructions"
                  rows={6}
                  maxLength={MAX_PROJECT_INSTRUCTIONS}
                  placeholder="How chats here should answer: who it's for, the tone, what to keep in mind."
                  value={instructions}
                  onChange={(e) => setInstructions(e.target.value)}
                  className="text-xs"
                />
                <div className="flex justify-end gap-1.5">
                  <Button size="sm" variant="ghost" onClick={() => setInstructions(null)}>
                    Cancel
                  </Button>
                  <Button
                    size="sm"
                    variant="primary"
                    onClick={() => {
                      save({ instructions })
                      setInstructions(null)
                    }}
                  >
                    Save
                  </Button>
                </div>
              </>
            ) : (
              <p className={cx('line-clamp-6 text-xs whitespace-pre-wrap', project.instructions ? 'text-text-muted' : 'text-text-faint')}>{project.instructions || 'None yet. Tell every chat here how to answer: who it’s for, the tone, what to keep in mind.'}</p>
            )}
          </section>
          <section aria-label="Files" className="flex flex-col gap-2 p-3.5">
            <div className="flex items-center justify-between gap-2">
              <h2 className="text-sm font-medium">Files</h2>
              <Button
                size="sm"
                variant="ghost"
                onClick={() =>
                  void api()
                    .invoke('projects:add-files', project.id)
                    .then(({ project: next, skipped }) => {
                      setProject(next)
                      onChanged()
                      setNote(skipped.length ? `Left out ${skipped.join(', ')}: only text files fit, up to ${size(MAX_PROJECT_KNOWLEDGE_CHARS)} in all.` : null)
                    })
                }
              >
                <Plus aria-hidden size={13} strokeWidth={2} />
                Add
              </Button>
            </div>
            {project.files.length === 0 ? (
              <p className="text-xs text-text-faint">Text the model reads with every message: notes, a brief, a style guide. Add them here or drop them on this page. They stay on this computer until a chat sends them.</p>
            ) : (
              <ul className="-mx-1.5 flex flex-col">
                {project.files.map((file) => (
                  <li key={file.name} className="group flex h-8 items-center gap-2 rounded-md px-1.5 hover:bg-surface-hover">
                    <FileText aria-hidden size={13} strokeWidth={1.75} className="shrink-0 text-text-faint" />
                    <span className="min-w-0 flex-1 truncate text-xs">{file.name}</span>
                    <span className="shrink-0 text-2xs text-text-faint group-hover:hidden">{size(file.content.length)}</span>
                    <IconButton size="sm" label={`Remove ${file.name}`} className="hidden size-5! group-hover:grid focus-visible:grid" onClick={() => void api().invoke('projects:remove-file', project.id, file.name).then((next) => (setProject(next), onChanged()))}>
                      <X size={11} strokeWidth={2} />
                    </IconButton>
                  </li>
                ))}
              </ul>
            )}
            {project.files.length > 0 && (
              <div className="flex flex-col gap-1 pt-1">
                <div className="h-1 overflow-hidden rounded-full bg-surface-active">
                  <div className="h-full rounded-full bg-accent" style={{ width: `${Math.min(100, (used / MAX_PROJECT_KNOWLEDGE_CHARS) * 100)}%` }} />
                </div>
                <span className="text-2xs text-text-faint">{Math.round((used / MAX_PROJECT_KNOWLEDGE_CHARS) * 100)}% of the room for files</span>
              </div>
            )}
            {note && (
              <p role="status" className="text-2xs text-text-muted">
                {note}
              </p>
            )}
          </section>
          <div className="flex justify-end p-2">
            <ConfirmButton
              variant="ghost"
              size="sm"
              className="text-text-faint! hover:text-danger!"
              confirmLabel="Delete it? Its chats stay"
              onConfirm={() =>
                void api()
                  .invoke('projects:delete', project.id)
                  .then(() => {
                    onChanged()
                    onBack()
                  })
              }
            >
              Delete project
            </ConfirmButton>
          </div>
        </aside>
      </div>
    </div>
  )
}

export function ProjectsView({ projects, chats, open, onOpen, onStartChat, onChanged }: { projects: ProjectSummary[]; chats: ChatSummary[]; open: string | null; onOpen: (id: string | null) => void; onStartChat: (project: string, text: string) => void; onChanged: () => void }) {
  return (
    <div className="sc-scroll-quiet min-h-0 flex-1 overflow-y-auto">
      <div className="mx-auto flex w-full max-w-232 flex-col px-8 pt-6 pb-16">
        {open ? <ProjectPage key={open} id={open} chats={chats} onBack={() => onOpen(null)} onStartChat={onStartChat} onChanged={onChanged} /> : <ProjectList projects={projects} chats={chats} onOpen={onOpen} onChanged={onChanged} />}
      </div>
    </div>
  )
}
