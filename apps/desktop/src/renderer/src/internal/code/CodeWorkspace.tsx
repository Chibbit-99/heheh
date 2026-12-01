import {
  ArrowDown,
  ArrowLeft,
  ArrowUp,
  BookOpen,
  Braces,
  FlaskConical,
  PackageOpen,
  Bot,
  Check,
  ChevronRight,
  CircleAlert,
  Compass,
  Copy,
  Download,
  FileMinus,
  FilePen,
  FilePlus,
  FileSearch,
  FolderOpen,
  FolderTree,
  GitBranch,
  GitCommitHorizontal,
  GitPullRequest,
  Globe,
  KeyRound,
  ListChecks,
  Monitor,
  Minus,
  MoreHorizontal,
  PenLine,
  Command,
  CircleDot,
  SlidersHorizontal,
  Shield,
  Cpu,
  Brain,
  LayoutGrid,
  Keyboard,
  Columns2,
  Pin,
  RotateCcw,
  FileCode,
  Move,
  PanelRight,
  Plug,
  MessageCircleQuestion,
  MessageSquare,
  Plus,
  Search,
  Sparkles,
  Square,
  SquareTerminal,
  Stethoscope,
  Trash2,
  Undo2,
  Webhook,
  X,
  type LucideIcon
} from 'lucide-react'
import { createContext, useCallback, useContext, useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { Button, Checkbox, cx, IconButton, Input, Menu, MenuItem, MenuLabel, MenuSeparator, Notice, Segmented, Spinner, Textarea } from '@scbrowser/ui'
import {
  CODE_CHAT_PREFIX,
  CODER_BUILTIN_COMMANDS,
  CODER_EFFORTS,
  CODER_INIT_TASK,
  isCoderEffort,
  reviewTask,
  reviewPrTask,
  fixCiTask,
  securityReviewTask,
  prCommentsTask,
  resolveConflictsTask,
  CODER_STYLES,
  estimateCost,
  type CoderContextBreakdown,
  type CoderDoctorItem,
  type CoderAgentRun,
  type CoderAnswer,
  type CoderChange,
  type CoderCloudRun,
  type CoderDecision,
  type CoderEffort,
  type CoderEvent,
  type CoderExtension,
  type CoderHunk,
  type CoderJob,
  type CoderMode,
  type CoderQuestionAnswer,
  type CoderReview,
  type CoderRunMode,
  type CoderStatus,
  type CoderTodo,
  type Settings,
  type CoderToolName,
  type CoderWorktree,
  type CoderGitState,
  type ChatSummary,
  isCodeChat,
  WHATS_NEW,
  parseTestRun,
  type TestRun,
  type MessageHit
} from '@scbrowser/shared'
import { api } from '../api'
import { ReplyMarkdown, Thinking } from '../../shared/ReplyContent'
import { AiNetworkHelp } from '../../shared/AiNetworkHelp'
import { applyEvent, emptyState, savedItems, sessionHtml, sessionMarkdown, shortDuration, shortTokens, type CodeState, type Item } from './codeState'
import { AgentCard, Checklist, CONTEXT_SHADES, CopyButton, ReasoningBlock, useElapsed } from './CodeParts'
import { Composer, effortLabel, MODES, ModelRows, type ModelPick, type SendPayload } from './Composer'
import { SessionPanel, type CodeWhere, type PanelTab } from './SessionPanel'
import { CloudCard } from './CloudCard'
import { TerminalDrawer } from './TerminalDrawer'
import { CodePalette, type PaletteEntry } from './CodePalette'
import { CloneCard, CloneIcon, IssuePicker, issueTask, SetupCard } from './ProjectStart'
import { GithubStartLine } from './GithubSettings'
import { QuestionCard } from '../../shared/QuestionCard'
import { BranchCard, ConflictBar, GitMenu, MergeCard, PullRequestCard, useGitState, type GitAction } from './GitBar'

const TOOL_ICONS: Record<CoderToolName, LucideIcon> = {
  list: FolderTree,
  glob: FileSearch,
  read: FileSearch,
  search: Search,
  write: FilePen,
  edit: FilePen,
  patch: FilePen,
  delete: Trash2,
  move: Move,
  run: SquareTerminal,
  output: SquareTerminal,
  kill: Square,
  todo: ListChecks,
  web: Globe,
  fetch: Globe,
  explore: Compass,
  agent: Bot,
  skill: Sparkles,
  diagnostics: Stethoscope,
  preview: Monitor,
  tabs: Globe,
  mcp: Plug,
  hook: Webhook,
  ask: MessageCircleQuestion,
  github: GitPullRequest,
  lsp: Braces
}

/** Starting points, each a task with a brief good enough to do well without more said. */
const STARTERS: { label: string; task: string; icon: LucideIcon }[] = [
  { label: 'Explain this project', icon: Compass, task: 'Explain how this project is put together: what it does, the main parts and where they live, and how to run and test it.' },
  { label: 'Find and fix a bug', icon: Stethoscope, task: 'Run the project’s tests or checks, find what fails, and fix it.' },
  { label: 'Add tests', icon: FlaskConical, task: 'Find the most important code that has no tests, and add focused tests for it in the style the project already uses. Run them, and fix anything they show up, telling me if a fix changes behaviour.' },
  { label: 'Review my changes', icon: GitCommitHorizontal, task: '/review' },
  { label: 'Upgrade dependencies', icon: PackageOpen, task: 'Look at the project’s dependencies and upgrade the outdated ones that are safe to move (patch and minor versions first). Read the changelogs of any major ones and tell me before taking them. Run the build and tests after, and fix what breaks.' },
  { label: 'Write the docs', icon: BookOpen, task: 'Bring the README up to date with how the project really works now: what it is, how to install, run, test and build it, and how it’s laid out. Keep it short and accurate, and check every command you write.' }
]

const folderName = (path: string) => path.split(/[\\/]/).filter(Boolean).at(-1) ?? path
const cleanError = (message: string) => message.replace(/^Error invoking remote method '[^']+': (Error: )?/, '')

const HOSTED_NOTE_KEY = 'terra-code-hosted-note-closed'
const noteClosed = () => {
  try {
    return localStorage.getItem(HOSTED_NOTE_KEY) === '1'
  } catch {
    return false
  }
}

/** Colours a diff's lines without parsing anything else out of it. */
function Detail({ text, diff, tail = false }: { text: string; diff: boolean; tail?: boolean }) {
  const ref = useRef<HTMLPreElement>(null)
  // Live output follows its end, as a terminal would.
  useEffect(() => {
    if (tail && ref.current) ref.current.scrollTop = ref.current.scrollHeight
  }, [text, tail])
  return (
    <pre ref={ref} className={cx('overflow-auto rounded-md border border-border bg-bg py-2 font-mono text-2xs leading-normal whitespace-pre select-text', tail ? 'max-h-40' : 'max-h-80')}>
      {diff ? (
        text.split('\n').map((line, i) => (
          <div key={i} className={cx('w-max min-w-full px-2.5', line.startsWith('+ ') && 'bg-success/10 text-success', line.startsWith('- ') && 'bg-danger/10 text-danger', (line.startsWith('@@') || line.startsWith('=== ')) && 'text-text-faint')}>
            {line || ' '}
          </div>
        ))
      ) : (
        <div className="px-2.5">{text}</div>
      )}
    </pre>
  )
}

type ToolItem = Extract<Item, { kind: 'tool' }>

/** The first word of a summary is what it did, and the rest is what it did it to. */
function splitSummary(summary: string): [string, string] {
  const at = summary.indexOf(' ')
  return at === -1 ? [summary, ''] : [summary.slice(0, at), summary.slice(at + 1)]
}

function ToolState({ ok }: { ok: boolean | null }) {
  if (ok === null) return <Spinner label="Running" />
  if (ok) return <Check aria-label="Done" size={12} strokeWidth={2} className="shrink-0 text-text-faint" />
  return <X aria-label="Failed" size={12} strokeWidth={2} className="shrink-0 text-danger" />
}

/** Undoing one step at a time, reached from each step's row. */
const StepActions = createContext<{ undo: (id: string, redo: boolean) => void; busy: boolean; send: (task: string) => void } | null>(null)

/** What a test command found, read from its output: counts, the failing names, and a way to fix them. */
function TestResults({ run }: { run: TestRun }) {
  const actions = useContext(StepActions)
  const parts = [run.passed && `${run.passed} passed`, run.failed && `${run.failed} failed`, run.skipped && `${run.skipped} skipped`].filter(Boolean).join(' · ')
  return (
    <div role="status" aria-label="Test results" className="ml-[22px] flex flex-col gap-1.5 rounded-md border border-border px-2.5 py-2 text-xs">
      <div className="flex min-h-6 items-center gap-2">
        {run.failed ? <X aria-hidden size={13} strokeWidth={2} className="shrink-0 text-danger" /> : <Check aria-hidden size={13} strokeWidth={2} className="shrink-0 text-success" />}
        <span className="tabular-nums">{parts || 'No tests ran'}</span>
        {run.failed > 0 && actions && !actions.busy && (
          <Button variant="ghost" size="sm" className="ml-auto" onClick={() => actions.send(`Fix the failing ${run.failed === 1 ? 'test' : 'tests'}${run.failures.length ? `: ${run.failures.join(', ')}` : ''}. Run them again to check.`)}>
            Fix {run.failed === 1 ? 'it' : 'them'}
          </Button>
        )}
      </div>
      {run.failures.length > 0 && (
        <ul className="flex flex-col gap-0.5 pl-[21px] font-mono text-2xs text-text-muted">
          {run.failures.map((name) => (
            <li key={name} className="truncate" title={name}>
              {name}
            </li>
          ))}
        </ul>
      )}
    </div>
  )
}

/** Undo, or Redo once undone, shown on a step that changed files while nothing is working. */
function UndoStep({ item }: { item: ToolItem }) {
  const actions = useContext(StepActions)
  if (!actions || !item.undoable || item.ok !== true || actions.busy) return null
  return item.undone ? (
    <Button variant="ghost" size="sm" onClick={() => actions.undo(item.id, true)}>
      Redo
    </Button>
  ) : (
    <IconButton size="sm" label="Undo this step" className="opacity-0 group-hover/tool:opacity-100 focus-visible:opacity-100" onClick={() => actions.undo(item.id, false)}>
      <Undo2 size={12} strokeWidth={1.75} />
    </IconButton>
  )
}

/** Each step's verb while it runs and once it's done, so the log reads as what happened. */
const TENSES: Record<string, [string, string]> = {
  Read: ['Reading', 'Read'],
  List: ['Listing', 'Listed'],
  Write: ['Writing', 'Wrote'],
  Edit: ['Editing', 'Edited'],
  Delete: ['Deleting', 'Deleted'],
  Find: ['Looking for', 'Looked for'],
  Search: ['Searching', 'Searched'],
  Run: ['Running', 'Ran'],
  Fetch: ['Fetching', 'Fetched'],
  Move: ['Moving', 'Moved'],
  Use: ['Using', 'Used'],
  Format: ['Formatting', 'Formatted'],
  Hook: ['Running hook', 'Ran hook'],
  Diagnostics: ['Checking the code', 'Checked the code'],
  Preview: ['Using the preview', 'Used the preview'],
  Tabs: ['Looking at tabs', 'Looked at tabs'],
  Github: ['Looking at GitHub', 'Looked at GitHub'],
  Lsp: ['Asking the language server', 'Asked the language server'],
  Skill: ['Loading a skill', 'Loaded a skill'],
  Output: ['Checking a job', 'Checked a job'],
  Kill: ['Stopping a job', 'Stopped a job']
}

/** "Run npm test" as "Running npm test" or "Ran npm test"; anything it doesn't know stays as it is. */
/** The palette's search through what was said in this project's saved sessions. */
const searchSessionMessages = (query: string) => api().invoke('coder:search-messages', query)
const openMessageHit = (hit: MessageHit) => (location.href = `sc://assistant/?chat=${encodeURIComponent(hit.chatId)}`)

export function stepWords(summary: string, running: boolean): [string, string] {
  const [verb, rest] = splitSummary(summary)
  const tenses = TENSES[verb]
  const target = verb === 'List' && (rest === '.' || rest === './') ? 'the project folder' : rest
  if (!tenses) return [verb, target]
  const said = tenses[running ? 0 : 1]
  // "Search the web for x" and "Search for x" keep their own words after the verb.
  return [said, target]
}

function ToolRow({ item, onStop }: { item: ToolItem; onStop?: (id: string) => void }) {
  const [open, setOpen] = useState(false)
  const Icon = TOOL_ICONS[item.tool] ?? SquareTerminal
  const running = item.ok === null
  const [verb, target] = stepWords(item.summary, running)
  const live = running && item.live
  // A finished test command shows what it found, so nobody has to read the output for it.
  const tests = useMemo(() => (item.tool === 'run' && !running && item.output ? parseTestRun(item.output) : null), [item.tool, item.output, running])
  return (
    <div className="group/tool flex flex-col gap-1">
      <div className="flex h-7 min-w-0 items-center gap-1">
        <button type="button" aria-expanded={item.output ? open : undefined} disabled={!item.output} onClick={() => setOpen(!open)} className="group flex h-7 max-w-full min-w-0 items-center gap-2 rounded-md px-1.5 text-left text-xs text-text-muted transition-colors enabled:hover:bg-surface-hover">
          <ChevronRight aria-hidden size={12} strokeWidth={1.75} className={cx('shrink-0 text-text-faint transition-transform', open && 'rotate-90', !item.output && 'opacity-0')} />
          <Icon aria-hidden size={13} strokeWidth={1.75} className="shrink-0 text-text-faint" />
          <span className={cx('shrink-0 text-text', item.undone && 'text-text-faint line-through')}>{verb}</span>
          <span className={cx('min-w-0 truncate font-mono text-2xs', item.undone && 'line-through')}>{target}</span>
          {item.undone && <span className="shrink-0 text-2xs text-text-faint">Undone</span>}
          {!item.undone && <ToolState ok={item.ok} />}
        </button>
        <UndoStep item={item} />
        {running && (item.tool === 'run' || item.tool === 'diagnostics') && onStop && (
          <IconButton size="sm" label="Stop this command" className="opacity-0 group-hover/tool:opacity-100 focus-visible:opacity-100" onClick={() => onStop(item.id)}>
            <Square size={10} strokeWidth={2} />
          </IconButton>
        )}
      </div>
      {live && <Detail text={live} diff={false} tail />}
      {tests && <TestResults run={tests} />}
      {open && item.output && <Detail text={item.output} diff={false} />}
    </div>
  )
}

const TOOL_WORDS: Partial<Record<CoderToolName, [string, string]>> = {
  read: ['Read', 'file'],
  write: ['Wrote', 'file'],
  edit: ['Edited', 'file'],
  patch: ['Edited', 'set'],
  delete: ['Deleted', 'file'],
  move: ['Moved', 'file'],
  list: ['Listed', 'folder'],
  glob: ['Looked for', 'pattern'],
  search: ['Searched', 'time'],
  web: ['Searched the web', 'time'],
  fetch: ['Read', 'page'],
  run: ['Ran', 'command'],
  output: ['Checked a job', 'time'],
  kill: ['Stopped', 'job'],
  todo: ['Updated the plan', 'time'],
  explore: ['Explored', 'question'],
  agent: ['Asked', 'agent'],
  skill: ['Loaded', 'skill'],
  diagnostics: ['Checked the code', 'time'],
  preview: ['Used the preview', 'time'],
  tabs: ['Looked at tabs', 'time'],
  mcp: ['Used', 'tool'],
  hook: ['Ran', 'hook'],
  ask: ['Asked you', 'time'],
  github: ['Looked at GitHub', 'time'],
  lsp: ['Asked the language server', 'time']
}

/** "Read 3 files, ran 1 command": a run of steps in a few words. */
function describeTools(tools: ToolItem[]): string {
  const counts = new Map<CoderToolName, number>()
  for (const tool of tools) counts.set(tool.tool, (counts.get(tool.tool) ?? 0) + 1)
  const parts = [...counts].map(([tool, count]) => {
    const [verb, noun] = TOOL_WORDS[tool] ?? [tool, 'time']
    return noun === 'time' && count === 1 ? verb : tool === 'todo' ? verb : `${verb} ${count} ${noun}${count === 1 ? '' : 's'}`
  })
  const text = parts.join(', ')
  return parts.length > 1 ? text.replace(/(?<=, )[A-Z]/g, (letter) => letter.toLowerCase()) : text
}

interface Helpers {
  runs: Map<string, CoderAgentRun>
  /** Each helper's own steps, by its run id. */
  steps: Map<string, ToolItem[]>
}

/** A step that sent a helper off shows as the helper's card, with its own steps inside. */
function StepRow({ item, onStop, helpers }: { item: ToolItem; onStop: (id: string) => void; helpers: Helpers }) {
  const run = helpers.runs.get(item.id)
  if (!run) return <ToolRow item={item} onStop={onStop} />
  const steps = helpers.steps.get(item.id) ?? []
  return (
    <AgentCard run={run}>
      {steps.length > 0 && (
        <div className="flex flex-col gap-0.5">
          {steps.map((step) => (
            <ToolRow key={step.id} item={step} onStop={onStop} />
          ))}
        </div>
      )}
    </AgentCard>
  )
}

/** Several steps in a row fold into one line, so the conversation stays readable. Helpers stay in view. */
function ToolGroup({ tools, onStop, helpers }: { tools: ToolItem[]; onStop: (id: string) => void; helpers: Helpers }) {
  const running = tools.some((tool) => tool.ok === null)
  const failed = tools.filter((tool) => tool.ok === false).length
  const [chosen, setChosen] = useState<boolean | null>(null)
  const open = chosen ?? running
  const sent = tools.filter((tool) => helpers.runs.has(tool.id))
  // Helpers sent off together read best as their cards side by side in the flow, not folded away.
  if (sent.length > 0 && sent.length === tools.length)
    return (
      <div className="flex flex-col gap-1.5">
        {tools.map((tool) => (
          <StepRow key={tool.id} item={tool} onStop={onStop} helpers={helpers} />
        ))}
      </div>
    )
  if (tools.length === 1) return <StepRow item={tools[0]!} onStop={onStop} helpers={helpers} />
  return (
    <div className="flex flex-col gap-0.5">
      <button type="button" aria-expanded={open} onClick={() => setChosen(!open)} className="flex h-7 max-w-full min-w-0 items-center gap-2 self-start rounded-md px-1.5 text-left text-xs text-text-muted transition-colors hover:bg-surface-hover">
        <ChevronRight aria-hidden size={12} strokeWidth={1.75} className={cx('shrink-0 text-text-faint transition-transform', open && 'rotate-90')} />
        <span className="min-w-0 truncate">{describeTools(tools)}</span>
        {failed > 0 && <span className="shrink-0 text-danger">{failed} failed</span>}
        {running && <ToolState ok={null} />}
      </button>
      {open && (
        <div className="ml-[13px] flex flex-col gap-0.5 border-l border-border pl-1.5">
          {tools.map((tool) => (
            <StepRow key={tool.id} item={tool} onStop={onStop} helpers={helpers} />
          ))}
        </div>
      )}
    </div>
  )
}

const APPROVAL_ICONS = { change: FilePen, command: SquareTerminal, tool: Plug }

/** "Run a command in /home/me/project" as "Run a command in project": the folder's name is enough. */
export const shortSummary = (summary: string) => summary.replace(/ in ((?:[A-Za-z]:)?[\\/][^\s]*?)[\\/]?$/, (_, path: string) => ` in ${path.split(/[\\/]/).filter(Boolean).at(-1) ?? path}`)

function ApprovalCard({ item, onAnswer }: { item: Extract<Item, { kind: 'approval' }>; onAnswer: (answer: CoderAnswer) => void }) {
  const pending = item.answer === null
  if (!pending) {
    return (
      <div className="flex h-7 min-w-0 items-center gap-2 px-1.5 text-xs text-text-muted">
        <X aria-hidden size={13} strokeWidth={1.75} className="shrink-0 text-text-faint" />
        <span className="shrink-0">Declined</span>
        <span className="min-w-0 truncate font-mono text-2xs">{item.type === 'command' ? item.detail : shortSummary(item.summary)}</span>
      </div>
    )
  }
  const Icon = APPROVAL_ICONS[item.type] ?? Plug
  const yes = item.type === 'command' ? 'Run' : item.type === 'change' ? 'Apply change' : 'Allow'
  return (
    <div role="group" aria-label={item.summary} className="flex flex-col gap-2.5 rounded-lg border border-border-strong bg-surface p-3">
      <div className="flex items-center gap-2 text-sm font-medium">
        <Icon aria-hidden size={14} strokeWidth={1.75} className="shrink-0 text-text-muted" />
        <span title={item.summary} className="min-w-0 truncate">
          {shortSummary(item.summary)}
        </span>
      </div>
      <Detail text={item.detail} diff={item.type === 'change'} />
      <div className="flex flex-wrap items-center justify-end gap-1.5">
        {item.rule && (
          <p className="mr-auto min-w-0 text-2xs text-text-faint">
            Always allow saves <code className="font-mono text-text-muted">{item.rule}</code> for this project
          </p>
        )}
        <Button variant="ghost" onClick={() => onAnswer('deny')}>
          Decline
        </Button>
        {item.rule ? (
          <Button aria-label={`Always allow ${item.rule} here`} onClick={() => onAnswer('always')} title="Saved for this project. You can remove it in Terra Code settings.">
            Always allow
          </Button>
        ) : (
          item.always && <Button onClick={() => onAnswer('always')}>{item.always}</Button>
        )}
        <Button variant="primary" onClick={() => onAnswer('allow')}>
          {yes}
        </Button>
      </div>
    </div>
  )
}

/** Commands left running, such as dev servers, with what they printed last. */
function JobsBar({ jobs, onStop }: { jobs: CoderJob[]; onStop: (id: number) => void }) {
  const [open, setOpen] = useState(false)
  const running = jobs.filter((job) => job.running)
  if (running.length === 0) return null
  return (
    <section aria-label="Background jobs" className="flex flex-col">
      <button type="button" aria-expanded={open} onClick={() => setOpen(!open)} className="flex h-7 min-w-0 items-center gap-2 rounded-md px-1.5 text-left text-xs transition-colors hover:bg-surface-hover">
        <ChevronRight aria-hidden size={12} strokeWidth={1.75} className={cx('shrink-0 text-text-faint transition-transform', open && 'rotate-90')} />
        <span aria-hidden className="size-1.5 shrink-0 animate-pulse rounded-full bg-accent" />
        <span className="shrink-0 font-medium">
          {running.length} running in the background
        </span>
        <span className="min-w-0 flex-1 truncate font-mono text-2xs text-text-muted">{running.map((job) => job.command).join(' · ')}</span>
      </button>
      {open && (
        <ul className="flex flex-col gap-1.5 px-1.5 pt-1 pb-1.5">
          {running.map((job) => (
            <li key={job.id} className="flex flex-col gap-1">
              <div className="flex min-w-0 items-center gap-2">
                <span className="shrink-0 text-2xs text-text-faint tabular-nums">{job.id}</span>
                <code className="min-w-0 flex-1 truncate font-mono text-2xs">{job.command}</code>
                <Button variant="ghost" size="sm" onClick={() => onStop(job.id)}>
                  Stop
                </Button>
              </div>
              {job.tail && <Detail text={job.tail.trimEnd()} diff={false} tail />}
            </li>
          ))}
        </ul>
      )}
    </section>
  )
}

const STATUS_ICONS: Record<CoderChange['status'], LucideIcon> = { created: FilePlus, modified: FilePen, deleted: FileMinus }

/** A line above the box saying what changed, which opens the review screen or a commit. */
function ChangesBar({ files, git, busy, onReview, onCommit }: { files: CoderChange[]; git: boolean; busy: boolean; onReview: () => void; onCommit: () => void }) {
  const added = files.reduce((sum, file) => sum + file.added, 0)
  const removed = files.reduce((sum, file) => sum + file.removed, 0)
  return (
    <section aria-label="Changed files" className="flex h-8 items-center gap-2 px-1.5 text-xs">
      <FilePen aria-hidden size={13} strokeWidth={1.75} className="shrink-0 text-text-muted" />
      <span className="font-medium">
        {files.length} {files.length === 1 ? 'file' : 'files'} changed
      </span>
      <span className="text-success">+{added}</span>
      <span className="text-danger">−{removed}</span>
      <span className="ml-auto flex items-center gap-0.5">
        <Button variant="ghost" size="sm" onClick={onReview}>
          Review
        </Button>
        {git && (
          <Button size="sm" disabled={busy} onClick={onCommit}>
            Commit
          </Button>
        )}
      </span>
    </section>
  )
}

/**
 * Commits the session's changes with a message the quick model writes first, which the person can
 * change, and can go straight on to push them or open a pull request.
 */
function CommitCard({ session, git, files, pushByDefault, onDone, onCancel }: { session: string; git: CoderGitState | null; /** The session's changes, each one ticked to go in this commit. */ files: CoderChange[]; pushByDefault: boolean; onDone: (note: string, next: 'push' | 'pr' | null) => void; onCancel: () => void }) {
  const [picked, setPicked] = useState<Set<string>>(() => new Set(files.map((file) => file.path)))
  const [message, setMessage] = useState('')
  const [writing, setWriting] = useState(true)
  const [branch, setBranch] = useState('')
  const [onBranch, setOnBranch] = useState(false)
  const [all, setAll] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)
  useEffect(() => {
    void api()
      .invoke('coder:commit-message', session)
      .then(
        (written) => setMessage((current) => current || written),
        () => undefined
      )
      .finally(() => setWriting(false))
  }, [session])
  const canPush = !!git?.remote
  const canPr = !!git?.repo && git.github && git.pr?.state !== 'open'
  const submit = (force = false, next: 'push' | 'pr' | null = null) => {
    setBusy(true)
    setError(null)
    void api()
      .invoke('coder:commit', session, message, onBranch ? branch : null, all, force, all || picked.size === files.length ? null : [...picked])
      .then(
        (head) => onDone(`Committed ${head}.`, next),
        (failure: Error) => {
          setError(cleanError(failure.message))
          setBusy(false)
        }
      )
  }
  return (
    <section aria-label="Commit" className="flex flex-col gap-2.5 rounded-lg border border-border-strong bg-surface p-3">
      <div className="flex items-center gap-2 text-sm font-medium">
        <GitCommitHorizontal aria-hidden size={14} strokeWidth={1.75} className="shrink-0 text-text-muted" />
        Commit
      </div>
      <Textarea aria-label="Commit message" value={message} placeholder={writing ? 'Writing a message…' : 'What changed, and why'} onChange={(e) => setMessage(e.target.value)} rows={3} className="resize-none font-mono text-xs" />
      <div className="flex flex-wrap items-center gap-x-5 gap-y-2">
        <Checkbox checked={onBranch} onChange={setOnBranch}>
          On a new branch
        </Checkbox>
        {onBranch && <Input aria-label="Branch name" value={branch} placeholder="feature/name" onChange={(e) => setBranch(e.target.value)} className="h-7 w-44 font-mono text-xs" />}
        <Checkbox checked={all} onChange={setAll}>
          Include changes made outside this session
        </Checkbox>
      </div>
      {files.length > 1 && !all && (
        <ul aria-label="Files to commit" className="sc-scroll-quiet flex max-h-36 flex-col gap-1.5 overflow-y-auto rounded-md border border-border px-2.5 py-2">
          {files.map((file) => (
            <li key={file.path} className="flex min-w-0 items-center gap-2">
              <Checkbox checked={picked.has(file.path)} onChange={(on) => setPicked((current) => new Set(on ? [...current, file.path] : [...current].filter((path) => path !== file.path)))} className="min-w-0 flex-1">
                <span className="block truncate font-mono text-2xs">{file.path}</span>
              </Checkbox>
              <span className="shrink-0 text-2xs tabular-nums">
                <span className="text-success">+{file.added}</span> <span className="text-danger">−{file.removed}</span>
              </span>
            </li>
          ))}
        </ul>
      )}
      {error && <p className="text-xs text-danger">{error}</p>}
      <div className="flex justify-end gap-1.5">
        <Button variant="ghost" onClick={onCancel}>
          Cancel
        </Button>
        {error?.startsWith('Possible secret') && (
          <Button disabled={busy} onClick={() => submit(true)}>
            Commit anyway
          </Button>
        )}
        {canPr && (
          <Button disabled={busy || !message.trim() || (onBranch && !branch.trim())} onClick={() => submit(false, 'pr')} title="Commit, push, and open a pull request with a description written for you">
            Commit and open a pull request
          </Button>
        )}
        {canPush && !pushByDefault && (
          <Button disabled={busy || !message.trim() || (onBranch && !branch.trim())} onClick={() => submit(false, 'push')}>
            Commit and push
          </Button>
        )}
        <Button variant="primary" disabled={busy || !message.trim() || (onBranch && !branch.trim()) || (!all && files.length > 0 && picked.size === 0)} onClick={() => submit(false, canPush && pushByDefault ? 'push' : null)}>
          {canPush && pushByDefault ? 'Commit and push' : 'Commit'}
        </Button>
      </div>
    </section>
  )
}

/** A note on one line of a change, sent to Terra Code with the others in one go. */
export interface ReviewComment {
  id: string
  path: string
  line: number
  /** Said about a line the change took out, rather than one it has now. */
  removed: boolean
  code: string
  text: string
}

/** The comments as one message for Terra Code. */
export function commentsTask(comments: ReviewComment[]): string {
  const lines = comments.map((comment) => `- ${comment.path}, ${comment.removed ? 'removed line near' : 'line'} ${comment.line}: ${comment.text.trim()}\n  > ${comment.code.trim().slice(0, 200)}`)
  return `I reviewed your changes and left ${comments.length === 1 ? 'a comment' : `${comments.length} comments`}. Deal with ${comments.length === 1 ? 'it' : 'each'}, then tell me what you changed:\n\n${lines.join('\n')}`
}

/**
 * A change's lines, numbered as in the file now, each with a way to comment on it: a + beside the
 * line on hover, opening a box underneath. Comments made show under their line.
 */
function DiffRows({ rows, startLine, path, comments, onComment, onRemove }: { rows: string[]; startLine: number; path: string; comments: ReviewComment[]; onComment: (comment: ReviewComment) => void; onRemove: (id: string) => void }) {
  const [writing, setWriting] = useState<number | null>(null)
  const [draft, setDraft] = useState('')
  // A change is named by its first changed line, and the lines shown above it come before that.
  const lead = rows.findIndex((row) => row.startsWith('- ') || row.startsWith('+ '))
  let line = Math.max(1, startLine - Math.max(0, lead))
  const numbered = rows.map((row) => {
    const removed = row.startsWith('- ')
    const at = line
    if (!removed && !row.startsWith('@@')) line++
    return { row, line: at, removed }
  })
  return (
    <div className="sc-scroll-quiet overflow-x-auto bg-bg py-1 font-mono text-2xs leading-normal select-text">
      {numbered.map(({ row, line: at, removed }, i) => {
        const here = comments.filter((comment) => comment.path === path && comment.line === at && comment.removed === removed && comment.code === row.slice(2))
        return (
          <div key={i}>
            <div className={cx('group/line relative flex w-max min-w-full', row.startsWith('+ ') && 'bg-success/10 text-success', removed && 'bg-danger/10 text-danger', row.startsWith('  ') && 'text-text-muted')}>
              <span aria-hidden className="w-10 shrink-0 pr-2 text-right text-text-faint select-none">{removed ? '' : at}</span>
              <span className="pr-2.5 whitespace-pre">{row || ' '}</span>
              <button
                type="button"
                aria-label={`Comment on line ${at}`}
                onClick={() => {
                  setWriting(i)
                  setDraft('')
                }}
                className="absolute top-0 left-0.5 grid size-4 place-items-center rounded-sm bg-accent text-surface opacity-0 transition-opacity group-hover/line:opacity-100 focus-visible:opacity-100"
              >
                <Plus size={10} strokeWidth={2.5} />
              </button>
            </div>
            {here.map((comment) => (
              <div key={comment.id} className="mx-2 my-1 flex max-w-160 items-start gap-2 rounded-md border border-border bg-surface px-2 py-1.5 font-sans text-xs text-text">
                <MessageSquare aria-hidden size={12} strokeWidth={1.75} className="mt-0.5 shrink-0 text-text-faint" />
                <span className="min-w-0 flex-1 whitespace-pre-wrap">{comment.text}</span>
                <IconButton size="sm" label="Remove comment" className="size-5!" onClick={() => onRemove(comment.id)}>
                  <X size={11} strokeWidth={1.75} />
                </IconButton>
              </div>
            ))}
            {writing === i && (
              <form
                className="mx-2 my-1 flex max-w-160 flex-col gap-1.5 rounded-md border border-border-strong bg-surface p-2 font-sans"
                onSubmit={(e) => {
                  e.preventDefault()
                  if (!draft.trim()) return
                  onComment({ id: crypto.randomUUID(), path, line: at, removed, code: row.slice(2), text: draft.trim() })
                  setWriting(null)
                }}
              >
                <textarea
                  aria-label={`Comment on line ${at}`}
                  autoFocus
                  value={draft}
                  rows={2}
                  placeholder="What should change here?"
                  onChange={(e) => setDraft(e.target.value)}
                  onKeyDown={(e) => {
                    if (e.key === 'Escape') setWriting(null)
                    if (e.key === 'Enter' && (e.metaKey || e.ctrlKey)) e.currentTarget.form?.requestSubmit()
                  }}
                  className="resize-none rounded-md border border-border bg-field px-2 py-1.5 text-xs outline-none placeholder:text-text-faint focus:border-border-strong"
                />
                <div className="flex justify-end gap-1">
                  <Button variant="ghost" onClick={() => setWriting(null)}>
                    Cancel
                  </Button>
                  <Button type="submit" variant="primary" disabled={!draft.trim()}>
                    Add comment
                  </Button>
                </div>
              </form>
            )}
          </div>
        )
      })}
    </div>
  )
}

/** A change's lines in two columns, before and after, for wide windows. Comments are in the other view. */
function SplitRows({ rows, startLine }: { rows: string[]; startLine: number }) {
  const lead = rows.findIndex((row) => row.startsWith('- ') || row.startsWith('+ '))
  let line = Math.max(1, startLine - Math.max(0, lead))
  const pairs: { left: string | null; right: string | null; at: number | null; changed: boolean }[] = []
  for (let i = 0; i < rows.length; ) {
    const row = rows[i]!
    if (row.startsWith('- ') || row.startsWith('+ ')) {
      const removed: string[] = []
      const added: string[] = []
      while (i < rows.length && rows[i]!.startsWith('- ')) removed.push(rows[i++]!.slice(2))
      while (i < rows.length && rows[i]!.startsWith('+ ')) added.push(rows[i++]!.slice(2))
      for (let k = 0; k < Math.max(removed.length, added.length); k++) pairs.push({ left: removed[k] ?? null, right: added[k] ?? null, at: k < added.length ? line++ : null, changed: true })
      continue
    }
    i++
    if (row.startsWith('@@')) pairs.push({ left: row, right: row, at: null, changed: false })
    else pairs.push({ left: row.slice(2), right: row.slice(2), at: line++, changed: false })
  }
  const cell = (text: string | null, tone: 'removed' | 'added' | null) =>
    text === null ? <span className="block min-h-[1.5em] bg-[repeating-linear-gradient(135deg,transparent_0_4px,var(--sc-border)_4px_5px)] opacity-60" /> : <span className={cx('block min-h-[1.5em] px-2.5 whitespace-pre', tone === 'removed' && 'bg-danger/10 text-danger', tone === 'added' && 'bg-success/10 text-success', !tone && 'text-text-muted')}>{text || ' '}</span>
  return (
    <div aria-label="Side by side" className="sc-scroll-quiet grid grid-cols-2 overflow-x-auto bg-bg py-1 font-mono text-2xs leading-normal select-text">
      <div className="min-w-0 border-r border-border">
        {pairs.map((pair, i) => (
          <div key={i}>{cell(pair.left, pair.changed && pair.left !== null ? 'removed' : null)}</div>
        ))}
      </div>
      <div className="min-w-0">
        {pairs.map((pair, i) => (
          <div key={i} className="flex">
            <span aria-hidden className="w-9 shrink-0 pr-2 text-right text-text-faint select-none">{pair.at ?? ''}</span>
            <div className="min-w-0 flex-1">{cell(pair.right, pair.changed && pair.right !== null ? 'added' : null)}</div>
          </div>
        ))}
      </div>
    </div>
  )
}

function HunkView({ hunk, busy, onDecide, children }: { hunk: CoderHunk; busy: boolean; onDecide: (decision: CoderDecision) => void; children: ReactNode }) {
  return (
    <div className="overflow-hidden rounded-md border border-border">
      <div className="flex h-9 items-center gap-1 border-b border-border bg-surface pr-1 pl-2.5 text-2xs text-text-faint">
        <span className="mr-auto tabular-nums">Line {hunk.line}</span>
        <Button variant="ghost" size="sm" disabled={busy} onClick={() => onDecide('reject')}>
          <Undo2 aria-hidden size={12} strokeWidth={1.75} />
          Put back
        </Button>
        <Button size="sm" disabled={busy} onClick={() => onDecide('accept')}>
          <Check aria-hidden size={12} strokeWidth={2} />
          Keep
        </Button>
      </div>
      {children}
    </div>
  )
}

/** Every file the session changed, one at a time, with each change to keep or put back. */
function ReviewScreen({ session, files, busy, focus, onChange, onClose, onSendComments }: { session: string; files: CoderChange[]; busy: boolean; focus: string | null; onChange: (files: CoderChange[], note?: string) => void; onClose: () => void; onSendComments: (text: string) => void }) {
  const [chosen, setChosen] = useState<string | null>(focus)
  const [comments, setComments] = useState<ReviewComment[]>([])
  const addComment = (comment: ReviewComment) => setComments((current) => [...current, comment])
  const removeComment = (id: string) => setComments((current) => current.filter((comment) => comment.id !== id))
  const [review, setReview] = useState<CoderReview | null>(null)
  const [error, setError] = useState<string | null>(null)
  const [confirming, setConfirming] = useState(false)
  // Two columns, before and after, remembered between reviews.
  const [split, setSplitState] = useState(() => {
    try {
      return localStorage.getItem('terra-code:split-diff') === '1'
    } catch {
      return false
    }
  })
  const setSplit = (next: boolean) => {
    setSplitState(next)
    try {
      localStorage.setItem('terra-code:split-diff', next ? '1' : '0')
    } catch {
      // It's kept for this review only.
    }
  }
  const path = files.some((file) => file.path === chosen) ? chosen : (files[0]?.path ?? null)
  useEffect(() => {
    if (!files.length) onClose()
  }, [files.length, onClose])
  useEffect(() => {
    if (!path) return setReview(null)
    let stale = false
    void api().invoke('coder:review', session, path).then((next) => {
      if (!stale) setReview(next)
    })
    return () => {
      stale = true
    }
  }, [path, session, files])
  const decide = (hunk: string | null, decision: CoderDecision) => {
    if (!path) return
    setError(null)
    void api().invoke('coder:decide', session, path, hunk, decision).then(onChange, (failure: Error) => setError(cleanError(failure.message)))
  }
  const keepAll = async () => {
    setError(null)
    let left = files
    try {
      for (const file of files) left = await api().invoke('coder:decide', session, file.path, null, 'accept')
      onChange([], 'Kept every change.')
    } catch (failure) {
      // What was kept stays kept, and the rest is still there to look at.
      onChange(left)
      setError(cleanError(failure instanceof Error ? failure.message : 'Not every change could be kept.'))
    }
  }
  // With one file there's nothing to pick between, so the list steps aside.
  const many = files.length > 1
  const back = (
    <IconButton size="sm" label="Back to the conversation" onClick={onClose}>
      <ArrowLeft size={14} strokeWidth={1.75} />
    </IconButton>
  )
  return (
    <div role="region" aria-label="Review changes" className="flex min-h-0 flex-1">
      {many && (
        <div className="flex w-64 shrink-0 flex-col border-r border-border">
          <div className="flex h-11 shrink-0 items-center gap-1 px-2">
            {back}
            <h2 className="text-sm font-medium">Review</h2>
            <span className="ml-auto pr-1 text-2xs text-text-faint tabular-nums">{files.length} files</span>
          </div>
          <ul className="sc-scroll-quiet min-h-0 flex-1 overflow-y-auto px-1.5 pb-1.5">
            {files.map((file) => {
              const Icon = STATUS_ICONS[file.status]
              return (
                <li key={file.path}>
                  <button type="button" aria-current={file.path === path} onClick={() => setChosen(file.path)} className={cx('flex h-7 w-full min-w-0 items-center gap-2 rounded-md px-1.5 text-left text-xs transition-colors', file.path === path ? 'bg-surface-active' : 'hover:bg-surface-hover')}>
                    <Icon aria-label={file.status} size={13} strokeWidth={1.75} className={cx('shrink-0', file.status === 'created' ? 'text-success' : file.status === 'deleted' ? 'text-danger' : 'text-text-muted')} />
                    <span dir="rtl" title={file.path} className="min-w-0 flex-1 truncate text-left font-mono text-2xs">
                      {file.path}
                    </span>
                    {comments.some((comment) => comment.path === file.path) && (
                      <span className="flex shrink-0 items-center gap-0.5 text-2xs text-text-muted tabular-nums">
                        <MessageSquare aria-hidden size={10} strokeWidth={2} />
                        {comments.filter((comment) => comment.path === file.path).length}
                      </span>
                    )}
                    <span className="shrink-0 text-2xs tabular-nums">
                      <span className="text-success">+{file.added}</span> <span className="text-danger">−{file.removed}</span>
                    </span>
                  </button>
                </li>
              )
            })}
          </ul>
          <div className="flex shrink-0 items-center gap-1 border-t border-border p-2">
            {confirming ? (
              <>
                <span className="min-w-0 flex-1 truncate px-1 text-2xs text-text-muted">Put every file back?</span>
                <Button variant="ghost" size="sm" onClick={() => setConfirming(false)}>
                  Cancel
                </Button>
                <Button
                  variant="primary"
                  size="sm"
                  onClick={() => {
                    setConfirming(false)
                    void api().invoke('coder:undo', session).then((count) => onChange([], `Put ${count} ${count === 1 ? 'file' : 'files'} back as they were.`), (failure: Error) => setError(cleanError(failure.message)))
                  }}
                >
                  Put all back
                </Button>
              </>
            ) : (
              <>
                <Button variant="ghost" size="sm" disabled={busy} onClick={() => setConfirming(true)}>
                  <Undo2 aria-hidden size={12} strokeWidth={1.75} />
                  Put all back
                </Button>
                <Button variant="primary" size="sm" className="ml-auto" disabled={busy} onClick={() => void keepAll()}>
                  <Check aria-hidden size={12} strokeWidth={2} />
                  Keep all
                </Button>
              </>
            )}
          </div>
        </div>
      )}
      <div className="flex min-w-0 flex-1 flex-col">
        <div className="flex h-11 shrink-0 items-center gap-1 border-b border-border pr-2 pl-2">
          {!many && back}
          <span title={path ?? undefined} className="min-w-0 flex-1 truncate px-1.5 font-mono text-xs">
            {path}
          </span>
          <Segmented label="Diff layout" size="sm" fill={false} value={split} options={[[false, 'Unified'], [true, 'Side by side']]} onChange={setSplit} />
          <span aria-hidden className="mx-1 h-4 w-px bg-border" />
          <Button variant="ghost" size="sm" disabled={busy} onClick={() => decide(null, 'reject')}>
            Put back file
          </Button>
          <Button variant={many ? 'secondary' : 'primary'} size="sm" disabled={busy} onClick={() => decide(null, 'accept')}>
            Keep file
          </Button>
        </div>
        <div className="sc-scroll-quiet flex min-h-0 flex-1 flex-col gap-3 overflow-y-auto p-4">
          {busy && <p className="text-xs text-text-muted">Terra Code is still working. Stop it to keep or put back changes.</p>}
          {error && <p className="text-xs text-danger">{error}</p>}
          {review?.binary && <p className="text-sm text-text-muted">This file isn’t text, so there’s nothing to show. You can still keep it or put it back.</p>}
          {review?.hunks.map((hunk) => {
            const rows = split ? <SplitRows rows={hunk.rows} startLine={hunk.line} /> : <DiffRows rows={hunk.rows} startLine={hunk.line} path={review.path} comments={comments} onComment={addComment} onRemove={removeComment} />
            return review.whole ? (
              <div key={hunk.id} className="overflow-hidden rounded-md border border-border">
                {rows}
              </div>
            ) : (
              <HunkView key={hunk.id} hunk={hunk} busy={busy} onDecide={(decision) => decide(hunk.id, decision)}>
                {rows}
              </HunkView>
            )
          })}
          {!busy && review && !review.binary && comments.length === 0 && <p className="text-2xs text-text-faint">{split ? 'Comments on lines are in the unified view.' : 'Hover a line and press + to leave Terra Code a comment on it.'}</p>}
        </div>
        {comments.length > 0 && (
          <div className="flex shrink-0 items-center gap-2 border-t border-border px-4 py-2">
            <MessageSquare aria-hidden size={13} strokeWidth={1.75} className="shrink-0 text-text-muted" />
            <span className="min-w-0 flex-1 text-xs">
              {comments.length} {comments.length === 1 ? 'comment' : 'comments'}
              {new Set(comments.map((comment) => comment.path)).size > 1 && <span className="text-text-muted"> in {new Set(comments.map((comment) => comment.path)).size} files</span>}
            </span>
            <Button variant="ghost" size="sm" onClick={() => setComments([])}>
              Clear
            </Button>
            <Button variant="primary" size="sm" onClick={() => onSendComments(commentsTask(comments))}>
              Send to Terra Code
            </Button>
          </div>
        )}
      </div>
    </div>
  )
}

/**
 * A finished plan as one thing to approve, as Claude's desktop app shows one: its steps inside the
 * card, then Edit, Start asking first and Start along the bottom.
 */
function PlanCard({ plan, onStart }: { plan: string; onStart: (mode: 'ask' | 'edits', text: string) => void }) {
  const [editing, setEditing] = useState(false)
  const [text, setText] = useState(plan)
  useEffect(() => setText(plan), [plan])
  return (
    <section aria-label="Plan ready" className="flex flex-col overflow-hidden rounded-lg border border-border-strong bg-surface">
      <div className="flex items-center gap-2 border-b border-border px-3 py-2.5">
        <ListChecks aria-hidden size={14} strokeWidth={1.75} className="shrink-0 text-text-muted" />
        <span className="text-sm font-medium">Plan</span>
        <span className="min-w-0 flex-1 truncate text-xs text-text-faint">{editing ? 'Change it, then start' : 'Nothing has changed yet'}</span>
      </div>
      {editing ? (
        <div className="p-3">
          <Textarea aria-label="Plan" value={text} onChange={(e) => setText(e.target.value)} rows={Math.min(16, Math.max(5, text.split('\n').length + 1))} className="w-full text-xs" />
        </div>
      ) : (
        <div className="sc-scroll-quiet max-h-[50vh] overflow-y-auto px-3 py-2.5 text-sm select-text">
          <ReplyMarkdown text={text} onOpenLink={(href) => void api().invoke('browser:open', href)} />
        </div>
      )}
      <div className="flex flex-wrap items-center justify-end gap-1.5 border-t border-border bg-bg/40 px-3 py-2">
        {!editing && (
          <Button variant="ghost" size="sm" className="mr-auto" onClick={() => setEditing(true)}>
            Edit plan
          </Button>
        )}
        <Button size="sm" disabled={!text.trim()} onClick={() => onStart('ask', text)} title="Ask before each change and command">
          Start, asking first
        </Button>
        <Button variant="primary" size="sm" disabled={!text.trim()} onClick={() => onStart('edits', text)} title="Make changes without asking; commands still ask">
          Start
        </Button>
      </div>
    </section>
  )
}

/** What the person sent, with a way back to just before it. */
function TaskBubble({ item, canRewind, onRewind, onRetryWith }: { item: Extract<Item, { kind: 'task' }>; canRewind: boolean; onRewind: (what: 'both' | 'code' | 'conversation') => void; /** For the last message: undo it and put it back in the box with another model chosen. */ onRetryWith?: (model: ModelPick | null) => void }) {
  const [confirming, setConfirming] = useState(false)
  return (
    <div className="group/task ml-auto flex max-w-[85%] flex-col items-end gap-1">
      <div className="flex items-start gap-1">
        {onRetryWith && !confirming && (
          <Menu
            label="Try again with"
            align="end"
            className="mt-1 opacity-0 group-hover/task:opacity-100 focus-within:opacity-100 has-[[aria-expanded=true]]:opacity-100"
            trigger={(props) => (
              <IconButton size="sm" label="Try again with another model" {...props}>
                <RotateCcw size={12} strokeWidth={1.75} />
              </IconButton>
            )}
          >
            {(close) => (
              <>
                <MenuLabel>Puts files and the conversation back to before this message, then offers it again with the model you pick</MenuLabel>
                <ModelRows pick={undefined} onPick={(pick) => (close(), onRetryWith(pick))} />
              </>
            )}
          </Menu>
        )}
        {canRewind && !confirming && (
          <IconButton size="sm" label="Rewind to before this" className="mt-1 opacity-0 group-hover/task:opacity-100 focus-visible:opacity-100" onClick={() => setConfirming(true)}>
            <Undo2 size={12} strokeWidth={1.75} />
          </IconButton>
        )}
        <div className="rounded-lg bg-surface-hover px-3 py-2 text-sm whitespace-pre-wrap [overflow-wrap:anywhere] select-text">
          {item.shown ?? item.text}
          {item.pictures ? <span className="mt-1 block text-2xs text-text-faint">{item.pictures === 1 ? 'With a picture' : `With ${item.pictures} pictures`}</span> : null}
        </div>
      </div>
      {confirming && (
        <div role="group" aria-label="Rewind" className="flex flex-col items-end gap-1.5 rounded-lg border border-border bg-surface p-2 text-xs">
          <span className="text-text-muted">Go back to before this message:</span>
          <div className="flex flex-wrap justify-end gap-1">
            <Button variant="ghost" onClick={() => setConfirming(false)}>
              Cancel
            </Button>
            {(['conversation', 'code'] as const).map((what) => (
              <Button
                key={what}
                title={what === 'code' ? 'Put the files back, and keep the conversation' : 'Go back in the conversation, and keep the files as they are'}
                onClick={() => {
                  setConfirming(false)
                  onRewind(what)
                }}
              >
                {what === 'code' ? 'Code only' : 'Conversation only'}
              </Button>
            ))}
            <Button
              variant="primary"
              onClick={() => {
                setConfirming(false)
                onRewind('both')
              }}
            >
              Both
            </Button>
          </div>
        </div>
      )}
    </div>
  )
}

/** An icon button in the bar that opens a menu under it. */
function BarMenu({ label, icon, children }: { label: string; icon: ReactNode; children: (close: () => void) => ReactNode }) {
  return (
    <Menu
      label={label}
      align="end"
      trigger={(props) => (
        <IconButton size="sm" label={label} {...props}>
          {icon}
        </IconButton>
      )}
    >
      {children}
    </Menu>
  )
}

const menuIcon = (Icon: LucideIcon) => <Icon size={14} strokeWidth={1.75} />

export interface CodeWorkspaceProps {
  /** A saved chat to open. */
  chat?: string | null
  /** Called as the chat on screen changes (null: a new one, not saved yet) and whenever it's saved. */
  onChat?: (id: string | null) => void
  /** A task to start with as soon as everything is ready, such as one typed as /code in the assistant. */
  initialTask?: string | null
  onInitialTaskTaken?: () => void
  /** Drawn at the start of the bar, such as the assistant's Chat and Code switch. */
  leading?: ReactNode
  /** Shows the list of saved sessions, for /resume. */
  onShowSessions?: () => void
  /** The name the person gave this session, shown in the bar in place of its first message. */
  name?: string | null
  /** Saved chats, for the command palette's sessions. */
  sessions?: ChatSummary[]
  /** Shows every session as a board. */
  onShowBoard?: () => void
}

interface SavedData {
  items: Item[]
  todo: CoderTodo[]
  where?: CodeWhere
  cloudPr?: boolean
  agents?: CoderAgentRun[]
  model?: ModelPick | null
  effort?: CoderEffort | null
}

const HELP = `Terra Code works on files in your project folder. It asks before changing anything or running commands, unless you let edits through (Auto-edit), let it work on its own (Auto, which still asks before risky commands), or allow a command for this project.

- **/** shows commands: ${CODER_BUILTIN_COMMANDS.map((command) => `/${command.name}`).join(', ')}, and any in the project’s .terra/commands.
- **@** attaches a file from the project, or one of your open tabs.
- **!** runs a command yourself (**!git status**), and Terra Code sees what it printed. **#** and a space adds a line to TERRA.md.
- **/context** shows what fills the model’s memory, **/doctor** checks the setup, and **/style** makes it explain more as it goes, or leave small pieces for you to write.
- Paste or drop pictures into the box for models that can see them.
- **Git without a terminal:** the branch button in the bar pushes, pulls, opens and merges pull requests (with a description written for you), and switches or makes branches. **/commit**, **/push**, **/pull**, **/sync**, **/pr**, **/merge** and **/branch** do the same. If a merge stops on conflicts, Terra Code can resolve them.
- **/add-dir** lets it read and edit another folder too, **/plugin** adds Claude Code plugins from Git, and **/statusline** puts your own command’s line under the box. Hooks from Claude Code work, including Stop hooks that keep it going and Notification hooks.
- **Shift+Tab** switches between Plan, Ask, Auto-edit and Auto. **Esc** stops it. **↑** brings back what you sent before.
- The brain button sets how hard the model thinks (**/effort high**). Its reasoning shows folded above each step, if you turn that on in settings.
- It can hand work to helpers: **explore** reads around, **general** takes on a piece of the change. Several run side by side, and the session panel lists them.
- The checklist is yours too: tick steps off, rename or remove them, or add your own (**/todo** adds one). Terra Code hears about it at its next step.
- It may ask you a question with choices when a decision is yours. Pick one, write your own, or let it decide.
- **Runs on** in the session panel sends tasks to **GitHub Actions** or **your own server** over SSH instead, so they carry on with this computer off and work on a branch of their own (**/cloud <task>** or **/server <task>** for one task).
- Connect **GitHub** in settings to let it read issues, pull requests and Actions runs, and with your yes, open them. **/pr-comments #12** deals with a pull request’s review comments, and **/security-review** looks over your changes for security problems.
- With a language server installed (such as typescript-language-server), it finds definitions and references, and hears about errors after each edit, as an editor shows them.
- Hover a message you sent to rewind the files and conversation to before it.
- The session panel’s Settings tab has command permissions, MCP servers, agents, skills, hooks and the sandbox.`

/** Below this width the session panel floats over the conversation instead of sitting beside it. */
const PANEL_BESIDE_WIDTH = 980

/** /doctor's findings: a tick, a warning or a dash on each line, then what to do about it. */
function DoctorCard({ items }: { items: CoderDoctorItem[] }) {
  const problems = items.filter((item) => item.state === 'warn').length
  return (
    <section aria-label="Terra Code’s setup" className="flex flex-col overflow-hidden rounded-lg border border-border bg-surface">
      <div className="flex items-baseline justify-between gap-2 px-3 py-2 text-xs">
        <span className="font-medium">Terra Code’s setup</span>
        <span className={problems ? 'text-danger' : 'text-text-muted'}>{problems ? `${problems} ${problems === 1 ? 'thing needs' : 'things need'} a look` : 'All good'}</span>
      </div>
      <ul className="flex flex-col border-t border-border py-1">
        {items.map((item) => (
          <li key={item.label} className="flex gap-2.5 px-3 py-1 text-xs">
            {item.state === 'ok' ? <Check aria-label="Fine" size={13} strokeWidth={2} className="mt-px shrink-0 text-success" /> : item.state === 'warn' ? <CircleAlert aria-label="Needs a look" size={13} strokeWidth={1.75} className="mt-px shrink-0 text-danger" /> : <Minus aria-label="Not set up" size={13} strokeWidth={1.75} className="mt-px shrink-0 text-text-faint" />}
            <span className="w-28 shrink-0 font-medium">{item.label}</span>
            <span className="min-w-0 flex-1 text-text-muted select-text [overflow-wrap:anywhere]">{item.detail}</span>
          </li>
        ))}
      </ul>
    </section>
  )
}

/** A command the person ran with `!`, and what it printed. */
function ShellCard({ item }: { item: Extract<Item, { kind: 'shell' }> }) {
  const running = item.code === undefined
  const [open, setOpen] = useState(true)
  const failed = !running && item.code !== 0
  return (
    <section aria-label="Your command" className="overflow-hidden rounded-lg border border-border bg-surface">
      <button type="button" aria-expanded={open} onClick={() => setOpen(!open)} className="flex h-8 w-full min-w-0 items-center gap-2 px-2.5 text-left text-xs transition-colors hover:bg-surface-hover">
        <SquareTerminal aria-hidden size={13} strokeWidth={1.75} className="shrink-0 text-text-faint" />
        <span className="min-w-0 flex-1 truncate font-mono text-2xs">
          <span className="text-text-faint select-none">$ </span>
          {item.command}
        </span>
        {running ? <Spinner label="Running" /> : <span className={cx('shrink-0 text-2xs tabular-nums', failed ? 'text-danger' : 'text-text-faint')}>{failed ? `exit ${item.code ?? '?'}` : 'done'}{item.ms !== undefined ? ` · ${item.ms < 1000 ? 'under 1 s' : shortDuration(item.ms)}` : ''}</span>}
      </button>
      {open && !running && (
        <pre className="sc-scroll-quiet max-h-64 overflow-auto border-t border-border px-2.5 py-2 font-mono text-2xs whitespace-pre-wrap text-text-muted select-text [overflow-wrap:anywhere]">{item.output || '(no output)'}</pre>
      )}
    </section>
  )
}

/** /context: what fills the model's memory, as one bar in parts and a line for each. */
function ContextCard({ breakdown }: { breakdown: CoderContextBreakdown }) {
  const { parts, used, limit } = breakdown
  const shades = CONTEXT_SHADES
  const share = (tokens: number) => Math.max(0, Math.min(100, (tokens / Math.max(1, limit)) * 100))
  return (
    <section aria-label="What fills the model’s memory" className="flex flex-col gap-2 rounded-lg border border-border bg-surface px-3 py-2.5">
      <div className="flex items-baseline justify-between gap-2 text-xs">
        <span className="font-medium">Memory in use</span>
        <span className="text-text-muted tabular-nums">
          about {shortTokens(used)} of {shortTokens(limit)} tokens · {Math.round(share(used))}%
        </span>
      </div>
      <div role="img" aria-label={`${Math.round(share(used))}% full`} className="flex h-2 overflow-hidden rounded-full bg-surface-hover">
        {parts.map((part, index) => (
          <span key={part.label} className={shades[index % shades.length]} style={{ width: `${share(part.tokens)}%` }} />
        ))}
      </div>
      <ul className="grid grid-cols-[auto_1fr_auto] items-center gap-x-2 gap-y-0.5 text-2xs">
        {parts.map((part, index) => (
          <li key={part.label} className="contents">
            <span aria-hidden className={cx('size-2 rounded-sm', shades[index % shades.length])} />
            <span className="text-text-muted">{part.label}</span>
            <span className="text-right text-text-faint tabular-nums">{shortTokens(part.tokens)}</span>
          </li>
        ))}
      </ul>
      <p className="text-2xs text-text-faint">Past the limit, the oldest tool output is dropped first. /compact sums up the conversation to make room.</p>
    </section>
  )
}

/** Terra Code (beta): a model works on files in one folder, and asks before changing anything. */
export function CodeWorkspace({ chat = null, onChat, initialTask = null, onInitialTaskTaken, leading, onShowSessions, name = null, sessions = [], onShowBoard }: CodeWorkspaceProps) {
  /** Whether the setup card is on the empty screen; the starters wait until it's done with. */
  const [setupShown, setSetupShown] = useState<boolean | null>(null)
  const [paletteOpen, setPaletteOpen] = useState(false)
  const [issuePicking, setIssuePicking] = useState(false)
  /** Sessions already given a name by the quick model, so it's asked once each. */
  const named = useRef(new Set<string>())
  /** Asks the box to show its keys, from the palette or the More menu. */
  const [keysRequest, setKeysRequest] = useState(0)
  /** Files sent with every message, per project, kept between sessions. */
  const [pins, setPinsState] = useState<string[]>([])
  /** A file the Files tab asked to attach to the message. */
  const [attachRequest, setAttachRequest] = useState<{ path: string; line?: number; at: number } | null>(null)
  const [renaming, setRenaming] = useState(false)
  const [status, setStatus] = useState<CoderStatus | null>(null)
  const [statusError, setStatusError] = useState<string | null>(null)
  const [mode, setMode] = useState<CoderMode>('ask')
  const [state, setState] = useState<CodeState>(emptyState)
  const modeRef = useRef<CoderMode>('ask')
  const [screen, setScreen] = useState<'log' | 'review'>('log')
  /** Which side of the panel shows, and a setting to open in it, such as MCP servers for /mcp. */
  const [panelTab, setPanelTab] = useState<PanelTab>('session')
  /** The file the review opens on, such as one picked in the panel. */
  const [reviewFocus, setReviewFocus] = useState<string | null>(null)
  const openReview = (path: string | null) => {
    setReviewFocus(path)
    setScreen('review')
  }
  const [settingsFocus, setSettingsFocus] = useState<string | null>(null)
  const [committing, setCommitting] = useState(false)
  /** A git card open above the box: a pull request, merging one, or a branch. */
  const [gitCard, setGitCard] = useState<'pr' | 'merge-pr' | 'new-branch' | 'merge-branch' | null>(null)
  const [gitBusy, setGitBusy] = useState(false)
  const [gitTick, setGitTick] = useState(0)
  const [cloning, setCloning] = useState(false)
  const [hostedNoteClosed, setHostedNoteClosed] = useState(noteClosed)
  const [model, setModel] = useState<ModelPick | null>(null)
  const [effort, setEffort] = useState<CoderEffort | null>(null)
  /** Where this session's tasks run, and whether a cloud run opens a pull request. */
  const [where, setWhere] = useState<CodeWhere>('local')
  const [cloudPr, setCloudPr] = useState(true)
  const [commands, setCommands] = useState<CoderExtension[]>([])
  const [worktree, setWorktree] = useState<CoderWorktree | null>(null)
  const [seed, setSeed] = useState<{ text: string; at: number } | null>(null)
  /** The shell under the conversation (Ctrl `). */
  const [terminalOpen, setTerminalOpen] = useState(false)
  const [modelMenu, setModelMenu] = useState(0)
  const [prefs, setPrefs] = useState<Settings | null>(null)
  /** Beside the conversation, remembered; floating over it on narrow screens, only when asked for. */
  const [panelOpen, setPanelOpen] = useState(false)
  const [floatOpen, setFloatOpen] = useState(false)
  const [narrow, setNarrow] = useState(false)
  const [awayFromEnd, setAwayFromEnd] = useState(false)
  const sizeWatch = useRef<ResizeObserver | null>(null)
  // A callback, as the screen only draws once its status has loaded.
  const rootRef = useCallback((node: HTMLDivElement | null) => {
    sizeWatch.current?.disconnect()
    sizeWatch.current = null
    if (!node) return
    sizeWatch.current = new ResizeObserver(([entry]) => setNarrow((entry?.contentRect.width ?? 0) < PANEL_BESIDE_WIDTH))
    sizeWatch.current.observe(node)
  }, [])
  const session = useRef(chat ?? `${CODE_CHAT_PREFIX}${crypto.randomUUID()}`)
  const onChatRef = useRef(onChat)
  onChatRef.current = onChat
  /** What to send again when Retry is pressed after a network failure. */
  const lastTask = useRef<{ text: string; options: { images: string[]; mentions: SendPayload['mentions']; runMode?: CoderRunMode } } | null>(null)
  const logRef = useRef<HTMLDivElement>(null)
  const { items, todo, changes, jobs, context, streaming, reasoning, step, working, retrySeconds, runStartedAt } = state
  const showReasoning = prefs?.coderShowReasoning ?? true
  const note = (text: string, error = false) => setState((current) => ({ ...current, items: [...current.items, { kind: 'note', text, error }] }))
  // The person's own status line, run again a moment after the session moves on.
  const [statusLine, setStatusLine] = useState<string | null>(null)
  const statusCommand = prefs?.coderStatusLine ?? ''
  const usedModel = model?.model ?? status?.model ?? ''
  useEffect(() => {
    if (!statusCommand) return setStatusLine(null)
    const timer = setTimeout(() => {
      const cost = context ? estimateCost(usedModel, context.inputTokens, context.outputTokens) : null
      void api()
        .invoke('coder:status-line', session.current, { model: usedModel, contextUsed: context?.used ?? 0, contextLimit: context?.limit ?? 0, inputTokens: context?.inputTokens ?? 0, outputTokens: context?.outputTokens ?? 0, cost, mode })
        .then(setStatusLine, () => setStatusLine(null))
    }, 400)
    return () => clearTimeout(timer)
  }, [statusCommand, usedModel, context, mode, working, gitTick])
  // Git's state is read again whenever a run ends, as Terra Code may have committed or switched branches.
  const { git, refresh: refreshGit } = useGitState(session.current, !!status?.git || !!worktree, `${gitTick}:${working}:${status?.folder ?? ''}:${worktree?.path ?? ''}`)

  const refresh = useCallback(
    () =>
      void api()
        .invoke('coder:status')
        .then((next) => {
          setStatus(next)
          setStatusError(null)
        })
        .catch((error: Error) => setStatusError(cleanError(error.message))),
    []
  )
  const loadCommands = useCallback(() => void api().invoke('coder:setup').then((setup) => setCommands(setup.commands), () => setCommands([])), [])
  useEffect(() => {
    refresh()
    loadCommands()
    void api()
      .invoke('settings:get')
      .then((settings) => {
        setPrefs(settings)
        setMode(settings.coderMode)
        setPanelOpen(settings.coderPanel)
        // A new session starts at the chosen level; a saved one brings its own.
        if (!chat) setEffort(settings.coderEffort)
      })
    const onVisible = () => {
      if (document.visibilityState !== 'visible') return
      refresh()
      void api().invoke('settings:get').then(setPrefs)
    }
    document.addEventListener('visibilitychange', onVisible)
    return () => document.removeEventListener('visibilitychange', onVisible)
  }, [refresh, loadCommands])

  // Going back to a saved chat brings its folder, what was on screen, and what it did while away.
  useEffect(() => {
    if (!chat) return
    let cancelled = false
    void (async () => {
      const saved = await api().invoke('coder:open', chat)
      if (cancelled) return
      let next = emptyState()
      // A session saved damaged opens empty rather than leaving the screen stuck.
      const data = saved ? ((): SavedData | null => {
        try {
          return JSON.parse(saved.data) as SavedData
        } catch {
          return null
        }
      })() : null
      if (data) {
        next = { ...next, items: data.items ?? [], todo: data.todo, agents: data.agents ?? [] }
        setModel(data.model ?? null)
        setEffort(data.effort ?? null)
        setWhere(data.where ?? 'local')
        setCloudPr(data.cloudPr ?? true)
      }
      const replay = await api().invoke('coder:replay', chat)
      if (cancelled) return
      if (replay) {
        // The last turn as it really went, which may have carried on after the screen was saved.
        const at = replay.turnId ? next.items.findIndex((item) => item.kind === 'task' && item.turnId === replay.turnId) : -1
        const before = at === -1 ? next.items : next.items.slice(0, at)
        const task = at === -1 ? { kind: 'task' as const, text: replay.task, ...(replay.turnId ? { turnId: replay.turnId } : {}) } : next.items[at]!
        next = replay.events.reduce(applyEvent, { ...next, items: [...before, task], working: replay.running, step: replay.running ? 1 : null })
      }
      setState(next)
      refresh()
      loadCommands()
      setWorktree(await api().invoke('coder:worktree-info', chat))
      // Checkpoints keep these across restarts, so review and undo keep working.
      const files = await api().invoke('coder:changes', chat)
      if (!cancelled) setState((current) => ({ ...current, changes: files }))
    })()
    return () => {
      cancelled = true
    }
  }, [chat, refresh, loadCommands])

  /** The latest of what's on screen, so leaving the page can still keep it. */
  const unsaved = useRef<(() => void) | null>(null)
  useEffect(() => {
    const first = items.find((item) => item.kind === 'task')
    if (!first || first.kind !== 'task') return
    const id = session.current
    const save = () => {
      unsaved.current = null
      const data: SavedData = { items: savedItems(items), todo, agents: state.agents, model, effort, where, cloudPr }
      // Leaving the page can beat the save to the main process, which then turns it away: the last timed save stands.
      void api()
        .invoke('coder:save', id, first.shown ?? first.text, JSON.stringify(data))
        .then(() => onChatRef.current?.(id), () => undefined)
    }
    unsaved.current = save
    const timer = setTimeout(save, 400)
    return () => clearTimeout(timer)
  }, [items, todo, state.agents, model, effort, where, cloudPr])
  useEffect(() => {
    const leave = () => unsaved.current?.()
    window.addEventListener('pagehide', leave)
    return () => window.removeEventListener('pagehide', leave)
  }, [])

  useEffect(
    () =>
      window.scbInternal.onCoderEvent((event: CoderEvent) => {
        if (event.sessionId !== session.current) return
        setState((current) => applyEvent(current, event))
      }),
    []
  )

  useEffect(() => {
    const log = logRef.current
    if (log && log.scrollHeight - log.scrollTop - log.clientHeight < 200) log.scrollTop = log.scrollHeight
  }, [items, step, streaming, reasoning, todo])

  // The panel sits beside the conversation when there's room, and floats over it when there isn't.
  const shown = narrow ? floatOpen : panelOpen
  const togglePanel = (open = !shown) => {
    // Floating, it's a quick look that covers the conversation, so it's never remembered.
    if (narrow) return setFloatOpen(open)
    setPanelOpen(open)
    void api().invoke('settings:set', { coderPanel: open })
  }

  const scrollToEnd = () => {
    const log = logRef.current
    if (log) log.scrollTo({ top: log.scrollHeight, behavior: 'smooth' })
  }

  const start = useCallback(
    (task: string, { show = true, shown, images = [], mentions = [], runMode }: { show?: boolean; shown?: string; images?: string[]; mentions?: SendPayload['mentions']; runMode?: CoderRunMode } = {}) => {
      const turnId = crypto.randomUUID()
      lastTask.current = { text: task, options: { images, mentions, runMode } }
      setState((current) => ({
        ...current,
        working: true,
        step: 1,
        runStartedAt: Date.now(),
        items: show ? [...current.items, { kind: 'task', text: task, turnId, mode: runMode ?? modeRef.current, ...(shown ? { shown } : {}), ...(images.length ? { pictures: images.length } : {}) }] : current.items
      }))
      void api()
        .invoke('coder:run', session.current, task, { turnId, images, mentions, model: model && { providerId: model.providerId, model: model.model }, effort, ...(runMode ? { mode: runMode } : {}) })
        .catch((error: Error) => setState((current) => ({ ...current, working: false, step: null, items: [...current.items, { kind: 'note', text: cleanError(error.message), error: true }] })))
    },
    [model, effort]
  )

  const workingRef = useRef(false)
  workingRef.current = state.working
  const newSession = useCallback(() => {
    // One that's working carries on in the background, and its chat shows what it did.
    if (!workingRef.current) void api().invoke('coder:reset', session.current)
    session.current = `${CODE_CHAT_PREFIX}${crypto.randomUUID()}`
    onChatRef.current?.(null)
    lastTask.current = null
    setState(emptyState())
    setScreen('log')
    setCommitting(false)
    setGitCard(null)
    setWorktree(null)
    setWhere('local')
  }, [])

  /** The person's own change to the checklist: shown at once, and told to Terra Code. */
  const changeTodo = (next: CoderTodo[]) => {
    setState((current) => ({ ...current, todo: next }))
    void api()
      .invoke('coder:todo', session.current, next)
      .catch((error: Error) => note(cleanError(error.message), true))
  }

  /** The unfinished steps, handed to helpers that work at the same time where they can. */
  const parallel = () => {
    const open = todo.filter((item) => !item.done).map((item) => `- ${item.text}`)
    if (open.length < 2 || working) return
    start(
      `Work on these unfinished checklist steps side by side. Hand each step that doesn't depend on another to the general agent, all in one reply so they run at the same time. Give each a complete brief: what to change, which files are its own (no two helpers may edit the same file), and how to check it. Steps that depend on others wait until those are done. When they report back, check their changes fit together, run the project's checks, and update the checklist.\n\n${open.join('\n')}`,
      { shown: 'Work on the open steps side by side' }
    )
  }

  const answerQuestion = (id: string, answers: CoderQuestionAnswer[] | null) => {
    setState((current) => ({ ...current, items: current.items.map((item) => (item.kind === 'question' && item.id === id ? { ...item, answers } : item)) }))
    void api().invoke('coder:answer-question', id, answers)
  }

  const setCloud = (run: CoderCloudRun, events?: CoderEvent[] | null) =>
    setState((current) => ({ ...current, items: current.items.map((item) => (item.kind === 'cloud' && item.run.id === run.id ? { kind: 'cloud', run, ...(events !== undefined ? { events } : item.events !== undefined ? { events: item.events } : {}) } : item)) }))

  /** A task for GitHub Actions or the person's server: it shows as a card that follows the run, rather than steps here. */
  const startCloud = (task: string, shown?: string, on: 'github' | 'server' = where === 'server' ? 'server' : 'github') => {
    const placeholder: CoderCloudRun = { id: `pending-${crypto.randomUUID()}`, where: on, ...(on === 'server' ? { host: prefs?.coderServer ?? '' } : {}), repo: '', base: status?.branch ?? '', trigger: '', branch: 'Setting up…', task, pr: cloudPr, state: 'starting', runId: null, runUrl: null, prUrl: null, summary: null, startedAt: Date.now(), endedAt: null, error: null, warning: null }
    setState((current) => ({ ...current, items: [...current.items, { kind: 'task', text: task, ...(shown ? { shown } : {}) }, { kind: 'cloud', run: placeholder }] }))
    void api()
      .invoke('coder:cloud-start', session.current, task, { pr: cloudPr, model: model && { providerId: model.providerId, model: model.model }, effort, where: on })
      .then(
        (run) => setState((current) => ({ ...current, items: current.items.map((item) => (item.kind === 'cloud' && item.run.id === placeholder.id ? { kind: 'cloud', run } : item)) })),
        (error: Error) => setState((current) => ({ ...current, items: current.items.map((item) => (item.kind === 'cloud' && item.run.id === placeholder.id ? { kind: 'cloud', run: { ...placeholder, state: 'failed', endedAt: Date.now(), branch: 'Not started', error: cleanError(error.message) } } : item)) }))
      )
  }

  const cloudAction = (run: CoderCloudRun, action: 'cancel' | 'pr' | 'fetch' | 'steps' | 'continue') => {
    const id = session.current
    if (action === 'continue') {
      void (async () => {
        try {
          const events = await api().invoke('coder:cloud-events', id, run.id).catch(() => [] as CoderEvent[])
          const fetched = await api().invoke('coder:cloud-fetch', id, run.id).then(() => true, () => false)
          const steps = events.flatMap((event) => (event.type === 'tool' ? [event.summary] : [])).slice(-60)
          await api().invoke(
            'coder:note',
            id,
            run.where === 'server'
              ? `Earlier, this task went to Terra Code on the person's server ${run.host ?? ''}: “${run.task.slice(0, 500)}”. It worked from this folder as it was then (${run.base}) and committed to the branch ${run.branch}${fetched ? `, which is now fetched here as the local branch ${run.branch} (switch with git switch ${run.branch} if the person wants to carry on there)` : ''}. What it said when it finished:\n${run.summary ?? '(nothing)'}${steps.length ? `\nIts steps: ${steps.join('; ')}.` : ''}`
              : `Earlier, this task went to Terra Code in the cloud: “${run.task.slice(0, 500)}”. It worked from GitHub's copy of ${run.base} and pushed to the branch ${run.branch}${fetched ? `, which is now fetched here as origin/${run.branch} (switch with git switch ${run.branch} if the person wants to carry on there)` : ''}. What it said when it finished:\n${run.summary ?? '(nothing)'}${steps.length ? `\nIts steps: ${steps.join('; ')}.` : ''}`
          )
          setCloud(run, events)
          setWhere('local')
          note(`Carrying on here. Terra Code will know what the ${run.where === 'server' ? 'server' : 'cloud'} run did${fetched ? `, and its branch is fetched as ${run.where === 'server' ? '' : 'origin/'}${run.branch}` : ''}.`)
        } catch (error) {
          note(cleanError(error instanceof Error ? error.message : 'That didn’t work.'), true)
        }
      })()
      return
    }
    if (action === 'cancel') void api().invoke('coder:cloud-cancel', id, run.id).then((runs) => runs.forEach((one) => setCloud(one)), (error: Error) => note(cleanError(error.message), true))
    if (action === 'pr')
      void api()
        .invoke('coder:cloud-pr', id, run.id)
        .then(
          (url) => setCloud({ ...run, prUrl: url }),
          (error: Error) => note(cleanError(error.message), true)
        )
    if (action === 'fetch') void api().invoke('coder:cloud-fetch', id, run.id).then((said) => note(said), (error: Error) => note(cleanError(error.message), true))
    if (action === 'steps') void api().invoke('coder:cloud-events', id, run.id).then((events) => setCloud(run, events), () => setCloud(run, null))
  }

  // Unfinished cloud runs are looked at every 20 seconds while this is on screen, and on coming back to it.
  // A run on the person's own server is a quick look over SSH, so every 8.
  const unfinishedRuns = items.filter((item) => item.kind === 'cloud' && !item.run.id.startsWith('pending-') && ['starting', 'queued', 'working'].includes(item.run.state))
  const unfinished = unfinishedRuns.length > 0
  const onServer = unfinishedRuns.some((item) => item.kind === 'cloud' && item.run.where === 'server')
  useEffect(() => {
    if (!unfinished) return
    const id = session.current
    const check = () => {
      if (document.visibilityState !== 'visible') return
      void api()
        .invoke('coder:cloud-runs', id, true)
        .then((runs) => {
          if (session.current === id) runs.forEach((run) => setCloud(run))
        })
        .catch(() => undefined)
    }
    check()
    const timer = setInterval(check, onServer ? 8_000 : 20_000)
    document.addEventListener('visibilitychange', check)
    return () => {
      clearInterval(timer)
      document.removeEventListener('visibilitychange', check)
    }
  }, [unfinished, onServer, chat])

  const rewind = (turnId: string, what: 'both' | 'code' | 'conversation' = 'both') => {
    void api()
      .invoke('coder:rewind', session.current, turnId, what)
      .then(
        async ({ task, files }) => {
          const changed = await api().invoke('coder:changes', session.current)
          const filesBack = `${files} ${files === 1 ? 'file is' : 'files are'} back as ${files === 1 ? 'it was' : 'they were'}`
          setState((current) => {
            // Only the files went back: the conversation stays as it is, with a note.
            if (what === 'code') return { ...current, changes: changed, items: [...current.items.map((item) => (item.kind === 'tool' && item.undoable ? { ...item, undoable: false } : item)), { kind: 'note', text: files ? `Put the code back to before “${task.slice(0, 60)}”: ${filesBack}.` : 'The code was already as it was then.', error: false }] }
            const at = current.items.findIndex((item) => item.kind === 'task' && item.turnId === turnId)
            const kept = at === -1 ? current.items : current.items.slice(0, at)
            const said = what === 'conversation' ? 'Went back in the conversation. The files stay as they are.' : files ? `Rewound: ${filesBack}.` : 'Rewound the conversation.'
            return { ...current, items: [...kept, { kind: 'note', text: said, error: false }], changes: changed, todo: [] }
          })
          if (what !== 'code') setSeed({ text: task, at: Date.now() })
        },
        (error: Error) => note(cleanError(error.message), true)
      )
  }

  const undoStep = (toolId: string, redo: boolean) =>
    void api()
      .invoke('coder:undo-step', session.current, toolId, redo)
      .then(
        async ({ undone }) => {
          const changed = await api().invoke('coder:changes', session.current)
          setState((current) => ({ ...current, changes: changed, items: current.items.map((item) => (item.kind === 'tool' && item.id === toolId ? { ...item, undone } : item)) }))
        },
        (error: Error) => note(cleanError(error.message), true)
      )

  const fork = () =>
    void api()
      .invoke('coder:fork', session.current)
      .then((id) => {
        if (!id) return note('There’s nothing to copy yet.', true)
        onChatRef.current?.(id)
      })

  const exportSession = (format: 'md' | 'html' = 'md') => {
    const first = items.find((item) => item.kind === 'task')
    const title = name || (first && first.kind === 'task' ? (first.shown ?? first.text).slice(0, 80) : 'Terra Code')
    void api().invoke('coder:export', title, format === 'html' ? sessionHtml(title, items, todo) : sessionMarkdown(title, items, todo), format)
  }

  const separateCopy = () => {
    if (items.length > 0) newSession()
    void api()
      .invoke('coder:worktree', session.current)
      .then(
        (made) => {
          setWorktree(made)
          note(`Working in a separate copy on branch ${made.branch}, made from the last commit of ${made.base}. Changes here don’t touch your project until you merge them.`)
        },
        (error: Error) => note(cleanError(error.message), true)
      )
  }

  /** One git step from the branch menu, a card or a command, with what it did as a note. */
  const gitRun = (call: () => Promise<string>, after?: (said: string) => void) => {
    setGitBusy(true)
    void call()
      .then(
        (said) => {
          note(said)
          after?.(said)
        },
        (error: Error) => {
          const message = cleanError(error.message)
          // A merge or pull that stopped on conflicts: the bar above the box offers what to do.
          if (message.startsWith('CONFLICTS: ')) note(message.slice('CONFLICTS: '.length), true)
          else if (/^Possible secret/i.test(message)) {
            note(`${message} Push anyway with /push --force-secrets if you’re sure it isn’t one.`, true)
          } else note(message, true)
        }
      )
      .finally(() => {
        setGitBusy(false)
        setGitTick((count) => count + 1)
      })
  }
  const resolveConflicts = () => {
    if (!git?.conflicts.length) return
    start(resolveConflictsTask(git.conflicts, git.midway), { shown: 'Resolve the merge conflicts' })
  }
  const gitAction = (action: GitAction) => {
    const id = session.current
    if (action === 'refresh') return void refreshGit(true)
    if (action === 'push') return gitRun(() => api().invoke('coder:git-push', id))
    if (action === 'pull') return gitRun(() => api().invoke('coder:git-pull', id))
    if (action === 'sync') return gitRun(async () => `${await api().invoke('coder:git-pull', id)} ${await api().invoke('coder:git-push', id)}`)
    if (action === 'abort') return gitRun(() => api().invoke('coder:git-abort', id))
    if (action === 'resolve') return resolveConflicts()
    // Making a repository lives in the GitHub settings, which link the folder to it and push.
    if (action === 'publish') return openSettings('github')
    if (action.startsWith('explain:')) return void start(`Explain what commit ${action.slice(8)} did and why, from \`git show\`. Don't change anything.`, { shown: `Explain commit ${action.slice(8, 15)}` })
    if (action.startsWith('revert:')) return void start(`Revert commit ${action.slice(7)} with \`git revert --no-edit\`, then say what it undid. If it doesn't revert cleanly, stop and tell me.`, { shown: `Revert commit ${action.slice(7, 14)}` })
    if (action.startsWith('switch:')) return gitRun(() => api().invoke('coder:git-switch', id, action.slice('switch:'.length), false), () => void refresh())
    setCommitting(false)
    setGitCard(action as 'pr' | 'merge-pr' | 'new-branch' | 'merge-branch')
  }
  const gitCardDone = (said: string) => {
    setGitCard(null)
    note(said)
    setGitTick((count) => count + 1)
    refresh()
  }

  /** Slash commands the page handles itself, or turns into a task. False when it's a task as typed. */
  const command = (text: string): boolean => {
    const match = /^\/([\w-]+)(?:\s+([\s\S]*))?$/.exec(text)
    if (!match) return false
    const [, name, rest = ''] = match
    const args = rest.trim()
    switch (name) {
      case 'init':
        start(CODER_INIT_TASK, { shown: text })
        return true
      case 'review': {
        // A pull request by number is read on GitHub, and its findings can be posted back there.
        const pull = /^#?(\d+)$/.exec(args)
        if (pull) start(reviewPrTask(Number(pull[1])), { shown: text })
        else start(reviewTask(args || null), { shown: text, runMode: 'review' })
        return true
      }
      case 'fix-ci':
        start(fixCiTask(status?.branch ?? null), { shown: text })
        return true
      case 'compact':
        if (working) {
          note('Wait for Terra Code to finish, or stop it, before compacting.', true)
          return true
        }
        note('Summarising the conversation so far…')
        void api()
          .invoke('coder:compact', session.current)
          .then(
            (done) => !done && note('There’s too little so far to summarise.'),
            (error: Error) => note(cleanError(error.message), true)
          )
        return true
      case 'undo': {
        const last = [...items].reverse().find((item) => item.kind === 'task' && item.turnId)
        if (last && last.kind === 'task' && last.turnId) rewind(last.turnId)
        else note('There’s nothing to undo yet.', true)
        return true
      }
      case 'remember':
        if (!args) {
          note('Write the note after /remember, such as /remember tests need the database running.', true)
          return true
        }
        remember(args)
        return true
      case 'context':
        void api()
          .invoke('coder:context', session.current, mode)
          .then(
            (breakdown) => setState((current) => ({ ...current, items: [...current.items, { kind: 'context', breakdown }] })),
            (error: Error) => note(cleanError(error.message), true)
          )
        return true
      case 'doctor':
        note('Checking Terra Code’s setup…')
        void api()
          .invoke('coder:doctor')
          .then(
            (list) => setState((current) => ({ ...current, items: [...current.items.filter((item) => !(item.kind === 'note' && item.text === 'Checking Terra Code’s setup…')), { kind: 'doctor', items: list }] })),
            (error: Error) => note(cleanError(error.message), true)
          )
        return true
      case 'style': {
        const wanted = CODER_STYLES.find((option) => option.id === args.toLowerCase() || option.label.toLowerCase() === args.toLowerCase())
        const current = CODER_STYLES.find((option) => option.id === (prefs?.coderStyle ?? 'default'))!
        if (!args) note(`Style: ${current.label}. ${current.hint}. Choose with /style default, explanatory or learning.`)
        else if (!wanted) note(`There’s no ${args} style. Try default, explanatory or learning.`, true)
        else {
          updatePrefs({ coderStyle: wanted.id })
          note(`Style set to ${wanted.label}: ${wanted.hint.toLowerCase()}. It applies from the next message.`)
        }
        return true
      }
      case 'security-review':
        start(securityReviewTask(args || null), { shown: text, runMode: 'review' })
        return true
      case 'commit':
        if (!status?.git && !worktree) note('This folder isn’t a git repository yet. Link it to GitHub in Terra Code settings, or ask Terra Code to run git init.', true)
        else {
          setGitCard(null)
          setCommitting(true)
        }
        return true
      case 'push':
      case 'pull':
      case 'sync':
        if (!git?.remote) note('This project has no remote yet. Link it to GitHub in Terra Code settings.', true)
        else if (name === 'push' && args === '--force-secrets') gitRun(() => api().invoke('coder:git-push', session.current, true))
        else gitAction(name as 'push' | 'pull' | 'sync')
        return true
      case 'pr':
        if (!git?.repo) note('This project isn’t on GitHub yet. Link it in Terra Code settings.', true)
        else if (git.pr?.state === 'open') note(`This branch already has pull request #${git.pr.number} (${git.pr.title}). /merge merges it.`)
        else gitAction('pr')
        return true
      case 'merge': {
        const target = args.replace(/^#/, '')
        if (!git) note('This folder isn’t a git repository.', true)
        else if (!target && git.pr?.state === 'open') gitAction('merge-pr')
        else if (!target) gitAction('merge-branch')
        else if (/^\d+$/.test(target)) {
          if (git.pr?.number === Number(target)) gitAction('merge-pr')
          else note(`Switch to #${target}’s branch first; /merge then merges it.`, true)
        } else gitRun(() => api().invoke('coder:git-merge', session.current, target))
        return true
      }
      case 'branch':
        if (!git) note('This folder isn’t a git repository.', true)
        else if (!args) gitAction('new-branch')
        else gitRun(() => api().invoke('coder:git-switch', session.current, args, !git.branches.includes(args)), () => void refresh())
        return true
      case 'pr-comments': {
        const pull = /^#?(\d+)$/.exec(args)
        start(prCommentsTask(pull ? Number(pull[1]) : null), { shown: text })
        return true
      }
      case 'model':
        setModelMenu((count) => count + 1)
        return true
      case 'clear':
        newSession()
        return true
      case 'fork':
        fork()
        return true
      case 'export':
        exportSession()
        return true
      case 'effort': {
        const wanted = args.toLowerCase().replace(/[\s-]/g, '')
        const level = wanted === 'auto' ? null : CODER_EFFORTS.find((option) => option.id === wanted || option.label.toLowerCase().replace(/\s/g, '') === wanted)?.id
        if (!args) note(`Thinking: ${effortLabel(effort)}. Choose with /effort low, medium, high, xhigh, max or auto.`)
        else if (level === undefined) note(`There’s no ${args} level. Try low, medium, high, xhigh, max or auto.`, true)
        else {
          chooseEffort(level)
          note(`Thinking set to ${effortLabel(level)}.`)
        }
        return true
      }
      case 'agents':
      case 'cost':
      case 'stats':
        setPanelTab('session')
        togglePanel(true)
        return true
      case 'settings':
      case 'permissions':
      case 'mcp':
      case 'plugin':
      case 'plugins':
      case 'hooks':
      case 'statusline':
        openSettings(name === 'mcp' ? 'mcp' : name === 'permissions' ? 'mode' : name.startsWith('plugin') ? 'plugins' : name === 'hooks' ? 'hooks' : name === 'statusline' ? 'statusline' : null)
        return true
      case 'add-dir':
        void api()
          .invoke('coder:add-dir', args || null)
          .then(
            (dirs) => {
              if (dirs) note(`Terra Code may also read and edit ${dirs.length === 1 ? dirs[0] : `${dirs.length} folders: ${dirs.join(', ')}`}, from the next message. Change this under More folders in settings.`)
            },
            (error: Error) => note(cleanError(error.message), true)
          )
        return true
      case 'todo':
        if (!args) note('Write the step after /todo, such as /todo add tests for the parser.', true)
        else changeTodo([...todo, { text: args.slice(0, 300), done: false }])
        return true
      case 'cloud':
      case 'server':
        if (!args) {
          setWhere(name)
          openSettings(null)
          setPanelTab('session')
          note(name === 'server' ? (prefs?.coderServer ? `New tasks in this session run on ${prefs.coderServer}. Switch back under Runs on, in the session panel.` : 'Add your server under Runs on, in the session panel: user@host, or a name from ~/.ssh/config.') : 'New tasks in this session run on GitHub Actions. Switch back under Runs on, in the session panel.')
        } else if (working) note('Wait for Terra Code to finish here first.', true)
        else startCloud(args, text, name === 'server' ? 'server' : 'github')
        return true
      case 'help':
        setState((current) => ({ ...current, items: [...current.items, { kind: 'text', text: HELP }] }))
        return true
      case 'memory':
        void api()
          .invoke('coder:open-file', session.current, 'TERRA.md', null)
          .then(
            () => note('Opened TERRA.md in your editor. Terra Code reads it at the start of each message.'),
            () => note('There’s no TERRA.md here yet. /init writes one, and /remember or # adds a line.', true)
          )
        return true
      case 'rename': {
        // A session is only in the list once its first message is saved.
        if (!items.some((item) => item.kind === 'task')) {
          note('Send a message first. The session can be named once it’s saved.', true)
          return true
        }
        const id = session.current
        void api()
          .invoke('chats:flag', id, { name: args || null })
          .then(
            () => {
              onChatRef.current?.(id)
              note(args ? `Named this session “${args.replace(/\s+/g, ' ').slice(0, 80)}”.` : 'This session is titled by its first message again.')
            },
            (error: Error) => note(cleanError(error.message), true)
          )
        return true
      }
      case 'resume':
        if (onShowSessions) onShowSessions()
        else note('Saved sessions are listed in the assistant, at sc://assistant.', true)
        return true
      case 'release-notes': {
        const latest = WHATS_NEW[0]
        if (latest) setState((current) => ({ ...current, items: [...current.items, { kind: 'text', text: `**What’s new in scTerra ${latest.version}**\n\n${latest.items.map((line) => `- ${line}`).join('\n')}` }] }))
        return true
      }
      default:
        return false
    }
  }

  /** A line for TERRA.md, from /remember or `# ` at the start of the box. */
  const remember = (line: string) =>
    void api()
      .invoke('coder:remember', line)
      .then(
        () => note(`Added to TERRA.md: ${line}`),
        (error: Error) => note(cleanError(error.message), true)
      )

  /** A command the person runs themselves with `!`: it shows here, and the model hears what it printed. */
  const runShell = (line: string) => {
    if (!line) return note('Write a command after the !, such as !git status.', true)
    const id = crypto.randomUUID()
    const done = (patch: Partial<Extract<Item, { kind: 'shell' }>>) => setState((current) => ({ ...current, items: current.items.map((item) => (item.kind === 'shell' && item.id === id ? { ...item, ...patch } : item)) }))
    setState((current) => ({ ...current, items: [...current.items, { kind: 'shell', id, command: line, output: '' }] }))
    void api()
      .invoke('coder:shell', session.current, line)
      .then(
        (result) => done({ output: result.output, code: result.code, ms: result.ms }),
        (error: Error) => done({ output: cleanError(error.message), code: null })
      )
  }

  const send = ({ text, images, mentions, shown }: SendPayload) => {
    if (!status?.folder) return
    // A floating panel covers the conversation, and what's sent shows there.
    if (narrow) setFloatOpen(false)
    if (text.startsWith('!') && !images.length) return runShell(text.slice(1).trim())
    if (text.startsWith('# ') && !images.length) return remember(text.slice(2).trim())
    if (!status.ready) return
    if (text.startsWith('/') && !images.length && command(text)) return
    const task = text || 'What’s in this picture?'
    if ((where === 'cloud' || where === 'server') && !working) {
      if (images.length) return note(`Pictures can’t go to ${where === 'server' ? 'your server' : 'the cloud'} yet. Send this one on this computer.`, true)
      return startCloud(task)
    }
    if (!working) return start(task, { images, mentions, shown })
    // It reads this at its next step. If it has only just finished, this starts it again instead.
    setState((current) => ({ ...current, items: [...current.items, { kind: 'task', text: task }] }))
    void api()
      .invoke('coder:steer', session.current, task)
      .then((taken) => {
        if (!taken) start(task, { show: false, images, mentions })
      })
  }

  // A task handed over from the chat (/code …) or the command line starts once the folder and model are ready.
  const [cliTask, setCliTask] = useState<string | null>(null)
  useEffect(() => {
    void api().invoke('coder:pending').then((pending) => pending && setCliTask(pending.task))
  }, [])
  const handed = initialTask ?? cliTask
  useEffect(() => {
    if (!handed || !status) return
    const taken = () => {
      if (initialTask) onInitialTaskTaken?.()
      setCliTask(null)
    }
    if (status.folder && status.ready && !working) {
      taken()
      start(handed)
    } else if (!status.folder || !status.ready) {
      taken()
      setSeed({ text: handed, at: Date.now() })
    }
  }, [handed, initialTask, status, working, start, onInitialTaskTaken])

  const retry = () => {
    if (!lastTask.current || working) return
    setState((current) => ({ ...current, items: current.items.filter((item, index) => !(index === current.items.length - 1 && item.kind === 'note')) }))
    const { text, options } = lastTask.current
    start(text, { show: false, ...options })
  }

  const answer = (id: string, choice: CoderAnswer) => {
    setState((current) => ({ ...current, items: current.items.map((item) => (item.kind === 'approval' && item.id === id ? { ...item, answer: choice } : item)) }))
    void api().invoke('coder:answer', id, choice)
  }

  const closeScreen = useCallback(() => setScreen('log'), [])

  const pickFolder = () =>
    void api()
      .invoke('coder:pick-folder')
      .then((folder) => {
        if (!folder) return
        newSession()
        refresh()
        loadCommands()
      })

  /** Settings live in the session panel, opened on their own tab. */
  function openSettings(focus: string | null = null) {
    setScreen('log')
    setPanelTab('settings')
    setSettingsFocus(focus)
    togglePanel(true)
  }

  const updatePrefs = (patch: Partial<Settings>) => {
    setPrefs((current) => current && { ...current, ...patch })
    void api().invoke('settings:set', patch)
  }

  modeRef.current = mode
  const chooseMode = (coderMode: CoderMode) => {
    setMode(coderMode)
    void api().invoke('settings:set', { coderMode })
  }

  /** For this session, and as where new ones start. */
  function chooseEffort(coderEffort: CoderEffort | null) {
    if (coderEffort !== null && !isCoderEffort(coderEffort)) return
    setEffort(coderEffort)
    setPrefs((current) => current && { ...current, coderEffort })
    void api().invoke('settings:set', { coderEffort })
  }

  const helpers = useMemo<Helpers>(() => {
    const runs = new Map(state.agents.map((run) => [run.id, run]))
    const steps = new Map<string, ToolItem[]>()
    for (const item of items) if (item.kind === 'tool' && item.agent) steps.set(item.agent, [...(steps.get(item.agent) ?? []), item])
    return { runs, steps }
  }, [items, state.agents])

  const history = useMemo(() => items.flatMap((item) => (item.kind === 'task' ? [item.shown ?? item.text] : [])).slice(-50), [items])

  // A plan made in plan mode, once it's finished: the last reply after the last message, if that was a plan.
  const plan = useMemo(() => {
    if (working) return null
    const at = items.findLastIndex((item) => item.kind === 'task')
    const task = items[at]
    if (!task || task.kind !== 'task' || task.mode !== 'plan') return null
    const reply = items.slice(at + 1).findLast((item) => item.kind === 'text')
    return reply && reply.kind === 'text' ? reply.text : null
  }, [items, working])
  const blocks = useMemo(() => {
    const out: (Exclude<Item, ToolItem> | { kind: 'tools'; tools: ToolItem[] })[] = []
    for (const item of items) {
      const last = out.at(-1)
      // The checklist has its own place, so its updates needn't fill the conversation too. Questions have their card.
      if (item.kind === 'tool' && (item.tool === 'todo' || item.tool === 'ask')) continue
      // A helper's own steps show inside its card.
      if (item.kind === 'tool' && item.agent) continue
      if (item.kind === 'reasoning' && !showReasoning) continue
      // The card says what's being asked, and an allowed step carries on as its own row.
      if (item.kind === 'approval' && (item.answer === 'allow' || item.answer === 'always')) continue
      // Waiting, the card stands for the step; declined, its "Declined" line does.
      const step = last?.kind === 'tools' ? last.tools.at(-1) : undefined
      // A helper waiting on its own step's approval keeps its card.
      const isHelper = !!step && (step.tool === 'agent' || step.tool === 'explore')
      if (item.kind === 'approval' && last?.kind === 'tools' && !isHelper && ((item.answer === null && step?.ok === null) || (item.answer === 'deny' && step?.ok !== true))) {
        last.tools.pop()
        if (last.tools.length === 0) out.pop()
      }
      // Helpers keep a block of their own, so their cards never fold away with other steps.
      const helperStep = (tool: ToolItem) => tool.tool === 'agent' || tool.tool === 'explore'
      if (item.kind !== 'tool') out.push(item)
      else if (last?.kind === 'tools' && helperStep(last.tools[0]!) === helperStep(item)) last.tools.push(item)
      else out.push({ kind: 'tools', tools: [item] })
    }
    return out
  }, [items, showReasoning])

  // After a new session's first reply, the quick model gives it a short name, unless it has one.
  const firstTaskText = items.find((item): item is Extract<Item, { kind: 'task' }> => item.kind === 'task')?.text ?? null
  const taskCount = items.filter((item) => item.kind === 'task').length
  useEffect(() => {
    const id = session.current
    if (working || name || taskCount !== 1 || !firstTaskText || prefs?.coderAutoName === false || !status?.ready || named.current.has(id)) return
    if (!items.some((item) => item.kind === 'text')) return
    named.current.add(id)
    void api()
      .invoke('coder:suggest-name', firstTaskText)
      .then((suggested) => (suggested ? api().invoke('chats:flag', id, { name: suggested }).then(() => onChatRef.current?.(id)) : undefined))
      .catch(() => undefined)
  }, [working, name, taskCount, firstTaskText, prefs?.coderAutoName, status?.ready, items])

  // Pinned files belong to the project, and come back with it.
  const pinsKey = status?.folder ? `terra-code:pins:${status.folder}` : null
  useEffect(() => {
    try {
      setPinsState(pinsKey ? (JSON.parse(localStorage.getItem(pinsKey) ?? '[]') as string[]).filter((one) => typeof one === 'string').slice(0, 6) : [])
    } catch {
      setPinsState([])
    }
  }, [pinsKey])
  const setPins = (next: string[]) => {
    setPinsState(next)
    try {
      if (pinsKey) localStorage.setItem(pinsKey, JSON.stringify(next))
    } catch {
      // They stay for this visit.
    }
  }
  // Ctrl Shift P opens the command palette from anywhere on the page, and Ctrl ` the terminal, as in editors.
  useEffect(() => {
    const open = (event: KeyboardEvent) => {
      if ((event.ctrlKey || event.metaKey) && event.shiftKey && event.key.toLowerCase() === 'p') {
        event.preventDefault()
        setPaletteOpen(true)
      }
      if (event.ctrlKey && !event.shiftKey && event.code === 'Backquote') {
        event.preventDefault()
        setTerminalOpen((open) => !open)
      }
    }
    addEventListener('keydown', open)
    return () => removeEventListener('keydown', open)
  }, [])

  if (statusError) return <p className="p-6 text-sm text-danger">{statusError}</p>
  if (!status) return null
  const waiting = items.some((item) => (item.kind === 'approval' && item.answer === null) || (item.kind === 'question' && item.answers === undefined))
  const stopTool = (id: string) => void api().invoke('coder:stop-tool', session.current, id)

  const closeHostedNote = () => {
    setHostedNoteClosed(true)
    try {
      localStorage.setItem(HOSTED_NOTE_KEY, '1')
    } catch {
      // It just comes back next time.
    }
  }

  const worktreeAction = (action: 'coder:worktree-merge' | 'coder:worktree-remove') =>
    void api()
      .invoke(action, session.current)
      .then(
        (said) => {
          if (action === 'coder:worktree-remove') {
            setWorktree(null)
            newSession()
            note('Removed the separate copy.')
          } else note(said ? `Merged into ${worktree?.base}: ${String(said).split('\n')[0]}` : `Merged into ${worktree?.base}.`)
        },
        (error: Error) => note(cleanError(error.message), true)
      )

  const stepActions = { undo: undoStep, busy: working, send: (task: string) => send({ text: task, images: [], mentions: [] }) }
  const finalTask = items.findLast((item): item is Extract<Item, { kind: 'task' }> => item.kind === 'task')
  const firstTask = items.find((item): item is Extract<Item, { kind: 'task' }> => item.kind === 'task')
  const title = name || (firstTask ? (firstTask.shown ?? firstTask.text).split('\n')[0]! : null)
  const compactNow = () => command('/compact')
  const panelBeside = panelOpen && !narrow && screen === 'log'
  const panelFloating = floatOpen && narrow && screen === 'log'
  const modelName = model?.model ?? status.model ?? 'No model'
  // The panel shows the checklist itself, so above the box it only shows while the panel is closed.
  const strip = !panelBeside && !panelFloating

  const paletteEntries: PaletteEntry[] = [
    { id: 'new', group: 'Session', label: 'New session', icon: Plus, run: newSession },
    { id: 'board', group: 'Session', label: 'All sessions', hint: 'as a board', icon: LayoutGrid, disabled: !onShowBoard, run: () => onShowBoard?.() },
    { id: 'rename', group: 'Session', label: 'Rename this session', icon: PenLine, disabled: !title, run: () => setRenaming(true) },
    { id: 'review', group: 'Session', label: 'Review changes', hint: `${changes.length} ${changes.length === 1 ? 'file' : 'files'}`, icon: FileSearch, disabled: changes.length === 0, run: () => openReview(null) },
    { id: 'commit', group: 'Session', label: 'Commit', icon: GitCommitHorizontal, disabled: changes.length === 0 || !(status.git || worktree) || working, run: () => setCommitting(true) },
    { id: 'panel', group: 'Session', label: shown ? 'Hide the session panel' : 'Show the session panel', icon: PanelRight, disabled: screen !== 'log', run: () => togglePanel() },
    { id: 'terminal', group: 'Session', label: terminalOpen ? 'Close the terminal' : 'Open a terminal', hint: 'in the project folder', icon: SquareTerminal, keys: 'Ctrl `', disabled: !status.folder, run: () => setTerminalOpen(!terminalOpen) },
    { id: 'files', group: 'Session', label: 'Files', hint: 'attach or pin a project file', icon: FolderTree, run: () => (setPanelTab('files'), togglePanel(true)) },
    { id: 'settings', group: 'Session', label: 'Terra Code settings', icon: SlidersHorizontal, run: () => openSettings(null) },
    { id: 'compact', group: 'Session', label: 'Compact the conversation', icon: Minus, disabled: items.length === 0 || working, run: compactNow },
    { id: 'context', group: 'Session', label: 'What fills the model’s memory', icon: Braces, run: () => void command('/context') },
    { id: 'doctor', group: 'Session', label: 'Check Terra Code’s setup', icon: Stethoscope, run: () => void command('/doctor') },
    { id: 'md', group: 'Session', label: 'Save as Markdown', icon: Download, disabled: items.length === 0, run: () => exportSession('md') },
    { id: 'html', group: 'Session', label: 'Save as a page', icon: FileCode, disabled: items.length === 0, run: () => exportSession('html') },
    { id: 'keys', group: 'Session', label: 'Keyboard shortcuts', icon: Keyboard, keys: '?', run: () => setKeysRequest((count) => count + 1) },
    ...MODES.map((option) => ({ id: `mode:${option.id}`, group: 'Mode', label: `${option.label}${option.id === mode ? ' (now)' : ''}`, hint: option.hint, icon: Shield, run: () => chooseMode(option.id) })),
    { id: 'model', group: 'Model', label: 'Choose the model', hint: modelName, icon: Cpu, run: () => setModelMenu((count) => count + 1) },
    ...[null, ...CODER_EFFORTS.map((option) => option.id)].map((level) => ({ id: `effort:${level ?? 'auto'}`, group: 'Model', label: `Thinking: ${effortLabel(level)}${level === effort ? ' (now)' : ''}`, icon: Brain, run: () => chooseEffort(level) })),
    ...sessions
      .filter((other) => isCodeChat(other.id) && !other.archived && other.id !== session.current)
      .sort((a, b) => b.updatedAt - a.updatedAt)
      .slice(0, 30)
      .map((other) => ({ id: `chat:${other.id}`, group: 'Sessions', label: other.name ?? other.title, hint: other.folder?.split(/[\\/]/).filter(Boolean).at(-1), icon: MessageSquare, run: () => (location.href = `sc://assistant/?chat=${encodeURIComponent(other.id)}`) }))
  ]
  const controls = (
    <>
      <Button variant="ghost" onClick={pickFolder} title={status.folder ? `${status.folder}\nChoose another folder` : undefined} className="min-w-0 shrink! px-2">
        <FolderOpen aria-hidden size={13} strokeWidth={1.75} className="shrink-0" />
        <span className="max-w-48 truncate @max-[400px]:hidden">{status.folder ? folderName(status.folder) : 'Choose a project folder'}</span>
      </Button>
      {git && !worktree && (
        <div className="min-w-0 shrink @max-[520px]:hidden">
          <GitMenu session={session.current} git={git} busy={gitBusy} working={working} onAction={gitAction} />
        </div>
      )}
      {!git && status.branch && !worktree && (
        <span title={`On branch ${status.branch}`} className="flex h-6 min-w-0 shrink items-center gap-1 rounded-md px-1.5 font-mono text-2xs text-text-faint @max-[640px]:hidden">
          <GitBranch aria-hidden size={12} strokeWidth={1.75} className="shrink-0" />
          <span className="truncate">{status.branch}</span>
        </span>
      )}
      {worktree && (
        <Menu
          label={`Separate copy on ${worktree.branch}`}
          className="min-w-0 shrink"
          trigger={(props) => (
            <button type="button" {...props} aria-label={`Separate copy on ${worktree.branch}`} className="flex h-7 min-w-0 items-center gap-1 rounded-md px-1.5 font-mono text-2xs text-text-muted transition-colors hover:bg-surface-hover hover:text-text aria-expanded:bg-surface-hover">
              <GitBranch aria-hidden size={12} strokeWidth={1.75} className="shrink-0" />
              <span className="truncate">{worktree.branch}</span>
            </button>
          )}
        >
          {(close) => (
            <>
              <MenuLabel>This session works in its own copy, made from {worktree.base}.</MenuLabel>
              <MenuItem icon={menuIcon(GitBranch)} label={`Merge into ${worktree.base}`} hint="Commit here first" disabled={working} onClick={() => (close(), worktreeAction('coder:worktree-merge'))} />
              <MenuItem icon={menuIcon(FolderTree)} label="Show the copy’s folder" onClick={() => (close(), void api().invoke('browser:open', `file://${worktree.path}`))} />
              <MenuSeparator />
              <MenuItem icon={menuIcon(Trash2)} label="Remove the copy" hint="Its branch stays if it isn’t merged" danger disabled={working} onClick={() => (close(), worktreeAction('coder:worktree-remove'))} />
            </>
          )}
        </Menu>
      )}
      {title && (
        <>
          <span aria-hidden className="h-4 w-px shrink-0 bg-border @max-[560px]:hidden" />
          {renaming ? (
            <input
              autoFocus
              aria-label="Name this session"
              defaultValue={title}
              maxLength={80}
              onFocus={(e) => e.currentTarget.select()}
              onBlur={() => setRenaming(false)}
              onKeyDown={(e) => {
                if (e.key === 'Escape') setRenaming(false)
                if (e.key !== 'Enter') return
                const next = e.currentTarget.value.trim()
                setRenaming(false)
                if (next && next !== title) command(`/rename ${next}`)
              }}
              className="h-7 min-w-0 flex-1 rounded-md border border-border-strong bg-field px-2 text-xs outline-none @max-[560px]:hidden"
            />
          ) : (
            <button type="button" title={`${title}\nClick to rename`} onClick={() => setRenaming(true)} className="h-7 min-w-0 shrink truncate rounded-md px-1.5 text-left text-xs text-text-muted transition-colors hover:bg-surface-hover hover:text-text @max-[560px]:hidden">
              {title}
            </button>
          )}
        </>
      )}
      <div className="ml-auto flex shrink-0 items-center gap-0.5">
        <IconButton size="sm" label={terminalOpen ? 'Close the terminal' : 'Terminal'} shortcut="Ctrl `" aria-pressed={terminalOpen} disabled={!status.folder} onClick={() => setTerminalOpen(!terminalOpen)}>
          <SquareTerminal size={14} strokeWidth={1.75} />
        </IconButton>
        <IconButton size="sm" label="New session" onClick={newSession}>
          <Plus size={14} strokeWidth={1.75} />
        </IconButton>
        <BarMenu label="More" icon={<MoreHorizontal size={14} strokeWidth={1.75} />}>
          {(close) => (
            <>
              <MenuItem icon={menuIcon(Command)} label="Command palette" hint="Every action, mode and session · Ctrl Shift P" onClick={() => (close(), setPaletteOpen(true))} />
              {onShowBoard && <MenuItem icon={menuIcon(LayoutGrid)} label="All sessions" hint="A board of what’s working and what needs you" onClick={() => (close(), onShowBoard())} />}
              <MenuSeparator />
              {/* What only a session has waits for one, rather than sitting greyed out before it starts. */}
              {(title || items.length > 0) && <MenuItem icon={menuIcon(PenLine)} label="Rename" disabled={!title} onClick={() => (close(), setRenaming(true))} />}
              {status.git && !worktree && <MenuItem icon={menuIcon(GitBranch)} label="New session in a separate copy" hint="Its own git worktree, so sessions can run side by side" onClick={() => (close(), separateCopy())} />}
              {items.length > 0 && (
                <>
                  <MenuItem icon={menuIcon(Copy)} label="Carry on in a copy" hint="This conversation, as a new chat" disabled={working} onClick={() => (close(), fork())} />
                  <MenuSeparator />
                  <MenuItem icon={menuIcon(Download)} label="Save as Markdown" onClick={() => (close(), exportSession('md'))} />
                  <MenuItem icon={menuIcon(FileCode)} label="Save as a page" hint="To send someone, or attach to a pull request" onClick={() => (close(), exportSession('html'))} />
                </>
              )}
              {status.folder && <MenuItem icon={menuIcon(FolderTree)} label="Show the folder" onClick={() => (close(), void api().invoke('coder:open-folder'))} />}
            </>
          )}
        </BarMenu>
        <span aria-hidden className="mx-1 h-4 w-px bg-border @max-[400px]:hidden" />
        <IconButton size="sm" label={shown ? 'Hide the session panel' : 'Show the session panel'} aria-pressed={shown && screen === 'log'} disabled={screen !== 'log'} onClick={() => togglePanel()}>
          <PanelRight size={14} strokeWidth={1.75} />
        </IconButton>
      </div>
    </>
  )

  // Floating, the panel covers the conversation, so anything it starts there needs it out of the way.
  const fromPanel = <A extends unknown[]>(action: (...args: A) => void) => (...args: A) => {
    if (narrow) setFloatOpen(false)
    action(...args)
  }
  const panel = (
    <SessionPanel
      sessionId={session.current}
      status={status}
      worktree={worktree}
      mode={mode}
      onMode={chooseMode}
      model={model}
      onModel={setModel}
      modelName={modelName}
      providerName={model?.providerName ?? status.providerName}
      effort={effort}
      onEffort={chooseEffort}
      prefs={prefs}
      onPrefs={updatePrefs}
      state={state}
      tab={panelTab}
      onTab={(next) => {
        setPanelTab(next)
        setSettingsFocus(null)
      }}
      settingsFocus={settingsFocus}
      onSetupChanged={loadCommands}
      onClose={() => togglePanel(false)}
      onOpenFolder={() => void api().invoke('coder:open-folder')}
      onReview={(path) => openReview(path ?? null)}
      onCommit={fromPanel(() => setCommitting(true))}
      onCompact={fromPanel(compactNow)}
      onStopJob={(id) => void api().invoke('coder:job-stop', session.current, id)}
      onTodo={changeTodo}
      onParallel={fromPanel(parallel)}
      where={where}
      onWhere={setWhere}
      cloudPr={cloudPr}
      onCloudPr={setCloudPr}
      onOpenSettings={openSettings}
      onOpenFile={(path) => void api().invoke('coder:open-file', session.current, path, null).catch((error: Error) => note(cleanError(error.message), true))}
      onAttach={fromPanel((path: string) => setAttachRequest({ path, at: Date.now() }))}
      pins={pins}
      onPin={(path: string) => setPins(pins.includes(path) ? pins.filter((one) => one !== path) : [...pins, path].slice(-6))}
    />
  )

  return (
    <div ref={rootRef} className="relative flex h-full min-w-0 flex-col">
      {paletteOpen && <CodePalette entries={paletteEntries} onClose={() => setPaletteOpen(false)} searchMessages={searchSessionMessages} onOpenMessage={openMessageHit} />}
      <div className="@container relative z-40 flex h-11 shrink-0 items-center gap-1.5 border-b border-border px-3">
        {leading}
        {controls}
      </div>

      <div className="relative flex min-h-0 flex-1">
        <div className="flex min-w-0 flex-1 flex-col">
          {screen === 'review' && (
            <ReviewScreen
              session={session.current}
              files={changes}
              busy={working}
              focus={reviewFocus}
              onClose={closeScreen}
              onSendComments={(text) => {
                setScreen('log')
                send({ text, images: [], mentions: [] })
              }}
              onChange={(files, said) => setState((current) => ({ ...current, changes: files, items: said ? [...current.items, { kind: 'note', text: said, error: false }] : current.items }))}
            />
          )}

          <div className="relative flex min-h-0 flex-1 flex-col" hidden={screen !== 'log'}>
            <div
              ref={logRef}
              role="log"
              aria-label="Terra Code"
              onScroll={(e) => {
                const log = e.currentTarget
                setAwayFromEnd(log.scrollHeight - log.scrollTop - log.clientHeight > 400)
              }}
              className="sc-scroll-quiet min-h-0 flex-1 overflow-y-auto"
            >
              <div className="mx-auto flex max-w-200 flex-col gap-3 px-6 py-6 max-[760px]:px-3">
                {status.hosted && !hostedNoteClosed && (
                  <Notice
                    icon={<KeyRound size={13} strokeWidth={1.75} />}
                    onClose={closeHostedNote}
                    action={
                      <a href="sc://ai/" className="text-accent hover:text-accent-hover">
                        Add a key
                      </a>
                    }
                  >
                    Coding uses many requests. Your own API key avoids the free {status.providerName ?? 'scTerra AI'} daily limit.
                  </Notice>
                )}
                {items.length === 0 && (
                  <div className="flex flex-col gap-6 pt-[10vh]">
                    <div className="flex flex-col gap-1.5">
                      <h2 className="text-xl font-semibold tracking-[-0.02em]">{status.folder ? `What should we do in ${folderName(status.folder)}?` : 'Pick a project to work on'}</h2>
                      <p className="max-w-130 text-sm text-text-muted">
                        {status.folder ? 'Terra Code reads your files, edits them and runs commands such as tests. Type / for commands, @ to attach a file or tab, and ! to run a command yourself.' : 'Terra Code can only reach files inside the folder you choose, and asks before running anything.'}
                      </p>
                    </div>
                    {!status.folder && (
                      <div className="flex flex-wrap gap-1.5">
                        <Button variant="primary" onClick={pickFolder}>
                          <FolderOpen aria-hidden size={13} strokeWidth={1.75} />
                          Choose a project folder
                        </Button>
                        <Button aria-expanded={cloning} onClick={() => setCloning(!cloning)}>
                          <CloneIcon aria-hidden size={13} strokeWidth={1.75} />
                          Clone from GitHub
                        </Button>
                      </div>
                    )}
                    {!status.folder && !cloning && (
                      <ul aria-label="Where’s your project?" className="flex max-w-130 flex-col gap-1.5 text-xs text-text-muted">
                        <li>
                          <span className="font-medium text-text">Already on this computer?</span> Choose its folder. If it came from GitHub, Terra Code finds the repository by itself, so there’s nothing to clone.
                        </li>
                        <li>
                          <span className="font-medium text-text">Only on GitHub?</span> Clone it: pick the repository and where the copy should go.
                        </li>
                        <li>
                          <span className="font-medium text-text">Not on GitHub yet?</span> Choose its folder, then Settings → GitHub can make a repository for it.
                        </li>
                      </ul>
                    )}
                    {!status.folder && cloning && (
                      <CloneCard
                        onClose={() => setCloning(false)}
                        onConnect={() => openSettings('github')}
                        onCloned={() => {
                          setCloning(false)
                          newSession()
                          refresh()
                          loadCommands()
                        }}
                      />
                    )}
                    {status.folder && !(status.ready && setupShown !== false) && <GithubStartLine folder={status.folder} onSetUp={() => openSettings('github')} />}
                    {status.folder && status.ready && <SetupCard folder={status.folder} onShown={setSetupShown} aside={<GithubStartLine folder={status.folder} onSetUp={() => openSettings('github')} />} onStart={(task, shown) => start(task, { shown })} />}
                    {status.folder && status.ready && setupShown === false && status.git && (
                      issuePicking ? (
                        <IssuePicker
                          session={session.current}
                          onClose={() => setIssuePicking(false)}
                          onConnect={() => openSettings('github')}
                          onPick={(issue) => {
                            setIssuePicking(false)
                            start(issueTask(issue), { shown: `Work on issue #${issue.number}: ${issue.title}` })
                          }}
                        />
                      ) : (
                        <button type="button" onClick={() => setIssuePicking(true)} className="-mb-2 flex h-8 items-center gap-2 self-start rounded-md px-2 text-sm text-text-muted transition-colors hover:bg-surface-hover hover:text-text">
                          <CircleDot aria-hidden size={14} strokeWidth={1.75} className="shrink-0" />
                          Start from a GitHub issue
                        </button>
                      )
                    )}
                    {status.folder && status.ready && setupShown === false && (
                      <div className="grid grid-cols-2 gap-2 max-[640px]:grid-cols-1">
                        {STARTERS.map((starter) => (
                          <button key={starter.label} type="button" onClick={() => send({ text: starter.task, images: [], mentions: [] })} className="group flex h-11 min-w-0 items-center gap-2.5 rounded-lg border border-border px-3 text-left transition-colors hover:border-border-strong hover:bg-surface-hover">
                            <starter.icon aria-hidden size={14} strokeWidth={1.75} className="shrink-0 text-text-faint transition-colors group-hover:text-text-muted" />
                            <span className="min-w-0 flex-1 truncate text-sm">{starter.label}</span>
                            <ArrowUp aria-hidden size={13} strokeWidth={1.75} className="shrink-0 rotate-45 text-text-faint opacity-0 transition-opacity group-hover:opacity-100" />
                          </button>
                        ))}
                      </div>
                    )}
                    {!status.ready && (
                      <p className="text-sm text-text-muted">
                        It needs a model first.{' '}
                        <a href="sc://ai/" className="text-accent hover:text-accent-hover">
                          Open AI settings
                        </a>
                      </p>
                    )}
                  </div>
                )}
                <StepActions.Provider value={stepActions}>
                {blocks.map((item, i) => {
                  switch (item.kind) {
                    case 'task':
                      return (
                        <TaskBubble
                          key={i}
                          item={item}
                          canRewind={!!item.turnId && !working}
                          onRewind={(what) => rewind(item.turnId!, what)}
                          onRetryWith={item === finalTask && item.turnId && !working ? (pick) => (setModel(pick), rewind(item.turnId!, 'both')) : undefined}
                        />
                      )
                    case 'text':
                      // A plan's reply is shown inside its card instead.
                      if (plan && item.text === plan) return null
                      return (
                        <div key={i} className="group/text relative text-sm select-text">
                          <ReplyMarkdown text={item.text} onOpenLink={(href) => void api().invoke('browser:open', href)} />
                          {/* Over the reply's own corner, and only taking clicks while it shows, so it never sits on the next step. */}
                          <div className="pointer-events-none absolute -top-1 right-0 flex rounded-md bg-bg opacity-0 transition-opacity group-hover/text:pointer-events-auto group-hover/text:opacity-100 focus-within:pointer-events-auto focus-within:opacity-100">
                            <CopyButton text={item.text} label="Copy reply" />
                          </div>
                        </div>
                      )
                    case 'reasoning':
                      return <ReasoningBlock key={i} text={item.text} />
                    case 'tools':
                      return <ToolGroup key={item.tools[0]!.id} tools={item.tools} onStop={stopTool} helpers={helpers} />
                    case 'approval':
                      return <ApprovalCard key={item.id} item={item} onAnswer={(choice) => answer(item.id, choice)} />
                    case 'question':
                      return <QuestionCard key={item.id} questions={item.questions} answers={item.answers} asker="Terra Code is asking" skipLabel="Let it decide" onAnswer={(answers) => answerQuestion(item.id, answers)} />
                    case 'shell':
                      return <ShellCard key={item.id} item={item} />
                    case 'context':
                      return <ContextCard key={i} breakdown={item.breakdown} />
                    case 'doctor':
                      return <DoctorCard key={i} items={item.items} />
                    case 'cloud':
                      return (
                        <CloudCard
                          key={item.run.id}
                          run={item.run}
                          events={item.events}
                          onOpen={(url) => void api().invoke('browser:open', url)}
                          onCancel={() => cloudAction(item.run, 'cancel')}
                          onPr={() => cloudAction(item.run, 'pr')}
                          onFetch={() => cloudAction(item.run, 'fetch')}
                          onSteps={() => cloudAction(item.run, 'steps')}
                          onContinue={() => cloudAction(item.run, 'continue')}
                        />
                      )
                    case 'note':
                      return item.network ? (
                        <AiNetworkHelp
                          key={i}
                          message={item.text}
                          loadHasVpn={loadHasVpn}
                          useVpn={() => api().invoke('vpn:use-default')}
                          onRetry={retry}
                          onOpenVpn={() => void api().invoke('browser:open', 'sc://vpn/')}
                        />
                      ) : (
                        <div key={i} className={cx('flex items-center gap-2 text-xs', item.error ? 'text-danger' : 'text-text-faint')}>
                          {item.error && <CircleAlert aria-hidden size={13} strokeWidth={1.75} />}
                          {item.text}
                        </div>
                      )
                  }
                })}
                </StepActions.Provider>
                {plan && (
                  <PlanCard
                    plan={plan}
                    onStart={(target, text) => {
                      chooseMode(target)
                      start(`Carry out this plan. Work through it step by step, and tell me if part of it turns out to be wrong.\n\n${text}`, { shown: target === 'edits' ? 'Carry out the plan' : 'Carry out the plan, asking before changes', runMode: target })
                    }}
                  />
                )}
                {showReasoning && reasoning && <ReasoningBlock text={reasoning} live={!streaming} />}
                {streaming && (
                  <div className="text-sm select-text">
                    <ReplyMarkdown text={streaming} onOpenLink={(href) => void api().invoke('browser:open', href)} />
                  </div>
                )}
                {working && step !== null && !waiting && !streaming && !(showReasoning && reasoning) && <WorkingLine since={runStartedAt} step={step} retrySeconds={retrySeconds} />}
              </div>
            </div>
            {awayFromEnd && (
              <button type="button" onClick={scrollToEnd} className="absolute bottom-3 left-1/2 flex h-7 -translate-x-1/2 items-center gap-1.5 rounded-md border border-border bg-surface px-2.5 text-2xs text-text-muted shadow-2 transition-colors hover:text-text">
                <ArrowDown aria-hidden size={12} strokeWidth={1.75} />
                Latest
              </button>
            )}
          </div>

          <div className={cx('mx-auto w-full max-w-200 shrink-0 flex-col gap-1.5 px-6 pt-1 pb-3 max-[760px]:px-3', screen === 'log' && status.folder ? 'flex' : 'hidden')}>
            {git && !committing && !gitCard && <ConflictBar git={git} working={working} onResolve={resolveConflicts} onAbort={() => gitAction('abort')} />}
            {gitCard && git ? (
              <div className="sc-scroll-quiet max-h-[60vh] overflow-y-auto">
                {gitCard === 'pr' && <PullRequestCard session={session.current} git={git} onCancel={() => setGitCard(null)} onDone={(said) => gitCardDone(said)} />}
                {gitCard === 'merge-pr' && git.pr && <MergeCard session={session.current} pr={git.pr} onCancel={() => setGitCard(null)} onDone={gitCardDone} />}
                {(gitCard === 'new-branch' || gitCard === 'merge-branch') && <BranchCard session={session.current} git={git} kind={gitCard === 'new-branch' ? 'new' : 'merge'} onCancel={() => setGitCard(null)} onDone={gitCardDone} />}
              </div>
            ) : committing ? (
              <div className="sc-scroll-quiet max-h-[60vh] overflow-y-auto">
                <CommitCard
                  session={session.current}
                  git={git}
                  files={changes}
                  pushByDefault={prefs?.coderShipAfterCommit ?? false}
                  onCancel={() => setCommitting(false)}
                  onDone={(said, next) => {
                    setCommitting(false)
                    setState((current) => ({ ...current, changes: [], items: [...current.items, { kind: 'note', text: said, error: false }] }))
                    // Files left out of the commit are still the session's changes.
                    void api()
                      .invoke('coder:changes', session.current)
                      .then((files) => setState((current) => ({ ...current, changes: files })))
                      .catch(() => undefined)
                    setGitTick((count) => count + 1)
                    if (next === 'push') gitRun(() => api().invoke('coder:git-push', session.current))
                    else if (next === 'pr') setGitCard('pr')
                  }}
                />
              </div>
            ) : (
              // The panel shows these itself; with it closed, they share one quiet card above the box.
              strip &&
              (todo.length > 0 || jobs.some((job) => job.running) || changes.length > 0) && (
                <div className="flex flex-col divide-y divide-border rounded-lg border border-border bg-surface">
                  {todo.length > 0 && <Checklist items={todo} working={working} bare onChange={changeTodo} onParallel={parallel} />}
                  {jobs.some((job) => job.running) && (
                    <div className="px-1">
                      <JobsBar jobs={jobs} onStop={(id) => void api().invoke('coder:job-stop', session.current, id)} />
                    </div>
                  )}
                  {changes.length > 0 && (
                    <div className="px-1">
                      <ChangesBar files={changes} git={status.git || !!worktree} busy={working} onReview={() => openReview(null)} onCommit={() => setCommitting(true)} />
                    </div>
                  )}
                </div>
              )
            )}
            <Composer
              enabled={!!status.folder}
              ready={status.ready}
              working={working}
              placeholder={status.folder ? (working ? 'Add something while it works' : mode === 'plan' ? 'What should it plan?' : 'Describe a change, or ask about the code') : 'Choose a project folder first'}
              mode={mode}
              onMode={chooseMode}
              commands={commands}
              defaultModel={status.model}
              model={model}
              effort={effort}
              onModel={setModel}
              onEffort={chooseEffort}
              history={history}
              modelMenuRequest={modelMenu}
              context={context}
              seed={seed}
              onSend={send}
              onStop={() => void api().invoke('coder:stop', session.current)}
              attach={attachRequest}
              pins={pins}
              onPins={setPins}
              keysRequest={keysRequest}
              aside={
                statusLine && (
                  <p aria-label="Status line" title={statusLine} className="max-w-[50%] min-w-0 truncate px-1 font-mono text-2xs text-text-faint">
                    {statusLine}
                  </p>
                )
              }
            />
          </div>
          {terminalOpen && status.folder && <TerminalDrawer
              key={status.folder}
              onClose={() => setTerminalOpen(false)}
              onSend={(text) => setSeed({ text, at: Date.now() })}
              onFileLink={(path, line) => {
                // Only a file that's really there in the project; anything else the terminal printed is left alone.
                const dir = path.includes('/') ? path.slice(0, path.lastIndexOf('/')) : '.'
                void api()
                  .invoke('coder:list-dir', session.current, dir)
                  .then((entries) => {
                    if (entries.some((entry) => !entry.dir && entry.path === path)) setAttachRequest({ path, line, at: Date.now() })
                    else note(`${path} isn't in this project`, true)
                  })
                  .catch(() => undefined)
              }}
            />}
        </div>

        {panelBeside && <div className="w-76 shrink-0 border-l border-border">{panel}</div>}
        {panelFloating && (
          <>
            <button type="button" aria-label="Hide the session panel" tabIndex={-1} onClick={() => togglePanel(false)} className="absolute inset-0 z-20 bg-bg/50" />
            <div className="absolute inset-y-0 right-0 z-30 w-80 max-w-[90%] border-l border-border shadow-3">{panel}</div>
          </>
        )}
      </div>
    </div>
  )
}


/** What it's doing while there's nothing else to show: the step it's on and for how long. */
function WorkingLine({ since, step, retrySeconds }: { since: number | null; step: number; retrySeconds: number | null }) {
  const elapsed = useElapsed(since)
  if (retrySeconds !== null) return <Thinking label={`Couldn’t reach the model. Trying again in ${retrySeconds} s`} />
  const parts = ['Working', ...(since !== null && elapsed >= 2000 ? [shortDuration(elapsed)] : []), ...(step > 1 ? [`step ${step}`] : [])]
  return <Thinking label={parts.join(' · ')} />
}

const loadHasVpn = () => api().invoke('vpn:state').then((state) => (state.installed ? state.connections.length > 0 : ('removed' as const)))
