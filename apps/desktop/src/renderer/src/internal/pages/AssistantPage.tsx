import { ArrowUp, Check, ChevronRight, Code2, Download, FolderClosed, Pencil, Plug, Globe, Layers, LayoutTemplate, MessageSquare, PanelLeft, Square, SquareTerminal } from 'lucide-react'
import { useCallback, useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { Button, Chip, cx, IconButton } from '@scbrowser/ui'
import { isCompactCommand, noteMarkdown, splitRemember, withSummary, CONTINUE_PROMPT, REPAIR_PROMPT, settleReply, splitReply, stitchReply, presetById, reportMarkdown, templateFrom, replaceReport, repliesReports, type ReportThemeId, rememberCommand, MAX_MENTIONED_TABS, conversationFiles, isCodeChat, presetPrompt, REPORT_PRESETS, reportVersions, reviseFilePrompt, reviseReportPrompt, shownMessage, type AiStatus, type AssistantEvent, type ChatSummary, type FileVersion, type ProjectSummary, type Report, type ReportPreset, type SavedTurn } from '@scbrowser/shared'
import { CopyReply, latestReport, RememberOffer, ReplyContent, RetryReply, SaveNoteReply, Thinking, type OpenSource } from '../../shared/ReplyContent'
import { CUT_OFF, STOP_NOTES } from '../../shared/stopNotes'
import { ReportPane, type QuizMemory, type SaveReport } from '../../shared/ReportPane'
import { CodePane, type PreviewFile, type SaveFile } from '../../shared/CodePane'
import { PresetChip, PresetGallery } from '../../shared/PresetGallery'
import { PickedTabs, TabPicker, type PickableTab } from '../../shared/TabPicker'
import { newestFile } from '../../state/files'
import { markFound } from '../../shared/markFound'
import { api } from '../api'
import { CodeWorkspace } from '../code/CodeWorkspace'
import { CodeSessions } from '../code/CodeSessions'
import { SessionsBoard } from '../code/SessionsBoard'
import { AiNetworkHelp } from '../../shared/AiNetworkHelp'
import { ChatStart, greeting } from './ChatStart'
import { ChatSidebar, type AssistantSection } from './ChatSidebar'
import { ProjectsView } from './ProjectsView'
import { ArtifactsView } from './ArtifactsView'
import { pasteCleanly } from '../../shared/pasteCleanly'

interface Turn extends SavedTurn {
  /** Tools it used for this reply, in words: searches, pages read, MCP tools. */
  steps?: string[]
  error?: string
  network?: boolean
  /** Why the reply ended early, in words. */
  note?: string
}

const toSave = (turns: Turn[]) => turns.filter((t) => t.content && !t.error).map(({ role, content, sources }) => ({ role, content, ...(sources ? { sources } : {}) }))

type View = 'chat' | 'code'

/** `/code fix the failing test` in the chat box hands the task to Terra Code. */
export function codeCommand(text: string): string | null {
  const match = /^\/code(?:\s+([\s\S]*))?$/i.exec(text.trim())
  return match ? (match[1] ?? '').trim() : null
}

function ViewSwitch({ view, onChange }: { view: View; onChange: (view: View) => void }) {
  const option = (id: View, label: string, Icon: typeof MessageSquare) => (
    <button
      type="button"
      role="tab"
      aria-selected={view === id}
      onClick={() => onChange(id)}
      className={cx('flex h-6 items-center gap-1.5 rounded-sm px-2.5 text-xs font-medium transition-colors focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-focus-ring', view === id ? 'bg-text text-surface' : 'text-text-muted hover:bg-surface-hover hover:text-text')}
    >
      <Icon aria-hidden size={12} strokeWidth={1.75} />
      {label}
    </button>
  )
  return (
    <div role="tablist" aria-label="Assistant mode" className="flex shrink-0 items-center gap-0.5 rounded-md border border-border bg-surface p-[3px]">
      {option('chat', 'Chat', MessageSquare)}
      {option('code', 'Code', SquareTerminal)}
    </div>
  )
}

const openLink = (href: string) => void api().invoke('browser:open', href)
const loadTabs = () => api().invoke('tabs:research-list')
const openSource: OpenSource = (source, target) => void api().invoke('ai:open-source', { tabId: source.tabId, url: source.url }, target)

const saveReport: SaveReport = (title, format, content) => api().invoke('report:save', title, format, content)
const quizMemory: QuizMemory = {
  load: (keys) => api().invoke('quiz:progress', keys),
  record: (key, knew) => api().invoke('quiz:record', key, knew)
}
const loadHighlights = () => api().invoke('highlights:list').then((list) => list.map(({ text, title, url }) => ({ text, title, url })))
const loadNotes = (report: Report) => api().invoke('report:notes', JSON.stringify(report))
const askReport = (report: Report) => (question: string) => api().invoke('ai:ask-report', reportMarkdown(report), question)
const previewFile: PreviewFile = (name, content) => api().invoke('files:preview', name, content)
const saveFile: SaveFile = (name, content) => api().invoke('files:save', name, content)

/** Below this, a report and the chat list don't both leave room for the conversation. */
const ROOM_FOR_ALL = 1180
/** Narrower than this, the chat list starts folded, so the conversation keeps the room. */
const ROOM_FOR_LIST = 820
/** There's more room here than beside a page, so a report starts out wider. */
const REPORT_START_WIDTH = 640

/** A whole page for longer conversations and reports. */
export function AssistantPage() {
  const [status, setStatus] = useState<AiStatus | null>(null)
  const [turns, setTurnsState] = useState<Turn[]>([])
  // Events arrive faster than renders, so the conversation is kept here and the state follows it.
  const turnsRef = useRef<Turn[]>([])
  const setTurns = useCallback((next: Turn[]) => {
    turnsRef.current = next
    setTurnsState(next)
  }, [])
  const [draft, setDraft] = useState('')
  const [streamId, setStreamId] = useState<string | null>(null)
  /** A tool the reply wants to use, waiting for the person's yes. */
  const [approval, setApproval] = useState<{ id: string; text: string; reason: string } | null>(null)
  const answerApproval = (allow: boolean) => {
    if (!approval) return
    void api().invoke('ai:agent-answer', approval.id, allow)
    setApproval(null)
  }
  const [chats, setChats] = useState<ChatSummary[]>([])
  const [report, setReport] = useState<Report | null>(null)
  // A report being written shows beside the conversation as it arrives, unless it's been closed.
  const [draftHidden, setDraftHidden] = useState(false)
  const [file, setFile] = useState<FileVersion | null>(null)
  const [preset, setPreset] = useState<ReportPreset | null>(() => presetById(new URLSearchParams(location.search).get('preset') ?? '') ?? null)
  const [gallery, setGallery] = useState(false)
  const [listOpen, setListOpen] = useState(() => innerWidth >= ROOM_FOR_LIST)
  /** Every Terra Code session as a board, over the workspace. */
  const [board, setBoard] = useState(false)
  /** Projects or Artifacts, shown in place of the conversation, from the sidebar or the address (?view=projects). */
  const [section, setSectionState] = useState<AssistantSection | null>(() => {
    const params = new URLSearchParams(location.search)
    const wanted = params.get('view')
    return wanted === 'projects' || wanted === 'artifacts' ? wanted : params.get('project') ? 'projects' : null
  })
  const [openProject, setOpenProjectState] = useState<string | null>(() => new URLSearchParams(location.search).get('project'))
  const [projects, setProjects] = useState<ProjectSummary[]>([])
  const refreshProjects = useCallback(() => void api().invoke('projects:list').then(setProjects), [])
  useEffect(refreshProjects, [refreshProjects])
  /** The project this conversation is in: its instructions and files go with each message. */
  const projectRef = useRef<string | null>(null)
  const [chatProject, setChatProject] = useState<string | null>(null)
  const showSection = useCallback((next: AssistantSection | null, project: string | null = null) => {
    setSectionState(next)
    setOpenProjectState(project)
    const url = new URL(location.href)
    url.searchParams.delete('view')
    url.searchParams.delete('project')
    if (next === 'artifacts') url.searchParams.set('view', 'artifacts')
    if (next === 'projects') url.searchParams.set(project ? 'project' : 'view', project ?? 'projects')
    history.replaceState(null, '', url)
    document.title = next === 'projects' ? 'Projects' : next === 'artifacts' ? 'Artifacts' : 'Assistant'
  }, [])
  // Made narrow later, the list folds too; opened again by hand, it's left open.
  useEffect(() => {
    let wide = innerWidth >= ROOM_FOR_LIST
    const onResize = () => {
      const now = innerWidth >= ROOM_FOR_LIST
      if (wide && !now) setListOpen(false)
      wide = now
    }
    addEventListener('resize', onResize)
    return () => removeEventListener('resize', onResize)
  }, [])
  const [reportWidth, setReportWidth] = useState(REPORT_START_WIDTH)
  const [designs, setDesigns] = useState<Record<string, ReportThemeId>>({})
  const [customPresets, setCustomPresets] = useState<ReportPreset[]>([])
  useEffect(() => {
    void api()
      .invoke('presets:list')
      .then((list) => {
        setCustomPresets(list)
        // A saved template can be asked for in the address too.
        const wanted = new URLSearchParams(location.search).get('preset')
        const found = list.find((preset) => preset.id === wanted)
        if (found) setPreset(found)
      })
  }, [])
  useEffect(() => {
    void api().invoke('settings:get').then((settings) => setReportWidth(Math.max(REPORT_START_WIDTH, settings.reportWidth)))
  }, [])
  const opened = new URLSearchParams(location.search).get('chat')
  const openedCode = opened !== null && isCodeChat(opened) ? opened : null
  const chatId = useRef<string | null>(openedCode ? null : opened)
  const [codeChat] = useState(openedCode)
  const [codeId, setCodeId] = useState(openedCode)
  const codeIdRef = useRef(openedCode)
  const [view, setViewState] = useState<View>(openedCode || new URLSearchParams(location.search).get('mode') === 'code' ? 'code' : 'chat')
  // Only made once it's first shown, then kept, so going to Chat and back doesn't lose a run in progress.
  const [codeOpened, setCodeOpened] = useState(view === 'code')
  const [codeTask, setCodeTask] = useState<string | null>(null)
  const [notice, setNotice] = useState<string | null>(null)
  const takeCodeTask = useCallback(() => setCodeTask(null), [])
  const setView = useCallback((next: View) => {
    setViewState(next)
    if (next === 'code') setCodeOpened(true)
    const url = new URL(location.href)
    if (next === 'code') url.searchParams.set('mode', 'code')
    else url.searchParams.delete('mode')
    const shown = next === 'code' ? codeIdRef.current : chatId.current
    if (shown) url.searchParams.set('chat', shown)
    else url.searchParams.delete('chat')
    history.replaceState(null, '', url)
    document.title = next === 'code' ? 'Terra Code' : 'Assistant'
  }, [])
  // Tabs picked for research stay picked for follow-up questions, until they're taken off.
  // The tab menu's "Make a report from these tabs" opens this page with them already picked.
  const [research, setResearch] = useState<number[]>(() =>
    (new URLSearchParams(location.search).get('tabs') ?? '').split(',').map(Number).filter((id) => Number.isInteger(id) && id > 0).slice(0, MAX_MENTIONED_TABS)
  )
  const [researchTabs, setResearchTabs] = useState<PickableTab[]>([])
  const [picking, setPicking] = useState(false)
  const researchRef = useRef<number[]>([])
  const [webSearch, setWebSearchState] = useState(false)
  const webSearchRef = useRef(false)
  const setWebSearch = (on: boolean) => {
    webSearchRef.current = on
    setWebSearchState(on)
  }
  useEffect(() => {
    researchRef.current = research
    void loadTabs().then((open) => {
      setResearchTabs(research.flatMap((id) => open.filter((tab) => tab.id === id)))
      // A tab closed since it was picked can't be read any more.
      if (open.filter((tab) => research.includes(tab.id)).length !== research.length) setResearch(research.filter((id) => open.some((tab) => tab.id === id)))
    })
  }, [research])
  const logRef = useRef<HTMLDivElement>(null)
  const boxRef = useRef<HTMLTextAreaElement>(null)
  /** After a starter or a tab is picked, the box is where the typing goes next, with the caret at the end. */
  const focusBox = () =>
    requestAnimationFrame(() => {
      const box = boxRef.current
      if (!box) return
      box.focus()
      box.setSelectionRange(box.value.length, box.value.length)
    })

  /** Older messages /compact summed up: the summary goes in their place. Forgotten with the chat. */
  const summary = useRef<{ text: string; upTo: number } | null>(null)
  const [remembered, setRemembered] = useState<Record<number, 'kept' | 'dismissed'>>({})

  const send = useCallback((text: string) => {
    const question = text.trim()
    if (!question) return
    const id = crypto.randomUUID()
    chatId.current ??= crypto.randomUUID()
    setStreamId(id)
    setDraftHidden(false)
    const history = [...turnsRef.current.filter((t) => t.content && !t.error), { role: 'user' as const, content: question }]
    setTurns([...history, { role: 'assistant', content: '' }])
    void api().invoke('ai:send', id, {
      messages: withSummary(history.map(({ role, content }) => ({ role, content })), summary.current),
      tabId: null,
      includePage: false,
      extraTabIds: researchRef.current,
      selection: null,
      webSearch: webSearchRef.current,
      ...(projectRef.current ? { projectId: projectRef.current } : {})
    })
  }, [setTurns])

  const showReport = useCallback((next: Report | null) => {
    setReport(next)
    if (next) setFile(null)
    if (next && innerWidth < ROOM_FOR_ALL) setListOpen(false)
  }, [])
  const showFile = useCallback((next: FileVersion | null) => {
    setFile(next)
    if (next) setReport(null)
    if (next && innerWidth < ROOM_FOR_ALL) setListOpen(false)
  }, [])
  // While a cut-off reply is being continued, the two halves already read as one.
  const thread = useMemo(() => {
    const [earlier, asked, last] = turns.slice(-3)
    if (!streamId || !earlier || !last || earlier.role !== 'assistant' || asked?.content !== CONTINUE_PROMPT) return turns
    return [...turns.slice(0, -3), { ...earlier, note: undefined, content: stitchReply(earlier.content, last.content) }]
  }, [turns, streamId])
  /** Puts a sent message back in the box and the conversation back to before it, to change and send again. */
  const editFrom = (index: number) => {
    const turn = turnsRef.current[index]
    if (!turn || turn.role !== 'user' || streamId) return
    setDraft(shownMessage(turn.content))
    setTurns(turnsRef.current.slice(0, index))
    setApproval(null)
  }
  const reportDraft = useMemo(() => (streamId && thread.at(-1)?.role === 'assistant' ? (splitReply(thread.at(-1)!.content, false).draft ?? null) : null), [thread, streamId])
  const drafting = reportDraft !== null && !draftHidden
  useEffect(() => {
    if (drafting && innerWidth < ROOM_FOR_ALL) setListOpen(false)
  }, [drafting])
  // Files only count once their reply has finished.
  const { files, changes } = useMemo(() => conversationFiles(streamId ? thread.slice(0, -1) : thread), [thread, streamId])

  const refreshChats = useCallback(() => void api().invoke('chats:list').then(setChats), [])
  useEffect(refreshChats, [refreshChats])
  // An opened chat that's in a project carries on in it.
  useEffect(() => {
    const mine = chats.find((chat) => chat.id === chatId.current)
    if (mine?.project && projectRef.current === null) {
      projectRef.current = mine.project
      setChatProject(mine.project)
    }
  }, [chats])

  // The chat Terra Code is showing, kept in the address so a reload comes back to it.
  const onCodeChat = useCallback((id: string | null) => {
    codeIdRef.current = id
    setCodeId(id)
    if (new URLSearchParams(location.search).get('mode') === 'code' || id === null) {
      const url = new URL(location.href)
      if (id) url.searchParams.set('chat', id)
      else url.searchParams.delete('chat')
      history.replaceState(null, '', url)
    }
    if (id) refreshChats()
  }, [refreshChats])

  const deleteChat = (id: string) => {
    if (isCodeChat(id)) void api().invoke('coder:reset', id)
    void api().invoke('chats:delete', id).then(refreshChats)
    if (id === chatId.current) location.href = 'sc://assistant/'
    if (id === codeIdRef.current) location.href = 'sc://assistant/?mode=code'
  }

  useEffect(() => {
    const onEvent = (event: AssistantEvent) => {
      const update = (patch: (last: Turn) => Turn) => {
        const last = turnsRef.current.at(-1)
        if (last) setTurns([...turnsRef.current.slice(0, -1), patch(last)])
      }
      if (event.type === 'text') update((last) => ({ ...last, content: last.content + event.text }))
      if (event.type === 'step') update((last) => ({ ...last, steps: [...(last.steps ?? []), event.text] }))
      if (event.type === 'approval') setApproval({ id: event.approvalId, text: event.text, reason: event.reason })
      if (event.type === 'context') update((last) => ({ ...last, pageTitle: event.title, truncated: event.truncated, source: event.source, ...(event.sources ? { sources: event.sources } : {}) }))
      if (event.type === 'error') {
        update((last) => ({ ...last, error: event.message, network: !!event.network }))
        setStreamId(null)
        setApproval(null)
      }
      if (event.type === 'done') {
        setStreamId(null)
        setApproval(null)
        // A continued reply joins the one it carried on, and a report asked for again replaces the unreadable one.
        const settled = settleReply(turnsRef.current)
        const note = event.stopReason ? STOP_NOTES[event.stopReason] : undefined
        setTurns(settled.turns.map((turn, index) => (index === settled.turns.length - 1 ? { ...turn, note } : turn)))
        const current = turnsRef.current
        // One more try, by itself, for a report that came back unreadable.
        if (settled.repair && !note) {
          send(REPAIR_PROMPT)
          return
        }
        const saved = toSave(current)
        if (chatId.current && saved.length > 0) void api().invoke('chats:save', chatId.current, saved).then(refreshChats)
        const written = latestReport(current.slice(-1))
        const made = newestFile(current)
        if (made.file) showFile(made.file)
        else if (written) showReport(written)
      }
    }
    return api().onAssistantEvent(onEvent)
  }, [refreshChats, showReport, showFile, setTurns, send])

  // Loads what this page was opened for, once the status says whether AI is ready.
  useEffect(() => {
    let cancelled = false
    void api()
      .invoke('ai:status')
      .then(async (next) => {
        if (cancelled) return
        setStatus(next)
        if (chatId.current) {
          const chat = await api().invoke('chats:get', chatId.current)
          void api().invoke('chats:designs', chatId.current).then((saved) => !cancelled && setDesigns(saved))
          if (chat && !cancelled) {
            setTurns(chat.turns)
            const newest = conversationFiles(chat.turns).files
            // From Artifacts: the report or file asked for, rather than the newest.
            const params = new URLSearchParams(location.search)
            // From Search chats: the message that matched, once it's drawn and the log has settled at the end.
            const find = params.get('find')
            if (find) {
              setTimeout(() => {
                if (logRef.current) markFound(logRef.current.querySelectorAll('[data-turn]'), find.split(/\s+/))
                const url = new URL(location.href)
                url.searchParams.delete('find')
                history.replaceState(null, '', url)
              }, 200)
            }
            const wanted = params.get('open')
            if (wanted && params.get('kind') === 'file' && newest.get(wanted)) return showFile(newest.get(wanted)!.at(-1)!)
            const named = wanted && params.get('kind') === 'report' ? chat.turns.flatMap((turn) => (turn.role === 'assistant' ? repliesReports(turn.content) : [])).filter((found) => found.title === wanted).at(-1) : undefined
            if (named) return showReport(named)
            const lastFile = [...newest.values()].map((versions) => versions.at(-1)!).sort((a, b) => a.turn - b.turn).at(-1)
            const lastReport = latestReport(chat.turns)
            if (lastFile && !lastReport) showFile(lastFile)
            else showReport(lastReport)
          }
          return
        }
        const prompt = await api().invoke('ai:take-prompt')
        if (prompt && next.ready && !cancelled) send(prompt)
      })
    return () => {
      cancelled = true
    }
  }, [send, showReport, showFile, setTurns])

  useLayoutEffect(() => {
    const log = logRef.current
    if (log && log.scrollHeight - log.scrollTop - log.clientHeight < 160) log.scrollTop = log.scrollHeight
  }, [turns])

  // The reply that wrote the open report: its sources are the report's, and edits are made in it.
  const reportTurn = report ? thread.findIndex((turn) => turn.role === 'assistant' && repliesReports(turn.content).some((found) => JSON.stringify(found) === JSON.stringify(report))) : -1
  const editReport = (next: Report) => {
    if (!report || reportTurn === -1 || streamId) return
    const content = replaceReport(turns[reportTurn]!.content, report, next)
    if (content === null) return
    const updated = turns.map((turn, index) => (index === reportTurn ? { ...turn, content } : turn))
    setTurns(updated)
    setReport(next)
    if (next.title !== report.title && designs[report.title]) setDesigns({ ...designs, [next.title]: designs[report.title]! })
    if (chatId.current) void api().invoke('chats:save', chatId.current, toSave(updated)).then(refreshChats)
  }
  const pickDesign = (theme: ReportThemeId) => {
    if (!report) return
    setDesigns({ ...designs, [report.title]: theme })
    chatId.current ??= crypto.randomUUID()
    void api().invoke('chats:set-design', chatId.current, report.title, theme)
  }

  const retry = () => {
    if (streamId) return
    const lastUser = turns.findLastIndex((turn) => turn.role === 'user')
    if (lastUser === -1) return
    const text = turns[lastUser]!.content
    setTurns(turns.slice(0, lastUser))
    send(text)
  }

  /** /compact: older messages summed up by the model, so a long chat can keep going. */
  const compact = () => {
    const kept = turnsRef.current.filter((turn) => turn.content && !turn.error)
    const upTo = kept.length - 2
    if (upTo < 2) return setNotice('There’s too little in this chat to sum up yet.')
    setTurns(kept)
    setNotice('Summing up the chat so far…')
    void api()
      .invoke('ai:compact', kept.slice(0, upTo).map(({ role, content }) => ({ role, content })))
      .then(
        (text) => {
          summary.current = { text, upTo }
          setNotice(`Summed up the first ${upTo} messages to make room. The model now reads the summary in their place.`)
        },
        (error: Error) => setNotice(`Couldn’t sum up the chat: ${error.message.replace(/^Error invoking remote method '[^']+': (Error: )?/, '')}`)
      )
  }

  const submit = () => {
    if (streamId || !draft.trim()) return
    setNotice(null)
    if (isCompactCommand(draft)) {
      setDraft('')
      return compact()
    }
    const note = rememberCommand(draft)
    if (note !== null) {
      setDraft('')
      void api().invoke('memory:add', note).then((saved) => setNotice(saved ? 'Remembered. You can see and edit notes in AI settings.' : 'Your notes are full. Remove some in AI settings.'))
      return
    }
    const task = codeCommand(draft)
    if (task !== null) {
      setDraft('')
      setCodeTask(task || null)
      setView('code')
      return
    }
    send(preset ? presetPrompt(preset, draft, false) : draft)
    setPreset(null)
    setDraft('')
  }

  /** A new chat in a project, started from its page: the project's words go with every message. */
  const startInProject = (project: string, text: string) => {
    projectRef.current = project
    setChatProject(project)
    chatId.current = crypto.randomUUID()
    void api().invoke('chats:flag', chatId.current, { project })
    showSection(null)
    setTurns([])
    send(text)
  }
  const projectName = projects.find((project) => project.id === chatProject)?.name
  const sidebar = (
    <ChatSidebar
      chats={chats}
      current={section ? null : chatId.current}
      projects={projects}
      section={section}
      model={status?.ready ? (status.model ?? undefined) : undefined}
      onSection={(next) => showSection(section === next && !openProject ? null : next)}
      onDelete={deleteChat}
      onChanged={() => {
        refreshChats()
        refreshProjects()
      }}
    />
  )
  const empty = turns.length === 0
  // Saved chats can still be read with no AI set up.
  if (view === 'chat' && !codeOpened && !section && status && !status.ready && turns.length === 0) {
    return (
      <div className="flex h-full">
        {listOpen && sidebar}
        <div className="flex min-w-0 flex-1 flex-col items-center justify-center gap-4 px-8 pb-16 text-center">
          <div className="flex max-w-90 flex-col gap-1.5">
            <h1 className="text-lg font-semibold tracking-[-0.02em]">Set up AI to start chatting</h1>
            <p className="text-sm text-text-muted">Use your own key, a model running on this computer, or scTerra AI where it’s offered. It takes a minute.</p>
          </div>
          <Button variant="primary" onClick={() => void api().invoke('browser:open', 'sc://ai/')}>
            Set up AI
          </Button>
          {/* Folded away in a narrow window, saved chats are still a press away. */}
          {!listOpen && chats.length > 0 && (
            <Button variant="ghost" onClick={() => setListOpen(true)}>
              Saved chats
            </Button>
          )}
        </div>
      </div>
    )
  }

  const composer = (
    <div className="relative mx-auto flex w-full max-w-180 shrink-0 flex-col gap-2 px-8 pb-6" hidden={!status?.ready}>
      {gallery && (
        // Over the conversation rather than taking its room, once there is one.
        <div className={empty ? '' : 'absolute inset-x-8 bottom-full z-20 pb-2'}>
        <PresetGallery
          wide
          custom={customPresets}
          onDelete={(id) => void api().invoke('presets:delete', id).then(setCustomPresets)}
          onClose={() => setGallery(false)}
          onPick={(picked) => {
            setPreset(picked)
            setGallery(false)
          }}
        />
        </div>
      )}
      {picking && <TabPicker load={loadTabs} picked={research} onChange={setResearch} onClose={() => setPicking(false)} />}
      {notice && <p role="status" className="px-1 pb-1 text-xs text-text-muted">{notice}</p>}
      {preset && <PresetChip preset={preset} onRemove={() => setPreset(null)} />}
      <PickedTabs tabs={researchTabs} onRemove={(id) => setResearch(research.filter((other) => other !== id))} />
      <div className="flex flex-col rounded-xl border border-border bg-field shadow-[0_1px_2px_oklch(0_0_0/0.04)] transition-colors focus-within:border-border-strong">
        <textarea
          ref={boxRef}
          autoFocus
          rows={2}
          value={draft}
          aria-label="Message the assistant"
          placeholder={preset ? `What should the ${preset.name.toLowerCase()} be about?` : 'Ask anything, or type /code to work on a project folder'}
          onChange={(e) => setDraft(e.target.value)}
          onPaste={pasteCleanly}
          onKeyDown={(e) => {
            if (e.key === 'Enter' && !e.shiftKey) {
              e.preventDefault()
              submit()
            }
            // ↑ in an empty box brings back the last message, to change and send again.
            if (e.key === 'ArrowUp' && !draft && !streamId) {
              const last = thread.findLastIndex((turn) => turn.role === 'user')
              if (last !== -1) {
                e.preventDefault()
                editFrom(last)
              }
            }
          }}
          className="max-h-60 min-h-14 w-full resize-none bg-transparent px-3.5 pt-3 text-sm leading-relaxed text-text outline-none [field-sizing:content] placeholder:text-text-faint"
        />
        {/* The same footer as Terra Code's box: toggles as chips, the model, and Send or Stop. */}
        <div className="flex items-center gap-1.5 px-2 pb-2">
          <Chip on={gallery || !!preset} onClick={() => setGallery(!gallery)}>
            <LayoutTemplate aria-hidden size={12} strokeWidth={1.75} />
            Report
          </Chip>
          <Chip
            on={picking || research.length > 0}
            onClick={() => {
              setPicking(!picking)
              setGallery(false)
            }}
          >
            <Layers aria-hidden size={12} strokeWidth={1.75} />
            {research.length > 0 ? `${research.length} ${research.length === 1 ? 'tab' : 'tabs'}` : 'Tabs'}
          </Chip>
          <Chip on={webSearch} title={webSearch ? 'Searches DuckDuckGo for each message and sends the top results to the model' : 'Search the web for each message'} onClick={() => setWebSearch(!webSearch)}>
            <Globe aria-hidden size={12} strokeWidth={1.75} />
            Web
          </Chip>
          <span title="Change it in AI settings" className="min-w-0 flex-1 truncate px-1 text-right text-xs text-text-faint">
            {status?.model}
          </span>
          {streamId ? (
            <IconButton label="Stop" onClick={() => void api().invoke('ai:cancel', streamId)} className="size-7 bg-surface-active! text-text!">
              <Square size={11} strokeWidth={2} className="fill-current" />
            </IconButton>
          ) : (
            <IconButton label="Send" disabled={!draft.trim()} className={cx('size-7', draft.trim() ? 'bg-text! text-surface! hover:opacity-85' : 'bg-surface-active! text-text-faint! opacity-100!')} onClick={submit}>
              <ArrowUp size={15} strokeWidth={2} />
            </IconButton>
          )}
        </div>
      </div>
    </div>
  )

  return (
    <div className="flex h-full">
      {listOpen && (view === 'code' ? <CodeSessions chats={chats} current={codeId} onDelete={deleteChat} onChanged={refreshChats} onBoard={() => setBoard(true)} /> : sidebar)}
      {codeOpened && (
        <div className={cx('relative min-w-72 flex-1 flex-col', view === 'code' ? 'flex' : 'hidden')}>
          {board && <SessionsBoard chats={chats} onClose={() => setBoard(false)} />}
          <CodeWorkspace
            sessions={chats}
            onShowBoard={() => setBoard(true)}
            onShowSessions={() => setListOpen(true)}
            name={chats.find((chat) => chat.id === codeId)?.name ?? null}
            chat={codeChat}
            onChat={onCodeChat}
            initialTask={codeTask}
            onInitialTaskTaken={takeCodeTask}
            leading={
              <>
                <IconButton size="sm" label={listOpen ? 'Hide chats' : 'Show chats'} aria-pressed={listOpen} onClick={() => setListOpen(!listOpen)}>
                  <PanelLeft size={15} strokeWidth={1.75} />
                </IconButton>
                <ViewSwitch view={view} onChange={setView} />
              </>
            }
          />
        </div>
      )}
      {view === 'chat' && <>
      <div className="relative flex min-w-72 flex-1 flex-col">
        {/* A bar of its own, so the conversation scrolls under nothing. */}
        <div className="flex h-11 shrink-0 items-center gap-2 px-3">
          <IconButton size="sm" label={listOpen ? 'Hide chats' : 'Show chats'} side="right" aria-pressed={listOpen} onClick={() => setListOpen(!listOpen)}>
            <PanelLeft size={15} strokeWidth={1.75} />
          </IconButton>
          <ViewSwitch view={view} onChange={setView} />
          {/* The project this chat is in, a step back to its page. */}
          {!section && chatProject && projectName && (
            <button type="button" onClick={() => showSection('projects', chatProject)} title="Open the project" className="flex h-7 min-w-0 items-center gap-1.5 rounded-md px-2 text-xs text-text-muted transition-colors hover:bg-surface-hover hover:text-text">
              <FolderClosed aria-hidden size={13} strokeWidth={1.75} className="shrink-0" />
              <span className="max-w-48 truncate">{projectName}</span>
            </button>
          )}
          {!empty && !section && (
            <IconButton
              size="sm"
              label="Save chat as Markdown"
              className="ml-auto"
              disabled={!!streamId}
              onClick={() => void api().invoke('chats:export', turns.filter((turn) => turn.content && !turn.error).map(({ role, content, pageTitle }) => ({ role, content, ...(pageTitle ? { pageTitle } : {}) })))}
            >
              <Download size={15} strokeWidth={1.75} />
            </IconButton>
          )}
        </div>
        {section === 'projects' ? (
          <ProjectsView projects={projects} chats={chats} open={openProject} onOpen={(id) => showSection('projects', id)} onStartChat={startInProject} onChanged={() => (refreshProjects(), refreshChats())} />
        ) : section === 'artifacts' ? (
          <ArtifactsView projects={projects} />
        ) : empty ? (
          <div className="sc-scroll-quiet flex min-h-0 flex-1 flex-col overflow-y-auto">
            {/* Up from the middle, so what's under the box has room without pushing it off screen. */}
            <div className="my-auto flex flex-col pt-6 pb-16">
              <div className="mx-auto w-full max-w-180 px-8 pb-5">
                <p className="text-xs text-text-faint">{new Date().toLocaleDateString(undefined, { weekday: 'long', day: 'numeric', month: 'long' })}</p>
                <h1 className="text-xl font-semibold tracking-[-0.03em]">{greeting()}. What can I help with?</h1>
              </div>
              {composer}
              {status?.ready && !gallery && !picking && (
                <div className="mx-auto flex w-full max-w-180 flex-col gap-8 px-8">
                  <div className="flex flex-wrap gap-2 [&>button]:whitespace-nowrap">
                    <Button size="sm" onClick={() => setGallery(true)}>
                      <LayoutTemplate aria-hidden size={13} strokeWidth={1.75} className="text-text-muted" />
                      Make a report
                    </Button>
                    <Button
                      size="sm"
                      onClick={() => {
                        setPreset(REPORT_PRESETS.find((candidate) => candidate.id === 'brief') ?? null)
                        setPicking(true)
                      }}
                    >
                      <Layers aria-hidden size={13} strokeWidth={1.75} className="text-text-muted" />
                      Research my tabs
                    </Button>
                    <Button size="sm" onClick={() => setDraft('Make a web page that ')}>
                      <Code2 aria-hidden size={13} strokeWidth={1.75} className="text-text-muted" />
                      Build something
                    </Button>
                    <Button size="sm" onClick={() => setView('code')}>
                      <SquareTerminal aria-hidden size={13} strokeWidth={1.75} className="text-text-muted" />
                      Code in a folder
                    </Button>
                  </div>
                  <ChatStart
                    chats={chats}
                    loadTabs={loadTabs}
                    picked={research}
                    onStarter={(text) => {
                      setDraft(text)
                      focusBox()
                    }}
                    onAskTab={(tab, summarise) => {
                      const picked = research.includes(tab.id) ? research : [...research, tab.id].slice(-MAX_MENTIONED_TABS)
                      researchRef.current = picked
                      setResearch(picked)
                      if (summarise) send('Summarise this page in a few short points.')
                      else focusBox()
                    }}
                  />
                </div>
              )}
            </div>
          </div>
        ) : (
          <>
            <div ref={logRef} role="log" aria-label="Conversation" className="sc-scroll-quiet min-h-0 flex-1 overflow-y-auto">
              <div className="mx-auto flex max-w-180 flex-col gap-7 px-8 pt-4 pb-10">
                {thread.map((turn, index) => {
                  const newest = index === thread.length - 1
                  const streaming = streamId !== null && newest
                  return turn.role === 'user' ? (
                    <div key={index} data-turn={index} className="group/ask ml-16 flex flex-col items-end gap-0.5 self-end">
                      <div className="rounded-lg bg-surface-hover px-3.5 py-2.5 whitespace-pre-wrap [overflow-wrap:anywhere]">{shownMessage(turn.content)}</div>
                      {!streamId && (
                        <div className="flex h-6 opacity-0 transition-opacity group-focus-within/ask:opacity-100 group-hover/ask:opacity-100">
                          <IconButton size="sm" label="Edit this message" onClick={() => editFrom(index)}>
                            <Pencil size={12} strokeWidth={1.75} />
                          </IconButton>
                        </div>
                      )}
                    </div>
                  ) : (
                    <div key={index} data-turn={index} className="group/reply flex flex-col gap-1.5">
                      {turn.steps && turn.steps.length > 0 && <ToolSteps steps={turn.steps} working={streaming && !turn.content} />}
                      {turn.content && (
                        <ReplyContent
                          text={turn.content}
                          onOpenLink={openLink}
                          onOpenReport={showReport}
                          openReport={report}
                          streaming={streaming}
                          fileChanges={changes.get(index)}
                          onOpenFile={(change) => change.version && showFile(change.version)}
                          openFile={file}
                          sources={turn.sources}
                          onOpenSource={openSource}
                          onRetry={newest && status?.ready ? retry : undefined}
                          onAnswer={newest && status?.ready && !streaming ? send : undefined}
                        />
                      )}
                      {newest && approval && <ApprovalCard text={approval.text} reason={approval.reason} onAnswer={answerApproval} />}
                      {!turn.content && !turn.error && (streaming ? <Thinking /> : <p className="text-text-faint">{turn.note ?? 'No reply came back.'}</p>)}
                      {turn.error &&
                        (turn.network ? (
                          <AiNetworkHelp
                            message={turn.error}
                            loadHasVpn={loadHasVpn}
                            useVpn={() => api().invoke('vpn:use-default')}
                            onRetry={retry}
                            onOpenVpn={() => void api().invoke('browser:open', 'sc://vpn/')}
                          />
                        ) : (
                          <p role="alert" className="text-danger">
                            {turn.error}
                          </p>
                        ))}
                      {turn.content && turn.note && (
                        <p className="flex items-center gap-2 text-xs text-text-muted">
                          {turn.note}
                          {turn.note === CUT_OFF && newest && !streaming && status?.ready && (
                            <Button size="sm" onClick={() => send(CONTINUE_PROMPT)}>
                              Continue
                            </Button>
                          )}
                        </p>
                      )}
                      {!streaming && turn.content && (() => {
                        const offered = splitRemember(turn.content)
                        const question = turns.slice(0, index).findLast((one) => one.role === 'user')?.content ?? null
                        return (
                          <>
                            {offered.remember && !remembered[index] && (
                              <RememberOffer
                                text={offered.remember}
                                onAnswer={(keep) => {
                                  setRemembered((current) => ({ ...current, [index]: keep ? 'kept' : 'dismissed' }))
                                  if (keep) void api().invoke('memory:add', offered.remember!)
                                }}
                              />
                            )}
                            {offered.remember && remembered[index] === 'kept' && <p className="text-2xs text-text-faint">Remembered. Change it in AI settings, under Memory.</p>}
                            <div className="-ml-1 flex h-6 opacity-0 transition-opacity group-focus-within/reply:opacity-100 group-hover/reply:opacity-100">
                              <CopyReply text={offered.text} />
                              <SaveNoteReply onSave={() => api().invoke('notes:save', noteMarkdown(offered.text, { question, page: null, date: new Date() }), question ?? turn.pageTitle ?? 'Answer')} />
                              {newest && status?.ready && !turn.error && <RetryReply onRetry={retry} />}
                            </div>
                          </>
                        )
                      })()}
                    </div>
                  )
                })}
              </div>
            </div>
            {composer}
          </>
        )}
      </div>
      {!section && drafting && reportDraft && (
        <ReportPane report={reportDraft} versions={[]} onSelect={() => undefined} busy save={saveReport} onClose={() => setDraftHidden(true)} width={reportWidth} onWidth={setReportWidth} onWidthCommit={(next) => void api().invoke('settings:set', { reportWidth: next })} />
      )}
      {!section && report && !drafting && (
        <ReportPane
          report={report}
          versions={reportVersions(thread, report.title)}
          onSelect={setReport}
          onRevise={status?.ready ? (change) => send(reviseReportPrompt(report.title, change)) : undefined}
          busy={streamId !== null}
          save={saveReport}
          onClose={() => setReport(null)}
          sources={reportTurn === -1 ? undefined : thread[reportTurn]!.sources}
          onOpenSource={openSource}
          onEdit={reportTurn === -1 ? undefined : editReport}
          design={designs[report.title] ?? null}
          onDesign={pickDesign}
          onAsk={status?.ready ? askReport(report) : undefined}
          quizMemory={quizMemory}
          loadHighlights={loadHighlights}
          speakerNotes={!!status?.ready}
          loadNotes={status?.ready ? loadNotes : undefined}
          onSaveTemplate={(name) =>
            api()
              .invoke('presets:save', templateFrom(report, name))
              .then((list) => {
                setCustomPresets(list)
                return `Saved “${name}” to Make a report`
              })
          }
          width={reportWidth}
          onWidth={setReportWidth}
          onWidthCommit={(next) => void api().invoke('settings:set', { reportWidth: next })}
        />
      )}
      {!section && file && !drafting && (
        <CodePane
          files={files}
          file={file}
          onSelect={setFile}
          onRevise={status?.ready ? (change) => send(reviseFilePrompt(file.name, file.content, change)) : undefined}
          busy={streamId !== null}
          preview={previewFile}
          save={saveFile}
          keep={(name, content) => api().invoke('mini-apps:keep', name, content)}
          onClose={() => setFile(null)}
          width={reportWidth}
          onWidth={setReportWidth}
          onWidthCommit={(next) => void api().invoke('settings:set', { reportWidth: next })}
        />
      )}
      </>}
    </div>
  )
}

const loadHasVpn = () => api().invoke('vpn:state').then((state) => (state.installed ? state.connections.length > 0 : ('removed' as const)))

/** What the reply did to answer: searches, pages read, tools used. Folded to one line once there are a few. */
function ToolSteps({ steps, working }: { steps: string[]; working: boolean }) {
  const [open, setOpen] = useState(false)
  const shown = open || steps.length <= 2 ? steps : steps.slice(-1)
  return (
    <div className="flex flex-col gap-0.5 text-xs text-text-muted">
      {steps.length > 2 && (
        <button type="button" aria-expanded={open} onClick={() => setOpen(!open)} className="flex w-fit items-center gap-1 rounded-sm text-text-faint transition-colors hover:text-text">
          <ChevronRight aria-hidden size={12} strokeWidth={1.75} className={cx('transition-transform', open && 'rotate-90')} />
          {steps.length} steps
        </button>
      )}
      {shown.map((step, index) => (
        <div key={index} className="flex min-w-0 items-center gap-1.5">
          <Check aria-hidden size={12} strokeWidth={2} className="shrink-0 text-accent" />
          <span className="min-w-0 truncate">{step}</span>
        </div>
      ))}
      {working && <Thinking label="Working" />}
    </div>
  )
}

function ApprovalCard({ text, reason, onAnswer }: { text: string; reason: string; onAnswer: (allow: boolean) => void }) {
  return (
    <div role="group" aria-label={text} className="flex flex-col gap-2 rounded-lg border border-border-strong bg-surface p-3">
      <div className="flex items-center gap-2 text-sm font-medium">
        <Plug aria-hidden size={14} strokeWidth={1.75} className="shrink-0 text-text-muted" />
        <span className="min-w-0 [overflow-wrap:anywhere]">{text}</span>
      </div>
      {reason && <code className="sc-scroll-quiet max-h-24 overflow-auto rounded-md bg-surface-hover px-2 py-1.5 font-mono text-2xs whitespace-pre-wrap [overflow-wrap:anywhere] text-text-muted">{reason}</code>}
      <div className="flex justify-end gap-1.5">
        <Button variant="ghost" onClick={() => onAnswer(false)}>
          Decline
        </Button>
        <Button variant="primary" onClick={() => onAnswer(true)}>
          Allow
        </Button>
      </div>
    </div>
  )
}
