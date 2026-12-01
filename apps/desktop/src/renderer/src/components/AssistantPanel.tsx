import { AlignLeft, ArrowUp, AtSign, Check, Columns2, Download, FileText, Globe, Hand, History, Lightbulb, ListChecks, Maximize2, MessageSquare, PenLine, Quote, Square, SquarePen, Trash2, X } from 'lucide-react'
import { Fragment, useEffect, useLayoutEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { Button, Chip, cx, IconButton } from '@scbrowser/ui'
import { calendarDaysBetween, CONTINUE_PROMPT, isCodeChat, REPLY_STYLES, contextWindowFor, type ChatSummary, isHttpUrl, noteMarkdown, reportVersions, shortCount, shownMessage, splitRemember, SUMMARISE_PROMPT, effectiveUrl, PDF_PAGE_URL, summarisePromptFor, VIDEO_SUMMARY_PROMPT } from '@scbrowser/shared'
import { splitPartner, useAssistant, type Turn } from '../state/assistant'
import { useActiveTab, useTabs } from '../state/tabs'
import { CopyReply, RememberOffer, ReplyContent, RetryReply, SaveNoteReply, Thinking, type OpenSource } from '../shared/ReplyContent'
import { CUT_OFF } from '../shared/stopNotes'
import { ReportPane } from '../shared/ReportPane'
import { pasteCleanly } from '../shared/pasteCleanly'
import { pictureData, pictureFile } from '../shared/pastedPicture'
import { ResizeHandle } from '../shared/ResizeHandle'
import { useApp } from '../state/app'
import { AiNetworkHelp } from '../shared/AiNetworkHelp'
import { VoiceButton } from '../shared/VoiceButton'

const openSource: OpenSource = (source, target) => void window.scb.invoke('ai:open-source', { tabId: source.tabId, url: source.url }, target)

function contextLabel({ truncated, source }: Turn) {
  const what = source === 'transcript' ? 'the transcript of ' : source === 'pdf' ? 'the PDF ' : ''
  return `Read ${truncated ? `the start of ${what || ''}` : what}`
}

const when = (time: number) => {
  const days = calendarDaysBetween(time, Date.now())
  return days === 0 ? 'Today' : days === 1 ? 'Yesterday' : new Date(time).toLocaleDateString(undefined, { day: 'numeric', month: 'short' })
}

/** A small heading over a part of the panel. */
const PanelLabel = ({ children }: { children: ReactNode }) => <h3 className="px-1.5 pb-1 text-2xs font-semibold tracking-[0.06em] text-text-faint uppercase">{children}</h3>

function ChatList() {
  const chats = useAssistant((s) => s.chats) ?? []
  const { openChat, deleteChat } = useAssistant.getState()
  if (chats.length === 0)
    return (
      <div className="flex flex-1 flex-col items-center justify-center gap-1.5 px-6 text-center">
        <History aria-hidden size={18} strokeWidth={1.5} className="text-text-faint" />
        <p className="text-text-muted">No saved chats yet.</p>
        <p className="text-xs text-text-faint">Chats you have here are kept on this device, to pick up again.</p>
      </div>
    )
  return (
    <div className="flex min-h-0 flex-1 flex-col pt-3">
      <div className="px-3">
        <PanelLabel>Saved chats</PanelLabel>
      </div>
      <ul aria-label="Saved chats" className="sc-scroll-quiet min-h-0 flex-1 overflow-y-auto px-1.5 pb-2">
        {chats.map((chat) => (
          <li key={chat.id} className="group flex h-9 items-center gap-1 rounded-md pr-1 hover:bg-surface-hover">
            <button type="button" onClick={() => openChat(chat.id)} className="flex h-full min-w-0 flex-1 items-center gap-2.5 px-1.5 text-left">
              <MessageSquare aria-hidden size={13} strokeWidth={1.75} className="shrink-0 text-text-faint" />
              <span className="min-w-0 flex-1 truncate">{chat.title}</span>
              <span className="shrink-0 text-2xs text-text-faint group-hover:hidden">{when(chat.updatedAt)}</span>
            </button>
            <IconButton size="sm" label="Delete chat" className="opacity-0 group-hover:opacity-100 focus-visible:opacity-100" onClick={() => deleteChat(chat.id)}>
              <Trash2 size={12} strokeWidth={1.75} />
            </IconButton>
          </li>
        ))}
      </ul>
    </div>
  )
}

const PAGE_STARTERS = [
  { label: 'Summarise this page', prompt: SUMMARISE_PROMPT },
  { label: 'Pull out the key points', prompt: 'List the key points of this page as short bullets.' },
  { label: 'Explain it simply', prompt: 'Explain this page simply, as if I know nothing about the topic.' }
]

const STARTER_ICONS = [AlignLeft, ListChecks, Lightbulb]

const MENTION = /(^|\s)@([^\s]*)$/

interface PickerItem {
  id: string
  label: string
  run: () => void
}

function ComposerPicker({ items, selected }: { items: PickerItem[]; selected: number }) {
  return (
    <ul role="listbox" aria-label="Suggestions" className="flex max-h-48 flex-col overflow-y-auto rounded-md bg-surface p-1 shadow-2">
      {items.map((item, index) => (
        <li key={item.id} role="option" aria-selected={index === selected}>
          <button
            type="button"
            onMouseDown={(e) => {
              e.preventDefault()
              item.run()
            }}
            className={cx('h-8 w-full truncate rounded-sm px-2 text-left', index === selected ? 'bg-accent-soft' : 'hover:bg-surface-hover')}
          >
            {item.label}
          </button>
        </li>
      ))}
    </ul>
  )
}

const openLink = (href: string) => void window.scb.invoke('tabs:open-in-background', href)

const setResizing = (resizing: boolean) => void window.scb.invoke('layout:resizing', resizing)
const MIN_PANEL = 300
const MAX_PANEL = 720

/** The report beside the panel. It takes its room from the page, as the panel itself does. */
export function AssistantReport() {
  const report = useAssistant((s) => s.report)
  const turns = useAssistant((s) => s.turns)
  const streaming = useAssistant((s) => !!s.streamId)
  const ready = useAssistant((s) => s.status.ready)
  const chatId = useAssistant((s) => s.chatId)
  const saved = useApp((s) => s.settings.reportWidth)
  const [width, setWidth] = useState<number | null>(null)
  const { close, showReport, reviseReport } = useAssistant.getState()
  if (!report) return null
  return (
    <ReportPane
      report={report}
      versions={reportVersions(turns, report.title)}
      onSelect={showReport}
      onRevise={ready ? reviseReport : undefined}
      busy={streaming}
      width={width ?? saved}
      onWidth={setWidth}
      onWidthCommit={(reportWidth) => void window.scb.invoke('settings:set', { reportWidth })}
      onDragging={setResizing}
      save={(title, format, content) => window.scb.invoke('report:save', title, format, content)}
      onClose={() => showReport(null)}
      onExpand={
        chatId
          ? () => {
              // The new tab gets the whole window, rather than what's left beside these.
              close()
              void window.scb.invoke('ai:open-chat', chatId)
            }
          : undefined
      }
    />
  )
}

/** This chat's tokens and cost on one quiet line, with how full the model's context is, as in Claude Code. The model's name is in the header. */
function StatusLine() {
  const usage = useAssistant((s) => s.usage)
  const model = useAssistant((s) => s.status.model)
  const compacting = useAssistant((s) => s.compacting)
  const summary = useAssistant((s) => s.summary)
  if (!model) return <span />
  const window = contextWindowFor(model)
  const share = Math.min(1, usage.context / window)
  const used = usage.input + usage.output
  return (
    <span className="flex min-w-0 items-center gap-1.5 truncate text-2xs text-text-faint tabular-nums" title={used ? `${usage.input.toLocaleString()} tokens in, ${usage.output.toLocaleString()} out in this chat${usage.context ? `. The last request carried about ${usage.context.toLocaleString()} of roughly ${window.toLocaleString()}` : ''}. /compact sums up older messages to make room.` : undefined}>
      {used > 0 && (
        <>
          <span className="shrink-0">{shortCount(used)} tokens</span>
          {usage.cost !== null && usage.cost >= 0.005 && <span className="shrink-0">· ${usage.cost.toFixed(2)}</span>}
          <span aria-hidden>·</span>
          <span role="meter" aria-label="Context used" aria-valuemin={0} aria-valuemax={100} aria-valuenow={Math.round(share * 100)} className="flex shrink-0 items-center gap-1">
            <span aria-hidden className="relative h-1 w-6 overflow-hidden rounded-full bg-surface-hover">
              <span className={cx('absolute inset-y-0 left-0 rounded-full', share > 0.8 ? 'bg-danger' : 'bg-text-faint')} style={{ width: `${Math.max(4, share * 100)}%` }} />
            </span>
            {Math.round(share * 100)}%
          </span>
        </>
      )}
      {compacting ? <span className="shrink-0">{used > 0 && '· '}Summing up…</span> : summary ? <span className="shrink-0">{used > 0 && '· '}summed up</span> : null}
    </span>
  )
}

function Message({ turn, streaming, newest, index, question }: { turn: Turn; streaming: boolean; newest: boolean; index: number; question: string | null }) {
  const ready = useAssistant((s) => s.status.ready)
  const report = useAssistant((s) => s.report)
  const tab = useActiveTab()
  const offered = turn.role === 'assistant' && !streaming ? splitRemember(turn.content) : null
  const answer = offered?.text ?? turn.content
  const saveNote = () => {
    const page = turn.pageTitle && tab && tab.title === turn.pageTitle && /^https?:/.test(tab.url) ? { title: turn.pageTitle, url: tab.url } : null
    return window.scb.invoke('notes:save', noteMarkdown(answer, { question, page, date: new Date() }), question ?? turn.pageTitle ?? 'Answer')
  }
  const { showReport } = useAssistant.getState()
  if (turn.role === 'user') {
    return (
      <div className="ml-8 flex flex-col items-end gap-1.5 self-end">
        {turn.image && <img src={turn.image} alt="Picture you sent" draggable={false} className="max-h-40 max-w-full rounded-lg border border-border object-contain" />}
        <div className="rounded-lg bg-surface-hover px-3 py-2 whitespace-pre-wrap select-text [overflow-wrap:anywhere]">{shownMessage(turn.content)}</div>
      </div>
    )
  }
  return (
    <div className="group/reply flex flex-col gap-1.5 select-text">
      {turn.pageTitle && (
        <div className="flex items-center gap-1 text-xs text-text-faint">
          <FileText aria-hidden size={12} strokeWidth={1.75} className="shrink-0" />
          <span className="truncate">
            {contextLabel(turn)}
            {turn.pageTitle}
          </span>
        </div>
      )}
      {turn.steps?.map((step, index) => (
        <div key={index} className="flex items-center gap-1 text-xs text-text-muted">
          <Check aria-hidden size={12} strokeWidth={2} className="shrink-0 text-accent" />
          <span className="truncate">{step}</span>
        </div>
      ))}
      {turn.content && (
        <ReplyContent
          text={turn.content}
          onOpenLink={openLink}
          onOpenReport={showReport}
          openReport={report}
          streaming={streaming}
          sources={turn.sources}
          onOpenSource={openSource}
          onRetry={newest && ready ? () => useAssistant.getState().retry() : undefined}
          onAnswer={newest && ready && !streaming ? (text) => useAssistant.getState().answer(text) : undefined}
        />
      )}
      {streaming && !turn.content && <Thinking />}
      {offered?.remember && !turn.remembered && <RememberOffer text={offered.remember} onAnswer={(keep) => useAssistant.getState().settleRemember(index, keep, offered.remember!)} />}
      {offered?.remember && turn.remembered === 'kept' && <p className="text-2xs text-text-faint">Remembered. Change it in AI settings, under Memory.</p>}
      {!streaming && turn.content && (
        <div className="-ml-1 flex h-6 opacity-0 transition-opacity group-focus-within/reply:opacity-100 group-hover/reply:opacity-100">
          <CopyReply text={answer} />
          <SaveNoteReply onSave={saveNote} />
          {newest && ready && !turn.error && <RetryReply onRetry={() => useAssistant.getState().retry()} />}
        </div>
      )}
      {turn.note && (
        <p className="flex items-center gap-2 text-xs text-text-muted">
          {turn.note}
          {turn.note === CUT_OFF && turn.content && newest && !streaming && ready && (
            <Button size="sm" onClick={() => useAssistant.getState().sendPlain(CONTINUE_PROMPT)}>
              Continue
            </Button>
          )}
        </p>
      )}
      {turn.error &&
        (turn.network ? (
          <AiNetworkHelp
            compact
            message={turn.error}
            loadHasVpn={loadHasVpn}
            useVpn={() => window.scb.invoke('vpn:use-default')}
            onRetry={() => useAssistant.getState().retry()}
            onOpenVpn={() => void window.scb.invoke('tabs:create', 'sc://vpn/')}
          />
        ) : (
          <p role="alert" className="text-danger">
            {turn.error}
          </p>
        ))}
    </div>
  )
}

const loadHasVpn = () => window.scb.invoke('vpn:summary').then((summary) => (summary.installed ? summary.available : ('removed' as const)))

export function AssistantPanel() {
  const { open, status, turns, streamId, includePage, selection, image, focusRequest, chats, mentions, agentMode, approval, webSearch, chatId } = useAssistant()
  const { close, reset, send, stop, setIncludePage, clearSelection, clearImage, toggleChats, mention, unmention, setAgentMode, answerApproval, setWebSearch } = useAssistant.getState()
  const replyStyle = useApp((s) => s.settings.replyStyle)
  const statusLine = useApp((s) => s.settings.assistantStatusLine)
  const voiceInput = useApp((s) => s.settings.voiceInput)
  const [voiceError, setVoiceError] = useState<string | null>(null)
  const summary = useAssistant((s) => s.summary)
  const style = REPLY_STYLES.find((option) => option.id === replyStyle)
  const allTabs = useTabs((s) => s.tabs)
  const [pickerIndex, setPickerIndex] = useState(0)
  const tab = useActiveTab()
  const [draft, setDraft] = useState('')
  /** The last few chats, to carry on from the empty panel. */
  const [recent, setRecent] = useState<ChatSummary[]>([])
  const empty = turns.length === 0
  useEffect(() => {
    if (!open || !empty) return
    void window.scb.invoke('chats:list').then((list) => setRecent(list.filter((chat) => !isCodeChat(chat.id) && !chat.archived).slice(0, 3)))
  }, [open, empty])
  const savedWidth = useApp((s) => s.settings.assistantWidth)
  const [dragWidth, setDragWidth] = useState<number | null>(null)
  const width = dragWidth ?? savedWidth
  const inputRef = useRef<HTMLTextAreaElement>(null)
  const logRef = useRef<HTMLDivElement>(null)

  // The PDF viewer stands in for the document it's showing.
  const pageUrl = tab ? (tab.url.startsWith(PDF_PAGE_URL) ? effectiveUrl(tab.url) : tab.url) : ''
  const host = isHttpUrl(pageUrl) ? new URL(pageUrl).host : null
  const canRead = /^(https?|file):/.test(pageUrl)
  const siteOff = !!host && status.disabledHosts.includes(host)
  const sharing = includePage && canRead && !siteOff
  // Split view sends both halves, so the chip says so.
  const splitOn = useTabs((s) => splitPartner(s.activeId, s.splitIds) !== null)

  // Typing / lists skills; @ lists other open tabs to bring into the message.
  const pickerItems = useMemo((): PickerItem[] => {
    if (draft.startsWith('/')) {
      const query = draft.slice(1).toLowerCase()
      return status.skills
        .filter((skill) => skill.name.toLowerCase().includes(query))
        .map((skill) => ({
          id: skill.id,
          label: skill.name,
          run: () => {
            setDraft('')
            send(skill.prompt)
          }
        }))
    }
    const match = MENTION.exec(draft)
    if (!match) return []
    const query = (match[2] ?? '').toLowerCase()
    return allTabs
      .filter((t) => t.id !== tab?.id && !t.isSleeping && !mentions.includes(t.id) && /^(https?|file):/.test(t.url))
      .filter((t) => t.title.toLowerCase().includes(query) || t.url.toLowerCase().includes(query))
      .map((t) => ({
        id: String(t.id),
        label: t.title || t.url,
        run: () => {
          mention(t.id)
          setDraft(draft.replace(MENTION, '$1'))
        }
      }))
  }, [draft, status.skills, allTabs, tab?.id, mentions, send, mention])
  const pickerSelected = Math.min(pickerIndex, Math.max(0, pickerItems.length - 1))

  useEffect(() => {
    if (open) inputRef.current?.focus()
  }, [open, focusRequest])

  // Follow the reply as it streams, unless the person has scrolled up to read.
  useLayoutEffect(() => {
    const log = logRef.current
    if (log && log.scrollHeight - log.scrollTop - log.clientHeight < 120) log.scrollTop = log.scrollHeight
  }, [turns])

  if (!open) return null

  const submit = () => {
    if ((!draft.trim() && !image) || streamId) return
    send(draft)
    setDraft('')
  }
  const ready = !!draft.trim() || !!image
  // A picture pasted or dropped into the box goes with the next message.
  const takePicture = (file: File) => void pictureData(file).then((picture) => picture && useAssistant.setState({ image: picture, agentMode: false }))
  const saved = turns.filter((turn) => turn.content && !turn.error).map(({ role, content, pageTitle }) => ({ role, content, ...(pageTitle ? { pageTitle } : {}) }))

  return (
    <aside aria-label="Assistant" className="relative flex shrink-0 flex-col border-l border-border bg-surface" style={{ width }}>
      <ResizeHandle
        label="Assistant width"
        edge="left"
        width={width}
        min={MIN_PANEL}
        max={MAX_PANEL}
        onWidth={setDragWidth}
        onCommit={(assistantWidth) => void window.scb.invoke('settings:set', { assistantWidth })}
        onDragging={setResizing}
      />
      <div className="relative flex min-h-0 flex-1 flex-col overflow-hidden">
        {streamId && <div aria-hidden className="sc-generating absolute inset-x-0 top-0 h-0.5" />}
        <header className="flex h-11 shrink-0 items-center gap-1 border-b border-border pr-1.5 pl-3">
          <div className="flex min-w-0 flex-1 items-baseline gap-2">
            <span className="shrink-0 font-medium">Assistant</span>
            {status.model && (
              <button type="button" title="The model it uses. Change it in AI settings." onClick={() => void window.scb.invoke('ai:open-settings')} className="min-w-0 truncate text-xs text-text-faint transition-colors hover:text-text-muted">
                {status.model}
              </button>
            )}
          </div>
          {/* Chat tools wait for a model to chat with; Open in a tab still leads to projects and saved chats. */}
          {status.ready && (
            <>
              <IconButton size="sm" label="New chat" disabled={turns.length === 0} onClick={reset}>
                <SquarePen size={14} strokeWidth={1.75} />
              </IconButton>
              <IconButton size="sm" label="Saved chats" aria-pressed={!!chats} onClick={toggleChats}>
                <History size={14} strokeWidth={1.75} />
              </IconButton>
              <IconButton size="sm" label="Save chat as Markdown" disabled={saved.length === 0 || !!streamId} onClick={() => void window.scb.invoke('chats:export', saved)}>
                <Download size={14} strokeWidth={1.75} />
              </IconButton>
            </>
          )}
          {/* The whole assistant page has room for reports, projects and the chat list. */}
          <IconButton size="sm" label="Open in a tab" onClick={() => void window.scb.invoke('tabs:create', chatId && saved.length > 0 ? `sc://assistant/?chat=${encodeURIComponent(chatId)}` : 'sc://assistant/')}>
            <Maximize2 size={13} strokeWidth={1.75} />
          </IconButton>
          <span aria-hidden className="mx-0.5 h-4 w-px bg-border" />
          <IconButton size="sm" label="Close assistant" shortcut="Ctrl Shift A" onClick={close}>
            <X size={14} strokeWidth={1.75} />
          </IconButton>
        </header>

        {!status.ready ? (
          <div className="flex flex-1 flex-col items-center justify-center gap-3 px-6 text-center">
            <p className="text-text-muted">
              {status.hostedAvailable
                ? 'Use scTerra AI for free, with daily limits, or connect your own API key or local model.'
                : 'Connect an AI provider with your own API key, or a local model.'}
            </p>
            {status.hostedAvailable && (
              <>
                <Button variant="primary" onClick={() => void window.scb.invoke('ai:enable-hosted')}>
                  Use scTerra AI
                </Button>
                <p className="text-xs text-text-faint">Your messages, and pages you share, go to our server and its AI provider.</p>
              </>
            )}
            <Button
              variant={status.hostedAvailable ? 'secondary' : 'primary'}
              onClick={() => void window.scb.invoke('ai:open-settings')}
            >
              {status.hostedAvailable ? 'Use my own key' : 'Set up AI'}
            </Button>
          </div>
        ) : chats ? (
          <ChatList />
        ) : (
          <>
            <div ref={logRef} role="log" aria-label="Conversation" className="sc-scroll-quiet flex min-h-0 flex-1 flex-col gap-5 overflow-y-auto px-3.5 py-3">
              {turns.length === 0 && (
                <div className="flex flex-1 flex-col justify-end gap-4 pb-1">
                  <h2 className="text-md font-medium">{canRead && !siteOff ? 'What do you want to know about this page?' : 'What can I help with?'}</h2>
                  {canRead && !siteOff && tab && (
                    <section aria-label="This page" className="flex flex-col overflow-hidden rounded-lg border border-border">
                      {/* The page the questions are about, so it's clear what gets read. */}
                      <div className="flex items-center gap-2.5 border-b border-border bg-bg px-3 py-2.5">
                        <span aria-hidden className="grid size-6 shrink-0 place-items-center rounded-md bg-surface-active text-2xs font-semibold text-text-muted uppercase">
                          {(tab.title || host || '?').trim().charAt(0)}
                        </span>
                        <span className="flex min-w-0 flex-1 flex-col leading-tight">
                          <span className="truncate text-sm">{tab.title || pageUrl}</span>
                          <span className="truncate text-2xs text-text-faint">{host ?? 'This file'}</span>
                        </span>
                      </div>
                      <div className="flex flex-col p-1">
                        {(tab && summarisePromptFor(tab.url) === VIDEO_SUMMARY_PROMPT ? [{ label: 'Summarise with key moments', prompt: VIDEO_SUMMARY_PROMPT }, ...PAGE_STARTERS.slice(1)] : PAGE_STARTERS).map(({ label, prompt }, index) => {
                          const Icon = STARTER_ICONS[index] ?? AlignLeft
                          return (
                            <button
                              key={label}
                              type="button"
                              onClick={() => {
                                setIncludePage(true)
                                send(prompt)
                              }}
                              className="flex h-8 items-center gap-2.5 rounded-md px-2 text-left text-sm text-text-muted transition-colors hover:bg-surface-hover hover:text-text"
                            >
                              <Icon aria-hidden size={14} strokeWidth={1.75} className="shrink-0 text-text-faint" />
                              {label}
                            </button>
                          )
                        })}
                      </div>
                    </section>
                  )}
                  {recent.length > 0 && (
                    <section aria-label="Recent chats" className="-mx-1.5 flex flex-col">
                      <PanelLabel>Recent chats</PanelLabel>
                      {recent.map((chat) => (
                        <button key={chat.id} type="button" onClick={() => useAssistant.getState().openChat(chat.id)} className="group flex h-8 items-center gap-2.5 rounded-md px-1.5 text-left text-sm text-text-muted transition-colors hover:bg-surface-hover hover:text-text">
                          <MessageSquare aria-hidden size={13} strokeWidth={1.75} className="shrink-0 text-text-faint" />
                          <span className="min-w-0 flex-1 truncate">{chat.title}</span>
                          <span className="shrink-0 text-2xs text-text-faint">{when(chat.updatedAt)}</span>
                        </button>
                      ))}
                    </section>
                  )}
                </div>
              )}
              {turns.map((turn, index) => (
                <Fragment key={index}>
                  {summary && index === summary.upTo && (
                    <div role="separator" className="flex items-center gap-2 text-2xs text-text-faint">
                      <span className="h-px flex-1 bg-border" />
                      Earlier messages summed up to make room
                      <span className="h-px flex-1 bg-border" />
                    </div>
                  )}
                  <Message turn={turn} index={index} question={turn.role === 'assistant' ? (turns.slice(0, index).findLast((one) => one.role === 'user')?.content ?? null) : null} streaming={!!streamId && index === turns.length - 1} newest={index === turns.length - 1} />
                </Fragment>
              ))}
            </div>

            <div className="flex shrink-0 flex-col gap-2 px-3 pt-1 pb-2">
              {pickerItems.length > 0 && <ComposerPicker items={pickerItems} selected={pickerSelected} />}
              {mentions.map((id) => {
                const mentioned = allTabs.find((t) => t.id === id)
                if (!mentioned) return null
                return (
                  <div key={id} className="flex items-center gap-1.5 rounded-md bg-surface-hover px-2 py-1 text-xs text-text-muted">
                    <AtSign aria-hidden size={12} strokeWidth={1.75} className="shrink-0" />
                    <span className="min-w-0 flex-1 truncate">{mentioned.title || mentioned.url}</span>
                    <IconButton size="sm" label={`Remove ${mentioned.title}`} onClick={() => unmention(id)}>
                      <X size={12} strokeWidth={2} />
                    </IconButton>
                  </div>
                )
              })}
              {approval && (
                <div role="alertdialog" aria-label="Approve this step" className="flex flex-col gap-2 rounded-md bg-surface-hover p-2.5">
                  <div className="font-medium [overflow-wrap:anywhere]">{approval.text}</div>
                  {approval.reason && <div className="text-xs text-text-muted">{approval.reason}</div>}
                  <div className="flex justify-end gap-2">
                    <Button onClick={() => answerApproval(false)}>Decline</Button>
                    <Button variant="primary" onClick={() => answerApproval(true)}>
                      Allow
                    </Button>
                  </div>
                </div>
              )}
              {image && (
                <div className="flex items-center gap-2 rounded-md bg-surface-hover p-1 pr-1.5 text-xs text-text-muted">
                  <img src={image} alt="" draggable={false} className="size-9 shrink-0 rounded-sm object-cover" />
                  <span className="min-w-0 flex-1 truncate">Picture to ask about</span>
                  <IconButton size="sm" label="Remove picture" onClick={clearImage}>
                    <X size={12} strokeWidth={2} />
                  </IconButton>
                </div>
              )}
              {selection && (
                <div className="flex items-center gap-1.5 rounded-md bg-surface-hover px-2 py-1 text-xs text-text-muted">
                  <Quote aria-hidden size={12} strokeWidth={1.75} className="shrink-0" />
                  <span className="min-w-0 flex-1 truncate">{selection}</span>
                  <IconButton size="sm" label="Remove selection" onClick={clearSelection}>
                    <X size={12} strokeWidth={2} />
                  </IconButton>
                </div>
              )}
              <div
                className="flex flex-col rounded-lg border border-border bg-field transition-colors focus-within:border-border-strong"
                onDragOver={(e) => {
                  if ([...e.dataTransfer.items].some((item) => item.kind === 'file' && item.type.startsWith('image/'))) e.preventDefault()
                }}
                onDrop={(e) => {
                  const file = pictureFile(e)
                  if (!file) return
                  e.preventDefault()
                  takePicture(file)
                }}
              >
                <textarea
                  ref={inputRef}
                  rows={2}
                  value={draft}
                  aria-label="Message the assistant"
                  placeholder={agentMode ? 'What should it do on this page?' : image ? 'Ask about this picture' : 'Ask anything, / for skills, @ for tabs'}
                  onChange={(e) => {
                    setDraft(e.target.value)
                    setPickerIndex(0)
                  }}
                  onPaste={(e) => {
                    const file = pictureFile(e)
                    if (!file) return pasteCleanly(e)
                    e.preventDefault()
                    takePicture(file)
                  }}
                  onKeyDown={(e) => {
                    if (pickerItems.length > 0 && (e.key === 'ArrowDown' || e.key === 'ArrowUp')) {
                      e.preventDefault()
                      const step = e.key === 'ArrowDown' ? 1 : -1
                      setPickerIndex((pickerSelected + step + pickerItems.length) % pickerItems.length)
                    } else if (pickerItems.length > 0 && (e.key === 'Enter' || e.key === 'Tab')) {
                      e.preventDefault()
                      pickerItems[pickerSelected]?.run()
                    } else if (e.key === 'Enter' && !e.shiftKey) {
                      e.preventDefault()
                      submit()
                    }
                  }}
                  className="max-h-40 min-h-13 w-full resize-none bg-transparent px-2.5 pt-2 text-sm text-text outline-none select-text [field-sizing:content] placeholder:text-text-faint"
                />
                <div className="flex items-center gap-1 p-1.5 text-xs">
                  {canRead && !siteOff && (
                    <Chip size="sm" on={sharing} title={sharing ? `Page text is sent to ${status.providerName}. Press to leave it out.` : 'Page text is not sent. Press to send it with your message.'} onClick={() => setIncludePage(!includePage)} className="min-w-0 shrink!" aria-label={`${splitOn ? 'Both pages' : tab?.title || 'This page'}: page text ${sharing ? 'goes with your message' : 'stays here'}`}>
                      {splitOn ? <Columns2 aria-hidden size={12} strokeWidth={1.75} className="shrink-0" /> : <FileText aria-hidden size={12} strokeWidth={1.75} className="shrink-0" />}
                      <span className="truncate">{splitOn ? 'Both pages' : 'This page'}</span>
                    </Chip>
                  )}
                  {canRead && !siteOff && /^https?:/.test(pageUrl) && (
                    <Chip size="sm" on={agentMode} title="Lets the assistant act on this page. You approve every step." onClick={() => setAgentMode(!agentMode)}>
                      <Hand aria-hidden size={12} strokeWidth={1.75} />
                      Act on page
                    </Chip>
                  )}
                  {!agentMode && (
                    <Chip size="sm" on={webSearch} title={webSearch ? 'Searches DuckDuckGo for each message and sends the top results to the model' : 'Search the web for each message'} onClick={() => setWebSearch(!webSearch)}>
                      <Globe aria-hidden size={12} strokeWidth={1.75} />
                      Web
                    </Chip>
                  )}
                  <div className="ml-auto flex shrink-0 items-center gap-0.5 pl-1">
                    {voiceInput && !agentMode && (
                      <VoiceButton
                        onError={setVoiceError}
                        onText={(words) => {
                          setVoiceError(null)
                          setDraft((current) => (current.trim() ? `${current.trimEnd()} ${words}` : words))
                          inputRef.current?.focus()
                        }}
                      />
                    )}
                    {!agentMode && (
                      <IconButton
                        size="sm"
                        label={`Reply style: ${style?.name ?? 'Normal'}`}
                        className={replyStyle === 'normal' ? 'text-text-faint' : 'bg-surface-active text-text'}
                        onClick={(e) => {
                          const rect = e.currentTarget.getBoundingClientRect()
                          void window.scb.invoke('ai:style-menu', rect.left, rect.top)
                        }}
                      >
                        <PenLine size={13} strokeWidth={1.75} />
                      </IconButton>
                    )}
                    {streamId ? (
                      <IconButton label="Stop" onClick={stop} className="size-7 bg-surface-active! text-text!">
                        <Square size={11} strokeWidth={2} className="fill-current" />
                      </IconButton>
                    ) : (
                      <IconButton label="Send" disabled={!ready} className={cx('size-7', ready ? 'bg-text! text-surface! hover:opacity-85' : 'bg-surface-active! text-text-faint! opacity-100!')} onClick={submit}>
                        <ArrowUp size={15} strokeWidth={2} />
                      </IconButton>
                    )}
                  </div>
                </div>
              </div>
              {voiceError && (
                <p role="alert" className="px-1 text-2xs text-danger">
                  {voiceError}
                </p>
              )}
              {(host || statusLine) && (
                <div className="flex min-w-0 items-center justify-between gap-2">
                  {statusLine ? <StatusLine /> : <span />}
                  {host && (
                    <button
                      type="button"
                      onClick={() => void window.scb.invoke('ai:set-site', host, !siteOff)}
                      className="shrink-0 rounded-sm px-1 text-2xs text-text-faint transition-colors hover:text-text"
                    >
                      {siteOff ? 'Allow AI on this site' : 'Off for this site'}
                    </button>
                  )}
                </div>
              )}
            </div>
          </>
        )}
      </div>
    </aside>
  )
}
