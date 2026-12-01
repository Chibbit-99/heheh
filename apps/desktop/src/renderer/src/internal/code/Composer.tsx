import { ArrowUp, AtSign, BookmarkPlus, ChevronDown, FileText, Globe, ImagePlus, Keyboard, Pin, Plus, Shield, Square, SquareTerminal, X, type LucideIcon } from 'lucide-react'
import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { cx, IconButton, Menu, MenuItem, MenuLabel, MenuPanel, MenuSeparator, type MenuTriggerProps } from '@scbrowser/ui'
import { CODER_BUILTIN_COMMANDS, CODER_EFFORTS, CODER_MAX_IMAGES, CODER_MAX_MENTIONS, type CoderEffort, type CoderExtension, type CoderMention, type CoderMode, type CoderModelChoice } from '@scbrowser/shared'
import { api } from '../api'
import { shortTokens, type ContextUse } from './codeState'

export const MODES: { id: CoderMode; label: string; hint: string }[] = [
  { id: 'plan', label: 'Plan', hint: 'It looks around and writes a plan. Nothing changes.' },
  { id: 'ask', label: 'Ask', hint: 'It asks before every change and command.' },
  { id: 'edits', label: 'Auto-edit', hint: 'It changes files without asking, and asks before every command.' },
  { id: 'auto', label: 'Auto', hint: 'It changes files and runs commands without asking. Risky commands (sudo, pushing, deleting outside the project, publishing) still ask.' }
]

export interface ModelPick {
  providerId: string
  providerName: string
  model: string
}

export interface SendPayload {
  text: string
  images: string[]
  mentions: CoderMention[]
  /** What the conversation shows instead of `text`, such as the message without text files dropped in. */
  shown?: string
}

/** A text file dropped into the box from the desktop, sent as part of the message. */
interface DroppedText {
  name: string
  content: string
}

/** Text files this big or smaller go in whole; anything bigger is better attached from the project. */
const MAX_TEXT_BYTES = 200 * 1024
const TEXT_EXTENSIONS = /\.(txt|md|markdown|json|ya?ml|toml|csv|tsv|log|xml|html?|css|scss|less|js|jsx|mjs|cjs|ts|tsx|py|rb|go|rs|java|kt|swift|c|h|cc|cpp|hpp|cs|php|sh|bash|zsh|sql|ini|env|conf|cfg|gradle|lua|r|dart|vue|svelte)$/i
const isText = (file: File) => file.size <= MAX_TEXT_BYTES && (file.type.startsWith('text/') || /json|xml|javascript|typescript|yaml|toml/.test(file.type) || TEXT_EXTENSIONS.test(file.name))

interface MenuRow {
  key: string
  /** Files and tabs show what they are; commands need no icon, as they start with a slash. */
  icon?: LucideIcon
  label: string
  /** What a command takes, shown fainter after its name. */
  args?: string
  detail: string
  pick: () => void
}

/** The box's keys, for the sheet `?` opens. */
const KEYS: [string, string][] = [
  ['Enter', 'Send'],
  ['Shift Enter', 'A new line'],
  ['Shift Tab', 'Next mode: Plan, Ask, Auto-edit, Auto'],
  ['Esc', 'Stop it while it works'],
  ['↑', 'Earlier messages'],
  ['/', 'Commands'],
  ['@', 'Attach a file or tab'],
  ['!', 'Run a command yourself'],
  ['#', 'Add a line to TERRA.md'],
  ['Ctrl Shift P', 'Command palette: every action, mode and session'],
  ['?', 'These keys']
]

/** Files bigger than this aren't worth sending to a model as a picture. */
const MAX_IMAGE_BYTES = 5 * 1024 * 1024
const ARGLESS = new Set(CODER_BUILTIN_COMMANDS.filter((command) => !command.args).map((command) => command.name))

const readImage = (file: File) =>
  new Promise<string | null>((done) => {
    if (!/^image\/(png|jpeg|gif|webp)$/.test(file.type) || file.size > MAX_IMAGE_BYTES) return done(null)
    const reader = new FileReader()
    reader.onload = () => done(typeof reader.result === 'string' ? reader.result : null)
    reader.onerror = () => done(null)
    reader.readAsDataURL(file)
  })

/** How full the model's memory is, as a small ring, with the session's use on hover. */
function ContextRing({ context }: { context: ContextUse }) {
  const share = Math.min(1, context.used / Math.max(1, context.limit))
  const r = 5.5
  const length = 2 * Math.PI * r
  const percent = Math.round(share * 100)
  const label = `Memory ${percent}% full (${shortTokens(context.used)} of ${shortTokens(context.limit)} tokens). This session has used ${shortTokens(context.inputTokens)} in and ${shortTokens(context.outputTokens)} out.`
  return (
    <span role="img" aria-label={label} title={label} className={cx('flex h-5 shrink-0 items-center gap-1 px-1 text-2xs tabular-nums', share > 0.8 ? 'text-danger' : 'text-text-faint')}>
      <svg viewBox="0 0 14 14" className="size-3 -rotate-90">
        <circle cx="7" cy="7" r={r} fill="none" strokeWidth="2" className="stroke-border-strong" />
        <circle cx="7" cy="7" r={r} fill="none" strokeWidth="2" strokeLinecap="round" strokeDasharray={`${share * length} ${length}`} className={share > 0.8 ? 'stroke-danger' : 'stroke-text-muted'} />
      </svg>
      {percent}%
    </span>
  )
}

/** The model for this session, as rows under each provider's name. */
export function ModelRows({ pick, onPick }: { /** The chosen one, ticked; undefined ticks none. */ pick: ModelPick | null | undefined; onPick: (pick: ModelPick | null) => void }) {
  const [choices, setChoices] = useState<CoderModelChoice[] | null>(null)
  useEffect(() => {
    void api().invoke('coder:models').then(setChoices, () => setChoices([]))
  }, [])
  const providers = [...new Set((choices ?? []).map((choice) => choice.providerName))]
  const same = (choice: CoderModelChoice) => (pick === undefined ? undefined : pick?.providerId === choice.providerId && pick.model === choice.model)
  return (
    <>
      <MenuItem label="Same as the assistant" checked={pick === undefined ? undefined : pick === null} onClick={() => onPick(null)} />
      {choices === null && <p className="px-2 py-1.5 text-xs text-text-faint">Finding models…</p>}
      {providers.map((provider) => (
        <div key={provider} role="group" aria-label={provider} className="flex flex-col">
          <MenuLabel>{provider}</MenuLabel>
          {choices!
            .filter((choice) => choice.providerName === provider)
            .map((choice) => (
              <MenuItem key={`${choice.providerId}:${choice.model}`} label={<span className="font-mono text-xs">{choice.model}</span>} checked={same(choice)} onClick={() => onPick(choice)} />
            ))}
        </div>
      ))}
    </>
  )
}

export const effortLabel = (effort: CoderEffort | null) => (effort ? (CODER_EFFORTS.find((option) => option.id === effort)?.label ?? effort) : 'Auto')

/** Five small bars, filled to the level. */
export function EffortBars({ effort }: { effort: CoderEffort | null }) {
  const level = effort ? CODER_EFFORTS.findIndex((option) => option.id === effort) + 1 : 0
  return (
    <span aria-hidden className="flex h-3 shrink-0 items-end gap-px">
      {[1, 2, 3, 4, 5].map((bar) => (
        <span key={bar} className={cx('w-0.75 rounded-[1px]', bar <= level ? 'bg-text-muted' : 'bg-border-strong')} style={{ height: `${4 + bar * 1.6}px` }} />
      ))}
    </span>
  )
}

/** A quiet word-and-chevron button under the box, as Claude's desktop app has for its model and mode. */
const underClass = 'flex h-7 min-w-0 items-center gap-1.5 rounded-md px-2 text-xs text-text-muted transition-colors hover:bg-surface-hover hover:text-text aria-expanded:bg-surface-hover aria-expanded:text-text'

function UnderButton({ props, label, title, children }: { props: MenuTriggerProps; label?: string; title?: string; children: ReactNode }) {
  return (
    <button type="button" {...props} aria-label={label} title={title} className={underClass}>
      {children}
      <ChevronDown aria-hidden size={12} strokeWidth={1.75} className="shrink-0 text-text-faint" />
    </button>
  )
}

export interface ComposerProps {
  enabled: boolean
  ready: boolean
  working: boolean
  placeholder: string
  mode: CoderMode
  onMode: (mode: CoderMode) => void
  /** The project's own commands, and the person's. */
  commands: CoderExtension[]
  defaultModel: string | null
  model: ModelPick | null
  effort: CoderEffort | null
  onModel: (model: ModelPick | null) => void
  onEffort: (effort: CoderEffort | null) => void
  /** What was sent before in this session, newest last, for the up arrow. */
  history: string[]
  /** Opens the model menu when /model asks. */
  modelMenuRequest: number
  context: ContextUse | null
  /** Text to put back in the box, such as a rewound message. Changes when it should. */
  seed: { text: string; at: number } | null
  /** At the end of the line under the box, such as the status line. */
  aside?: ReactNode
  /** A file to attach, sent from the Files tab. Changes when it should. */
  attach?: { path: string; line?: number; at: number } | null
  /** Files sent with every message, shown as pinned chips; × unpins. */
  pins?: string[]
  onPins?: (pins: string[]) => void
  /** Opens the keys sheet when it changes, from the palette. */
  keysRequest?: number
  onSend: (payload: SendPayload) => void
  onStop: () => void
}

/**
 * The box at the bottom, shaped like Claude's desktop app: the message with /commands, @files and
 * @tabs and pictures, a + for what can go with it and Send inside, and the mode, model and thinking
 * as quiet menus on a line under it.
 */
export function Composer({ enabled, ready, working, placeholder, mode, onMode, commands, defaultModel, model, effort, onModel, onEffort, history, modelMenuRequest, context, seed, aside, attach, pins = [], onPins, keysRequest = 0, onSend, onStop }: ComposerProps) {
  const [draft, setDraft] = useState('')
  const [images, setImages] = useState<string[]>([])
  const [mentions, setMentions] = useState<{ token: string; mention: CoderMention }[]>([])
  const [caret, setCaret] = useState(0)
  const [selected, setSelected] = useState(0)
  const [dismissed, setDismissed] = useState(false)
  const [files, setFiles] = useState<string[]>([])
  const [tabs, setTabs] = useState<{ id: number; title: string; url: string }[] | null>(null)
  const [modelOpen, setModelOpen] = useState(false)
  /** How far back the up arrow has gone (0: not looking back), and what was typed before. */
  const [back, setBack] = useState(0)
  const typed = useRef('')
  const picker = useRef<HTMLInputElement>(null)
  const [warning, setWarning] = useState<string | null>(null)
  const box = useRef<HTMLTextAreaElement>(null)

  useEffect(() => {
    if (!seed) return
    setDraft(seed.text)
    box.current?.focus()
  }, [seed])
  useEffect(() => {
    if (modelMenuRequest > 0) setModelOpen(true)
  }, [modelMenuRequest])
  const [keysOpen, setKeysOpen] = useState(false)
  const [texts, setTexts] = useState<DroppedText[]>([])
  useEffect(() => {
    if (keysRequest > 0) {
      setKeysOpen(true)
      box.current?.focus()
    }
  }, [keysRequest])
  /** Reads text files dropped in, whole, to send with the message. */
  const addTexts = async (list: File[]) => {
    const read = await Promise.all(list.filter(isText).map(async (file) => ({ name: file.name, content: await file.text().catch(() => '') })))
    const kept = read.filter((file) => file.content)
    if (kept.length < list.length) setWarning('Only text files up to 200 KB can be dropped in. Attach bigger ones from the project with @.')
    if (kept.length) setTexts((current) => [...current.filter((one) => !kept.some((file) => file.name === one.name)), ...kept].slice(0, 6))
  }
  // A file from the Files tab goes in as if it had been picked with @.
  useEffect(() => {
    if (!attach) return
    const token = `@${attach.path}`
    setMentions((current) => [...current.filter((entry) => entry.token !== token), { token, mention: { kind: 'file', path: attach.path } }])
    // From a terminal link, the line it pointed at goes after it in words.
    const at = attach.line ? `(line ${attach.line}) ` : ''
    setDraft((current) => (current.includes(token) && !at ? current : `${current}${current && !current.endsWith(' ') ? ' ' : ''}${token} ${at}`))
    requestAnimationFrame(() => {
      const end = box.current?.value.length ?? 0
      box.current?.focus()
      box.current?.setSelectionRange(end, end)
    })
  }, [attach])

  // What's being typed right before the caret: a /command at the start, or an @mention anywhere.
  const before = draft.slice(0, caret)
  const slash = /^\/([\w.:-]*)$/.exec(before)?.[1] ?? null
  const at = /(?:^|\s)@([^\s@]*)$/.exec(before)?.[1] ?? null

  useEffect(() => {
    if (at === null || !enabled) return
    const timer = setTimeout(() => void api().invoke('coder:files', at).then(setFiles, () => setFiles([])), 80)
    if (tabs === null) void api().invoke('coder:tabs').then(setTabs, () => setTabs([]))
    return () => clearTimeout(timer)
  }, [at, enabled, tabs])

  const replaceToken = (insert: string, token: RegExp) => {
    const start = before.replace(token, '')
    const next = `${start}${insert}${draft.slice(caret)}`
    setDraft(next)
    const position = start.length + insert.length
    requestAnimationFrame(() => {
      box.current?.setSelectionRange(position, position)
      setCaret(position)
    })
  }

  /** Starts the box with a character that means something (@, !, #), as the + menu offers. */
  const begin = (prefix: string) => {
    const next = prefix === '@' ? `${draft}${draft && !draft.endsWith(' ') ? ' ' : ''}@` : `${prefix}${draft.replace(/^[!#]\s?/, '')}`
    setDraft(next)
    setDismissed(false)
    requestAnimationFrame(() => {
      const end = prefix === '@' ? next.length : prefix.length
      box.current?.focus()
      box.current?.setSelectionRange(end, end)
      setCaret(end)
    })
  }

  const rows: MenuRow[] = useMemo(() => {
    if (dismissed) return []
    if (slash !== null) {
      const all = [...CODER_BUILTIN_COMMANDS.map((command) => ({ name: command.name, description: command.description, args: command.args ?? '' })), ...commands.map((command) => ({ name: command.name, description: command.description, args: '' }))]
      return all
        .filter((command) => command.name.toLowerCase().startsWith(slash.toLowerCase()))
        .slice(0, 12)
        .map((command) => ({
          key: `/${command.name}`,
          label: `/${command.name}`,
          args: command.args,
          detail: command.description,
          pick: () => {
            if (ARGLESS.has(command.name) && CODER_BUILTIN_COMMANDS.some((builtin) => builtin.name === command.name)) {
              setDraft('')
              onSend({ text: `/${command.name}`, images: [], mentions: [] })
              return
            }
            replaceToken(`/${command.name} `, /\/[\w.:-]*$/)
          }
        }))
    }
    if (at !== null) {
      const wanted = at.toLowerCase().replace(/^tab:/, '')
      const fileRows = (at.startsWith('tab:') ? [] : files).slice(0, 8).map((path) => ({
        key: `file:${path}`,
        icon: FileText,
        label: path.split('/').at(-1)!,
        // A file at the top of the project needs no path beside its name.
        detail: path.includes('/') ? path.slice(0, path.lastIndexOf('/')) : '',
        pick: () => {
          const token = `@${path}`
          setMentions((current) => [...current.filter((entry) => entry.token !== token), { token, mention: { kind: 'file', path } }])
          replaceToken(`${token} `, /@[^\s@]*$/)
        }
      }))
      const tabRows = (tabs ?? [])
        .filter((tab) => !wanted || tab.title.toLowerCase().includes(wanted) || tab.url.toLowerCase().includes(wanted))
        .slice(0, 5)
        .map((tab) => ({
          key: `tab:${tab.id}`,
          icon: Globe,
          label: tab.title || tab.url,
          detail: 'Tab',
          pick: () => {
            const token = `@tab:${(tab.title || 'page').replace(/\s+/g, '-').replace(/[^\w.-]/g, '').slice(0, 30) || 'page'}`
            setMentions((current) => [...current.filter((entry) => entry.token !== token), { token, mention: { kind: 'tab', tabId: tab.id } }])
            replaceToken(`${token} `, /@[^\s@]*$/)
          }
        }))
      return [...fileRows, ...tabRows]
    }
    return []
  }, [dismissed, slash, at, commands, files, tabs, before, draft, caret])

  const highlighted = Math.min(selected, Math.max(0, rows.length - 1))

  const addImages = async (list: File[]) => {
    const room = CODER_MAX_IMAGES - images.length
    const read = (await Promise.all(list.slice(0, Math.max(0, room)).map(readImage))).filter((url): url is string => !!url)
    if (list.length > room || read.length < Math.min(list.length, room)) setWarning(`Up to ${CODER_MAX_IMAGES} pictures, each under 5 MB, as PNG, JPEG, GIF or WebP.`)
    if (read.length) setImages((current) => [...current, ...read].slice(0, CODER_MAX_IMAGES))
  }

  const send = () => {
    const typed = draft.trim()
    if ((!typed && images.length === 0 && texts.length === 0) || !enabled || !ready) return
    // Dropped text files go along in full; the conversation shows only their names.
    const text = texts.length ? `${typed || 'Look at these files.'}\n\n${texts.map((file) => `<file name="${file.name.replace(/"/g, '')}">\n${file.content}\n</file>`).join('\n\n')}` : typed
    const shown = texts.length ? `${typed || 'Look at these files.'}\n(with ${texts.map((file) => file.name).join(', ')})` : undefined
    // Pinned files go with every message, as if attached with @.
    const picked = mentions.filter((entry) => typed.includes(entry.token)).map((entry) => entry.mention)
    const pinned = pins.filter((path) => !picked.some((mention) => mention.kind === 'file' && mention.path === path)).map((path): CoderMention => ({ kind: 'file', path }))
    onSend({ text, images, mentions: [...picked, ...pinned].slice(0, CODER_MAX_MENTIONS), ...(shown ? { shown } : {}) })
    setDraft('')
    setImages([])
    setTexts([])
    setMentions([])
    setWarning(null)
    setBack(0)
  }

  /** Earlier messages with the up and down arrows, as in a terminal. */
  const recall = (step: 1 | -1) => {
    const next = Math.max(0, Math.min(history.length, back + step))
    if (next === back) return false
    if (back === 0) typed.current = draft
    setBack(next)
    const text = next === 0 ? typed.current : history[history.length - next]!
    setDraft(text)
    requestAnimationFrame(() => box.current?.setSelectionRange(text.length, text.length))
    return true
  }

  // Files and tabs picked with @ that are still in the message, shown as chips above it.
  const attached = mentions.filter((entry) => draft.includes(entry.token))
  const detach = (token: string) => {
    setDraft((current) => current.split(`${token} `).join('').split(token).join(''))
    setMentions((current) => current.filter((entry) => entry.token !== token))
    box.current?.focus()
  }

  const modeInfo = MODES.find((candidate) => candidate.id === mode) ?? MODES[1]!
  const canSend = (!!draft.trim() || images.length > 0 || texts.length > 0) && enabled && ready
  // `!` runs a command yourself and `# ` adds a line to TERRA.md, as in Claude Code.
  const special = draft.startsWith('!') ? 'shell' : draft.startsWith('# ') ? 'memory' : null
  const modelLabel = model?.model ?? defaultModel ?? 'Model'

  return (
    <div className="flex flex-col gap-1">
      <div className={cx('@container relative flex flex-col rounded-xl border bg-field shadow-[0_1px_2px_oklch(0_0_0/0.04)] transition-colors', special === 'shell' ? 'border-text-muted' : special === 'memory' ? 'border-accent' : 'border-border focus-within:border-border-strong')}>
        {rows.length > 0 && (
          <ul role="listbox" aria-label={slash !== null ? 'Commands' : 'Files and tabs'} className="sc-glass-strong absolute inset-x-0 bottom-full z-20 mb-1.5 max-h-72 overflow-y-auto rounded-lg p-1 text-text shadow-3">
            {rows.map((row, index) => (
              <li
                key={row.key}
                role="option"
                aria-selected={index === highlighted}
                onMouseDown={(e) => {
                  e.preventDefault()
                  row.pick()
                }}
                onMouseEnter={() => setSelected(index)}
                className={cx('flex h-8 cursor-default items-center gap-2.5 rounded-md px-2 text-xs', index === highlighted && 'bg-surface-hover')}
              >
                {row.icon && <row.icon aria-hidden size={13} strokeWidth={1.75} className="shrink-0 text-text-faint" />}
                <span title={row.label} className={cx('max-w-[55%] shrink-0 truncate', row.icon ? 'text-text' : 'font-mono text-2xs text-text')}>
                  {row.label}
                  {row.args && <span className="text-text-faint"> {row.args}</span>}
                </span>
                <span className="min-w-0 flex-1 truncate text-text-faint">{row.detail}</span>
              </li>
            ))}
          </ul>
        )}
        {images.length > 0 && (
          <div className="flex gap-1.5 px-3 pt-3">
            {images.map((url, index) => (
              <div key={index} className="group relative size-12 shrink-0 overflow-hidden rounded-md border border-border">
                <img src={url} alt={`Picture ${index + 1}`} className="size-full object-cover" />
                <button type="button" aria-label={`Remove picture ${index + 1}`} onClick={() => setImages((current) => current.filter((_, i) => i !== index))} className="absolute top-0.5 right-0.5 grid size-4 place-items-center rounded-sm bg-surface/90 text-text opacity-0 transition-opacity group-hover:opacity-100 focus-visible:opacity-100">
                  <X size={10} strokeWidth={2.25} />
                </button>
              </div>
            ))}
          </div>
        )}
        {(attached.length > 0 || pins.length > 0 || texts.length > 0) && (
          <ul aria-label="Attached" className="flex flex-wrap gap-1 px-3 pt-3">
            {pins.map((path) => (
              <li key={`pin:${path}`} className="flex h-6 max-w-60 min-w-0 items-center gap-1 rounded-md border border-border-strong bg-surface-active pr-0.5 pl-1.5 text-2xs text-text-muted">
                <Pin aria-hidden size={11} strokeWidth={1.75} className="shrink-0" />
                <span title={`${path}\nPinned: sent with every message`} className="min-w-0 truncate font-mono text-text">
                  {path.split('/').at(-1)}
                </span>
                <button type="button" aria-label={`Unpin ${path}`} onClick={() => onPins?.(pins.filter((one) => one !== path))} className="grid size-4 shrink-0 place-items-center rounded-sm text-text-faint hover:bg-surface-hover hover:text-text">
                  <X size={10} strokeWidth={2} />
                </button>
              </li>
            ))}
            {texts.map((file) => (
              <li key={`text:${file.name}`} className="flex h-6 max-w-60 min-w-0 items-center gap-1 rounded-md border border-border bg-surface pr-0.5 pl-1.5 text-2xs text-text-muted">
                <FileText aria-hidden size={11} strokeWidth={1.75} className="shrink-0" />
                <span title={`${file.name}\nSent in full with the message`} className="min-w-0 truncate font-mono text-text">
                  {file.name}
                </span>
                <button type="button" aria-label={`Remove ${file.name}`} onClick={() => setTexts((current) => current.filter((one) => one.name !== file.name))} className="grid size-4 shrink-0 place-items-center rounded-sm text-text-faint hover:bg-surface-hover hover:text-text">
                  <X size={10} strokeWidth={2} />
                </button>
              </li>
            ))}
            {attached.map((entry) => (
              <li key={entry.token} className="flex h-6 max-w-60 min-w-0 items-center gap-1 rounded-md border border-border bg-surface pr-0.5 pl-1.5 text-2xs text-text-muted">
                {entry.mention.kind === 'tab' ? <Globe aria-hidden size={11} strokeWidth={1.75} className="shrink-0" /> : <FileText aria-hidden size={11} strokeWidth={1.75} className="shrink-0" />}
                <span title={entry.token.slice(1)} className="min-w-0 truncate font-mono text-text">
                  {entry.mention.kind === 'file' ? entry.mention.path.split('/').at(-1) : entry.token.slice(5)}
                </span>
                <button type="button" aria-label={`Remove ${entry.token.slice(1)}`} onClick={() => detach(entry.token)} className="grid size-4 shrink-0 place-items-center rounded-sm text-text-faint hover:bg-surface-hover hover:text-text">
                  <X size={10} strokeWidth={2} />
                </button>
              </li>
            ))}
          </ul>
        )}
        {keysOpen && (
          <div className="absolute inset-x-0 bottom-full z-20 mb-1.5">
            <MenuPanel label="Keyboard shortcuts" role="dialog" className="p-2">
              <p className="px-1 pb-1.5 text-2xs font-medium text-text-faint">Keys in the box · any key closes this</p>
              <dl className="grid grid-cols-[auto_1fr] items-center gap-x-4 gap-y-1.5 px-1 text-xs">
                {KEYS.map(([keys, what]) => (
                  <div key={what} className="contents">
                    <dt className="flex gap-1">
                      {keys.split(' ').map((key) => (
                        <kbd key={key} className="sc-kbd" data-mark={/^[^\w\s]$/.test(key) || undefined}>
                          {key}
                        </kbd>
                      ))}
                    </dt>
                    <dd className="text-text-muted">{what}</dd>
                  </div>
                ))}
              </dl>
            </MenuPanel>
          </div>
        )}
        {warning && <p className="px-3.5 pt-2.5 text-2xs text-danger">{warning}</p>}
        {special && (
          <p role="status" className={cx('flex items-center gap-1.5 px-3.5 pt-2.5 text-2xs', special === 'shell' ? 'text-text-muted' : 'text-accent')}>
            {special === 'shell' ? <SquareTerminal aria-hidden size={11} strokeWidth={1.75} /> : <BookmarkPlus aria-hidden size={11} strokeWidth={1.75} />}
            {special === 'shell' ? 'Command: runs in your project folder now, and Terra Code sees what it printed' : 'Memory: Enter adds this line to TERRA.md, read at the start of every session'}
          </p>
        )}
        <textarea
          ref={box}
          aria-label="Describe a change"
          value={draft}
          disabled={!enabled}
          placeholder={placeholder}
          onChange={(e) => {
            setDraft(e.target.value)
            setBack(0)
            setCaret(e.target.selectionStart)
            setSelected(0)
            setDismissed(false)
          }}
          onSelect={(e) => setCaret(e.currentTarget.selectionStart)}
          onPaste={(e) => {
            const pictures = [...e.clipboardData.files].filter((file) => file.type.startsWith('image/'))
            if (pictures.length === 0) return
            e.preventDefault()
            void addImages(pictures)
          }}
          onDragOver={(e) => {
            if ([...e.dataTransfer.items].some((item) => item.kind === 'file')) e.preventDefault()
          }}
          onDrop={(e) => {
            const files = [...e.dataTransfer.files]
            if (files.length === 0) return
            e.preventDefault()
            const pictures = files.filter((file) => file.type.startsWith('image/'))
            if (pictures.length) void addImages(pictures)
            const others = files.filter((file) => !file.type.startsWith('image/'))
            if (others.length) void addTexts(others)
          }}
          onBlur={() => setKeysOpen(false)}
          onKeyDown={(e) => {
            if (keysOpen) setKeysOpen(false)
            // ? on an empty box shows the keys, as in Claude Code.
            if (e.key === '?' && draft === '' && !keysOpen) {
              e.preventDefault()
              setKeysOpen(true)
              return
            }
            if (rows.length > 0) {
              if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
                e.preventDefault()
                setSelected((highlighted + (e.key === 'ArrowDown' ? 1 : -1) + rows.length) % rows.length)
                return
              }
              // A command typed out in full goes with Enter; Tab (or Enter on a part of one) completes it.
              const typedInFull = slash !== null && rows[highlighted]!.key.toLowerCase() === `/${slash.toLowerCase()}`
              if (e.key === 'Tab' || (e.key === 'Enter' && !e.shiftKey && !typedInFull)) {
                e.preventDefault()
                rows[highlighted]!.pick()
                return
              }
              if (e.key === 'Escape') {
                e.preventDefault()
                setDismissed(true)
                return
              }
            }
            if (e.key === 'Enter' && !e.shiftKey) {
              e.preventDefault()
              send()
              return
            }
            // Shift+Tab steps through Plan, Ask, Auto-edit and Auto, as in other coding agents.
            if (e.key === 'Tab' && e.shiftKey) {
              e.preventDefault()
              const at = MODES.findIndex((option) => option.id === mode)
              onMode(MODES[(at + 1) % MODES.length]!.id)
              return
            }
            if (e.key === 'Escape' && working) {
              e.preventDefault()
              onStop()
              return
            }
            const field = e.currentTarget
            const onFirstLine = !field.value.slice(0, field.selectionStart).includes('\n')
            const onLastLine = !field.value.slice(field.selectionEnd).includes('\n')
            if (e.key === 'ArrowUp' && onFirstLine && (draft === '' || back > 0) && recall(1)) e.preventDefault()
            else if (e.key === 'ArrowDown' && onLastLine && back > 0 && recall(-1)) e.preventDefault()
          }}
          className={cx('max-h-56 min-h-12 resize-none bg-transparent px-3.5 pt-3 pb-1 text-text outline-none [field-sizing:content] placeholder:text-text-faint disabled:cursor-not-allowed', special === 'shell' ? 'font-mono text-xs leading-5' : 'text-sm leading-relaxed')}
        />
        <div className="flex items-center gap-1 px-2 pb-2">
          <input
            ref={picker}
            type="file"
            accept="image/png,image/jpeg,image/gif,image/webp"
            multiple
            hidden
            onChange={(e) => {
              const files = [...(e.target.files ?? [])]
              e.target.value = ''
              if (files.length) void addImages(files)
            }}
          />
          <Menu
            label="Add to the message"
            placement="above"
            width="w-72"
            trigger={(props) => (
              <IconButton {...props} label="Add to the message" disabled={!enabled} className="size-7">
                <Plus size={15} strokeWidth={1.75} />
              </IconButton>
            )}
          >
            {(close) => (
              <>
                <MenuItem icon={<ImagePlus size={14} strokeWidth={1.75} />} label="Attach a picture" hint="Or paste or drop one in the box" disabled={images.length >= CODER_MAX_IMAGES} onClick={() => (close(), picker.current?.click())} />
                <MenuItem icon={<AtSign size={14} strokeWidth={1.75} />} label="A file or tab" hint="Type @ and part of its name" onClick={() => (close(), begin('@'))} />
                <MenuSeparator />
                <MenuItem icon={<SquareTerminal size={14} strokeWidth={1.75} />} label="Run a command yourself" hint="Start with !, and Terra Code sees what it printed" onClick={() => (close(), begin('!'))} />
                <MenuItem icon={<BookmarkPlus size={14} strokeWidth={1.75} />} label="Add to TERRA.md" hint="Start with # and a space" onClick={() => (close(), begin('# '))} />
                <MenuSeparator />
                <MenuItem icon={<Keyboard size={14} strokeWidth={1.75} />} label="Keyboard shortcuts" hint="Or ? in an empty box" onClick={() => (close(), setKeysOpen(true), box.current?.focus())} />
              </>
            )}
          </Menu>
          <span className="min-w-0 flex-1" />
          {/* Only once it's worth knowing; the summary takes over when it fills. */}
          {context && context.used / Math.max(1, context.limit) >= 0.1 && <ContextRing context={context} />}
          {working && draft.trim() && (
            <IconButton label="Send to Terra Code" className="size-7 bg-text! text-surface! hover:opacity-85" onClick={send}>
              <ArrowUp size={15} strokeWidth={2} />
            </IconButton>
          )}
          {working ? (
            <IconButton label="Stop" shortcut="Esc" onClick={onStop} className="size-7 bg-surface-active! text-text!">
              <Square size={11} strokeWidth={2} className="fill-current" />
            </IconButton>
          ) : (
            <IconButton label="Send" disabled={!canSend} className={cx('size-7', canSend ? 'bg-text! text-surface! hover:opacity-85' : 'bg-surface-active! text-text-faint! opacity-100!')} onClick={send}>
              <ArrowUp size={15} strokeWidth={2} />
            </IconButton>
          )}
        </div>
      </div>

      <div className="flex min-h-7 items-center gap-0.5 px-0.5">
        <Menu
          label="Changes"
          placement="above"
          width="w-80"
          trigger={(props) => (
            <UnderButton props={props} label={`Changes: ${modeInfo.label}`} title={`${modeInfo.hint} Shift+Tab switches.`}>
              <Shield aria-hidden size={12} strokeWidth={1.75} className="shrink-0" />
              {modeInfo.label}
            </UnderButton>
          )}
        >
          {(close) => (
            <>
              <MenuLabel>What it may do without asking · Shift+Tab switches</MenuLabel>
              {MODES.map((option) => (
                <MenuItem key={option.id} label={option.label} hint={option.hint} checked={mode === option.id} onClick={() => (close(), onMode(option.id))} />
              ))}
            </>
          )}
        </Menu>
        <Menu
          label="Model for this session"
          placement="above"
          width="w-72"
          open={modelOpen}
          onOpenChange={setModelOpen}
          trigger={(props) => (
            <UnderButton props={props} label={modelLabel} title={`The model for this session. Commands you allow run with your own permissions.`}>
              <span className="max-w-44 truncate">{modelLabel}</span>
            </UnderButton>
          )}
        >
          {(close) => (
            <ModelRows
              pick={model}
              onPick={(next) => {
                onModel(next)
                close()
              }}
            />
          )}
        </Menu>
        <Menu
          label="Thinking"
          placement="above"
          width="w-80"
          trigger={(props) => (
            <UnderButton props={props} label={`Thinking: ${effortLabel(effort)}`} title="How hard the model thinks">
              <EffortBars effort={effort} />
              {effort && <span className="@max-[480px]:hidden">{effortLabel(effort)}</span>}
            </UnderButton>
          )}
        >
          {(close) => (
            <>
              <MenuLabel>How hard the model thinks before acting. Higher is slower and uses more of your limit.</MenuLabel>
              {[{ id: null, label: 'Auto', hint: 'Medium for coding, or the model’s own default' }, ...CODER_EFFORTS].map((option) => (
                <MenuItem key={option.label} icon={<EffortBars effort={option.id} />} label={option.label} hint={option.hint} checked={effort === option.id} onClick={() => (close(), onEffort(option.id))} />
              ))}
            </>
          )}
        </Menu>
        <span className="min-w-0 flex-1" />
        {aside}
      </div>
    </div>
  )
}
