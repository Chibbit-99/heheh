import { AppWindow, BellOff, BookOpen, Lock, Search, ShieldCheck, ShieldOff, SquareTerminal, Star, TriangleAlert } from 'lucide-react'
import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { cx, IconButton } from '@scbrowser/ui'
import {
  githubTarget,
  buildSuggestions,
  completeDomain,
  OMNIBOX_SCOPES,
  scopeFromInput,
  type OmniboxScope,
  displayUrl,
  effectiveUrl,
  engineById,
  isReaderUrl,
  type AssistantEvent,
  type HistoryEntry,
  type OmniboxAnswer,
  type Suggestion
} from '@scbrowser/shared'
import { clack, hasFlag } from '../shared/funFlags'
import { useApp } from '../state/app'
import { useAutofill } from '../shared/useAutofill'
import { useAssistant } from '../state/assistant'
import { useOverlay } from '../state/overlay'
import { useActiveTab, useTabs } from '../state/tabs'

const SEARCH_SUGGESTION_DELAY_MS = 120
/** How long the pointer rests on a cut-off address before the whole of it shows. */
const ADDRESS_TOOLTIP_DELAY_MS = 600
const MAX_TOOLTIP_ADDRESS = 600

const hostOf = (url: string) => {
  try {
    return new URL(url).host.replace(/^www\./, '')
  } catch {
    return null
  }
}

/** Splits a URL so the host can be emphasised and the rest de-emphasised. */
function formatUrl(url: string): { prefix: string; host: string; rest: string } | null {
  try {
    const parsed = new URL(url)
    if (parsed.protocol !== 'http:' && parsed.protocol !== 'https:') return null
    const rest = url.slice(url.indexOf(parsed.host) + parsed.host.length)
    return { prefix: parsed.protocol === 'http:' ? 'http://' : '', host: parsed.host, rest: rest === '/' ? '' : rest }
  } catch {
    return null
  }
}

function SecurityIcon({ url, editing }: { url: string; editing: boolean }) {
  const props = { size: 14, strokeWidth: 1.75, 'aria-hidden': true } as const
  if (editing || !url || !/^https?:/.test(url)) return <Search {...props} className="text-text-faint" />
  const secure = url.startsWith('https:')
  // On a website, the padlock opens the site's controls: permissions, protection, AI, zoom.
  return (
    <button
      type="button"
      aria-label="Site controls"
      title={secure ? 'Site controls' : 'Not secure. Site controls'}
      onMouseDown={(e) => e.preventDefault()}
      onClick={(e) => {
        e.stopPropagation()
        const rect = e.currentTarget.getBoundingClientRect()
        void window.scb.invoke('site:controls', Math.round(rect.left - 8), Math.round(rect.bottom + 8))
      }}
      className="sc-no-drag -m-1 grid size-6 shrink-0 place-items-center rounded-md transition-colors hover:bg-surface-hover"
    >
      {secure ? <Lock {...props} className="text-text-faint" /> : <TriangleAlert {...props} className="text-danger" />}
    </button>
  )
}

/** History and search-engine matches for the current draft; stale responses are dropped. */
function useMatches(draft: string | null, scope: OmniboxScope | null) {
  const [history, setHistory] = useState<HistoryEntry[]>([])
  const [phrases, setPhrases] = useState<string[]>([])

  useEffect(() => {
    const query = draft?.trim() ?? ''
    if (!query) {
      setHistory([])
      setPhrases([])
      return
    }
    let current = true
    // A scope only needs its own rows: nothing goes to the search engine from @bookmarks.
    if (!scope || scope === 'history') void window.scb.invoke('history:search', query).then((entries) => current && setHistory(entries))
    else setHistory([])
    if (scope) setPhrases([])
    const timer = scope
      ? undefined
      : setTimeout(() => {
          void window.scb.invoke('search:suggestions', query).then((list) => current && setPhrases(list))
        }, SEARCH_SUGGESTION_DELAY_MS)
    return () => {
      current = false
      clearTimeout(timer)
    }
  }, [draft, scope])

  return { history, phrases }
}

export function Omnibox() {
  const tab = useActiveTab()
  const [quietRequest, setQuietRequest] = useState<{ requestId: number; origin: string } | null>(null)
  useEffect(() => window.scb.on('permissions:quiet', setQuietRequest), [])
  const tabs = useTabs((s) => s.tabs)
  const focusRequest = useTabs((s) => s.omniboxFocusRequest)
  const setPopup = useOverlay((s) => s.setOmnibox)
  const bookmarks = useApp((s) => s.bookmarks)
  const searchEngine = useApp((s) => s.settings.searchEngine)
  const assistantReady = useAssistant((s) => s.status.ready)
  const sources = useApp((s) => s.settings.suggestionSources)
  const autofillOn = useApp((s) => s.settings.addressAutofill)
  const calculator = useApp((s) => s.settings.addressCalculator)
  const keywords = useApp((s) => s.settings.searchKeywords)
  const protection = useApp((s) => s.settings.trackingProtection)
  const defaultZoom = useApp((s) => s.settings.defaultZoom)
  const hidden = useApp((s) => s.settings.hiddenToolbarItems)
  const compact = useApp((s) => s.compact)
  const privacyOffHosts = useApp((s) => s.privacyOffHosts)
  const boxRef = useRef<HTMLDivElement>(null)
  const inputRef = useRef<HTMLInputElement>(null)
  const [focused, setFocused] = useState(false)
  const [draft, setDraft] = useState<string | null>(null)
  const [selectedIndex, setSelectedIndex] = useState(0)
  const [dismissed, setDismissed] = useState(false)
  const [answer, setAnswer] = useState<OmniboxAnswer | null>(null)
  const [scope, setScope] = useState<OmniboxScope | null>(null)
  /** History rows removed with Shift+Delete, kept out until the next search brings fresh rows. */
  const [forgotten, setForgotten] = useState<ReadonlySet<string>>(new Set())
  const setTooltip = useOverlay((s) => s.setTooltip)
  const tooltipTimer = useRef<ReturnType<typeof setTimeout>>(undefined)
  const answerStream = useRef<string | null>(null)
  const saveChats = useApp((s) => s.settings.saveChats)
  const fullAddresses = useApp((s) => s.settings.fullAddresses)

  const url = tab ? displayUrl(tab.url) : ''
  const bookmarked = bookmarks.some((b) => b.url === url)
  const protectionOff = !!tab && URL.canParse(tab.url) && privacyOffHosts.includes(new URL(tab.url).host)
  // The whole address, https:// and all, when the person asked for it in Settings.
  const formatted = !focused && draft === null && !fullAddresses ? formatUrl(url) : null

  const { history: found, phrases } = useMatches(draft, scope)
  const history = useMemo(() => (forgotten.size ? found.filter((entry) => !forgotten.has(entry.url)) : found), [found, forgotten])
  // Bookmarks first, then history by how often it's visited, then open tabs.
  const autofillUrls = useMemo(
    () => [
      ...(sources.includes('bookmarks') ? bookmarks.map((b) => b.url) : []),
      ...(sources.includes('history') ? history.map((h) => h.url) : []),
      ...(sources.includes('tabs') ? tabs.map((t) => t.url) : [])
    ],
    [sources, bookmarks, history, tabs]
  )
  const { autofill, value: typed, noteInput, accept, dismiss } = useAutofill(draft, autofillUrls, inputRef, autofillOn && !scope, setDraft)
  const value = typed ?? url
  const suggestions = useMemo(
    () =>
      draft === null
        ? []
        : buildSuggestions(draft, {
            history,
            bookmarks,
            tabs,
            activeTabId: tab?.id ?? null,
            searchSuggestions: phrases,
            engine: engineById(searchEngine),
            assistantReady,
            sources,
            autofill,
            calculator,
            scope,
            keywords
          }),
    [draft, history, bookmarks, phrases, tabs, tab?.id, searchEngine, assistantReady, sources, autofill, calculator, scope, keywords]
  )
  // Saved icons only: bookmarked sites, so drawing the list contacts nobody.
  const iconByHost = useMemo(() => new Map(bookmarks.flatMap((b) => (b.icon && hostOf(b.url) ? [[hostOf(b.url)!, b.icon] as const] : []))), [bookmarks])
  const rows = useMemo(
    () =>
      suggestions.map((row) => {
        const target = row.action.type === 'navigate' ? row.action.url : row.kind === 'tab' ? row.detail : undefined
        const icon = row.kind !== 'search' && row.kind !== 'search-suggestion' && target ? iconByHost.get(hostOf(target) ?? '') : undefined
        return icon ? { ...row, icon } : row
      }),
    [suggestions, iconByHost]
  )
  const open = !answer && focused && !dismissed && suggestions.length > 0
  const selected = Math.min(selectedIndex, Math.max(0, suggestions.length - 1))

  // Rows picked in the overlay arrive after this input has blurred, so keep the list in a ref.
  const suggestionsRef = useRef(suggestions)
  suggestionsRef.current = suggestions

  const reset = useCallback(() => {
    setDraft(null)
    setSelectedIndex(0)
    setDismissed(false)
    setScope(null)
    setForgotten(new Set())
  }, [])

  const enterScope = useCallback((next: OmniboxScope) => {
    setScope(next)
    setDraft('')
    setSelectedIndex(0)
    setDismissed(false)
  }, [])

  const closeAnswer = useCallback(() => {
    if (answerStream.current) void window.scb.invoke('ai:cancel', answerStream.current)
    answerStream.current = null
    setAnswer(null)
  }, [])

  /** Only runs once someone chooses to ask. Page text isn't included. */
  const ask = useCallback(
    (question: string) => {
      const streamId = crypto.randomUUID()
      answerStream.current = streamId
      setAnswer({ question, text: '', streaming: true, error: null, canContinue: saveChats })
      void window.scb.invoke('ai:send', streamId, { messages: [{ role: 'user', content: question }], tabId: null, extraTabIds: [], includePage: false, selection: null })
    },
    [saveChats]
  )

  useEffect(
    () =>
      window.scb.on('ai:event', (event: AssistantEvent) => {
        if (event.streamId !== answerStream.current) return
        if (event.type === 'text') setAnswer((current) => current && { ...current, text: current.text + event.text })
        if (event.type === 'error') setAnswer((current) => current && { ...current, streaming: false, error: event.message })
        if (event.type === 'done') setAnswer((current) => current && { ...current, streaming: false })
        if (event.type === 'error' || event.type === 'done') answerStream.current = null
      }),
    []
  )

  useEffect(
    () =>
      window.scb.on('omnibox:answer-action', (action) => {
        if (action === 'stop' && answerStream.current) void window.scb.invoke('ai:cancel', answerStream.current)
        if (action === 'close') closeAnswer()
        if (action === 'continue') {
          setAnswer((current) => {
            if (current) {
              const id = crypto.randomUUID()
              const turns = [
                { role: 'user' as const, content: current.question },
                { role: 'assistant' as const, content: current.text }
              ]
              void window.scb.invoke('chats:save', id, turns).then(() => window.scb.invoke('ai:open-chat', id))
            }
            return null
          })
        }
      }),
    [closeAnswer]
  )

  const run = useCallback(
    (suggestion: Suggestion | undefined) => {
      if (!tab || !suggestion) return
      const { action } = suggestion
      if (action.type === 'ask') {
        ask(action.text)
        reset()
        return
      }
      if (action.type === 'scope') {
        enterScope(action.scope)
        // A click in the overlay took the keyboard; give it back so typing carries on here.
        void window.scb.invoke('omnibox:refocus').then(() => inputRef.current?.focus())
        return
      }
      if (action.type === 'fill') {
        // `yt` becomes `yt `, ready for the search.
        setDraft(action.text)
        setSelectedIndex(0)
        setDismissed(false)
        void window.scb.invoke('omnibox:refocus').then(() => {
          const input = inputRef.current
          input?.focus()
          input?.setSelectionRange(action.text.length, action.text.length)
        })
        return
      }
      if (action.type === 'copy') void window.scb.invoke('omnibox:copy', action.text)
      else if (action.type === 'switch-tab') void window.scb.invoke('tabs:activate', action.tabId)
      else if (action.type === 'ask-page') void window.scb.invoke('ai:open-assistant', action.text)
      else void window.scb.invoke('tabs:navigate', tab.id, action.url)
      reset()
      inputRef.current?.blur()
    },
    [tab, reset, ask, enterScope]
  )

  useEffect(() => window.scb.on('omnibox:pick', (index) => run(suggestionsRef.current[index])), [run])

  // Switching tabs keeps an unsubmitted edit with the tab it was typed in, and brings back the
  // one the next tab had, as other browsers do.
  const keptDrafts = useRef(new Map<number, { draft: string; scope: OmniboxScope | null }>())
  const draftNow = useRef({ draft, scope })
  draftNow.current = { draft, scope }
  const shownTab = useRef<number | null>(null)
  useEffect(() => {
    const kept = keptDrafts.current
    const left = shownTab.current
    if (left !== null && left !== tab?.id) {
      const { draft: typed, scope: typedScope } = draftNow.current
      if (typed !== null && (typed.trim() || typedScope)) kept.set(left, { draft: typed, scope: typedScope })
      else kept.delete(left)
    }
    shownTab.current = tab?.id ?? null
    reset()
    const back = tab ? kept.get(tab.id) : undefined
    if (back) {
      kept.delete(tab!.id)
      setScope(back.scope)
      setDraft(back.draft)
    }
    // Only a change of tab moves drafts; `tab` itself changes with every title and load.
  }, [tab?.id, reset])
  // Tab ids are never reused, so an old entry is only memory: keep the newest few dozen.
  useEffect(() => {
    const kept = keptDrafts.current
    while (kept.size > 40) kept.delete(kept.keys().next().value!)
  }, [tab?.id])
  useEffect(closeAnswer, [tab?.id, tab?.url, closeAnswer])

  useEffect(() => {
    if (focusRequest === 0) return
    inputRef.current?.focus()
    inputRef.current?.select()
  }, [focusRequest])

  // Describe the dropdown to the overlay, re-anchoring if the window is resized.
  useEffect(() => {
    if ((!open && !answer) || !boxRef.current) {
      setPopup(null)
      return
    }
    const box = boxRef.current
    const publish = () => {
      const { x, y, width, height } = box.getBoundingClientRect()
      setPopup({ anchor: { x, y, width, height }, suggestions: answer ? [] : rows, selectedIndex: selected, answer, query: draft?.trim() ?? '' })
    }
    publish()
    window.addEventListener('resize', publish)
    return () => window.removeEventListener('resize', publish)
  }, [open, answer, rows, selected, setPopup, draft])

  const hideAddressTip = useCallback(() => {
    clearTimeout(tooltipTimer.current)
    if (useOverlay.getState().tooltip?.wrap) setTooltip(null)
  }, [setTooltip])
  useEffect(() => hideAddressTip, [hideAddressTip])

  /** The whole address, when the bar has cut it short and nobody's editing it. */
  const showAddressTip = () => {
    clearTimeout(tooltipTimer.current)
    const input = inputRef.current
    const box = boxRef.current
    if (!tab || focused || draft !== null || !input || !box || input.scrollWidth <= input.clientWidth + 1) return
    tooltipTimer.current = setTimeout(() => {
      // Under the whole bar, lined up with the text.
      const { x, width } = input.getBoundingClientRect()
      const { y, height } = box.getBoundingClientRect()
      const full = effectiveUrl(tab.url)
      setTooltip({ anchor: { x, y, width, height }, label: full.length > MAX_TOOLTIP_ADDRESS ? `${full.slice(0, MAX_TOOLTIP_ADDRESS - 1)}…` : full, wrap: true })
    }, ADDRESS_TOOLTIP_DELAY_MS)
  }

  useEffect(() => () => setPopup(null), [setPopup])

  const onKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    const row = open ? suggestions[selected] : undefined
    if (e.key === 'Enter' && (e.ctrlKey || e.metaKey) && !scope && !e.altKey) {
      // Ctrl+Enter: example → https://www.example.com/
      const target = completeDomain(draft ?? '')
      if (target && tab) {
        e.preventDefault()
        void window.scb.invoke('tabs:navigate', tab.id, target)
        reset()
        e.currentTarget.blur()
        return
      }
    }
    if (e.key === 'Delete' && e.shiftKey && row?.kind === 'history' && row.action.type === 'navigate') {
      e.preventDefault()
      const gone = row.action.url
      void window.scb.invoke('history:forget', gone)
      setForgotten((current) => new Set([...current, gone]))
      return
    }
    // Tab after a search keyword adds the space, as Tab-to-search does in other browsers.
    const keywordRow = open && !e.shiftKey ? suggestions.find((suggestion) => suggestion.kind === 'keyword') : undefined
    if (e.key === 'Tab' && keywordRow?.action.type === 'fill') {
      e.preventDefault()
      setDraft(keywordRow.action.text)
      setSelectedIndex(0)
      return
    }
    if (e.key === 'Backspace' && scope && !draft && e.currentTarget.selectionStart === 0 && e.currentTarget.selectionEnd === 0) {
      // Backspace on an empty box leaves the scope, as in Firefox.
      e.preventDefault()
      setScope(null)
      setSelectedIndex(0)
      return
    }
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      if (!open) return
      e.preventDefault()
      const step = e.key === 'ArrowDown' ? 1 : -1
      setSelectedIndex((selected + step + suggestions.length) % suggestions.length)
    } else if (e.key === 'Enter') {
      e.preventDefault()
      if (open) run(suggestions[selected])
      else if (scope) return
      else if (tab && value.trim()) {
        void window.scb.invoke('tabs:navigate', tab.id, autofill?.url ?? value)
        reset()
        e.currentTarget.blur()
      }
    } else if ((e.key === 'ArrowRight' || e.key === 'End') && autofill && !e.shiftKey) {
      // Keep the completed address as typed; the caret moves to its end as usual.
      const kept = accept()
      if (kept !== null) setDraft(kept)
    } else if (e.key === 'Escape') {
      // First Escape closes the dropdown and any completion, the next restores the page's URL, then blur.
      if (answer) closeAnswer()
      else if (open || autofill) {
        setDismissed(true)
        dismiss()
      } else if (scope) reset()
      else if (draft !== null) reset()
      else e.currentTarget.blur()
    }
  }

  return (
    <div
      ref={boxRef}
      className={cx(
        'sc-no-drag relative flex h-8 w-full min-w-0 flex-1 items-center gap-2 rounded-md px-2.5 transition-[background-color,box-shadow]',
        focused ? 'bg-surface shadow-[0_0_0_1px_var(--sc-accent)]' : 'bg-surface shadow-1 hover:shadow-[0_0_0_1px_var(--sc-border-strong)]'
      )}
      onMouseDown={(e) => {
        if (e.target !== inputRef.current) {
          e.preventDefault()
          inputRef.current?.focus()
        }
      }}
    >
      <SecurityIcon url={url} editing={focused && draft !== null} />
      {scope && (
        <span className="-ml-0.5 shrink-0 rounded-sm bg-accent-soft px-1.5 text-xs font-medium leading-5 text-accent">
          {OMNIBOX_SCOPES.find((option) => option.id === scope)!.name}
        </span>
      )}
      <div className="sc-address relative min-w-0 flex-1" onPointerEnter={showAddressTip} onPointerLeave={hideAddressTip} onPointerDown={hideAddressTip}>
        <input
          ref={inputRef}
          value={value}
          spellCheck={false}
          autoComplete="off"
          // Like other browsers: a pasted script can't run unless the person types the prefix themselves.
          onPaste={(e) => {
            const pasted = e.clipboardData.getData('text')
            if (!/^\s*javascript:/i.test(pasted)) return
            e.preventDefault()
            document.execCommand('insertText', false, pasted.replace(/^\s*javascript:/i, ''))
          }}
          role="combobox"
          aria-expanded={open}
          aria-autocomplete="list"
          aria-label="Search or enter address"
          placeholder={scope ? OMNIBOX_SCOPES.find((option) => option.id === scope)!.hint : 'Search or enter address'}
          onContextMenu={(e) => {
            e.preventDefault()
            hideAddressTip()
            void window.scb.invoke('omnibox:context-menu')
          }}
          onChange={(e) => {
            if (hasFlag('clicky-keys')) clack()
            noteInput(e)
            // `@bookmarks ` and the like switch to that scope, keeping whatever follows.
            const scoped = scope ? null : scopeFromInput(e.target.value)
            if (scoped && (scoped.scope !== 'ai' || assistantReady)) {
              enterScope(scoped.scope)
              setDraft(scoped.rest)
              return
            }
            setDraft(e.target.value)
            setSelectedIndex(0)
            setDismissed(false)
          }}
          onFocus={(e) => {
            hideAddressTip()
            setFocused(true)
            e.currentTarget.select()
          }}
          onBlur={() => {
            setFocused(false)
            // An empty scope left behind goes away, once a click on one of its rows has had time to arrive.
            if (scope && !draft) setTimeout(() => document.activeElement !== inputRef.current && reset(), 400)
          }}
          onKeyDown={onKeyDown}
          className={cx(
            'w-full bg-transparent text-sm text-text outline-none placeholder:text-text-faint',
            formatted && 'text-transparent'
          )}
        />
        {formatted && (
          <div aria-hidden className="pointer-events-none absolute inset-0 flex items-center truncate text-sm">
            {formatted.prefix && <span className="text-danger">{formatted.prefix}</span>}
            <span className="text-text">{formatted.host}</span>
            <span className="truncate text-text-faint">{formatted.rest}</span>
          </div>
        )}
      </div>
      {tab && (tab.blockedPopups?.length ?? 0) > 0 && (
        <IconButton
          size="sm"
          label={tab.blockedPopups!.length === 1 ? 'Pop-up blocked' : `${tab.blockedPopups!.length} pop-ups blocked`}
          className="w-auto min-w-6 gap-0.5 px-1 text-text-muted"
          onClick={(e) => {
            const { left, bottom } = e.currentTarget.getBoundingClientRect()
            void window.scb.invoke('popups:menu', left, bottom + 4)
          }}
        >
          <span className="relative mr-0.5 grid place-items-center">
            <AppWindow size={14} strokeWidth={1.75} />
            <span aria-hidden className="absolute -right-0.5 -bottom-0.5 size-1.5 rounded-full bg-danger ring-[1.5px] ring-surface" />
          </span>
          {tab.blockedPopups!.length > 1 && <span className="text-2xs font-medium">{tab.blockedPopups!.length}</span>}
        </IconButton>
      )}
      {tab && /^https?:/.test(tab.url) && protection !== 'off' && !hidden.includes('protection') && !compact && (
        <IconButton
          size="sm"
          label={protectionOff ? 'Tracking protection is off here' : `${tab.blockedCount} blocked. Turn off for this site`}
          className="w-auto min-w-6 gap-0.5 px-1"
          onClick={() => void window.scb.invoke('privacy:toggle-site', new URL(tab.url).host)}
        >
          {protectionOff ? <ShieldOff size={14} strokeWidth={1.75} /> : <ShieldCheck size={14} strokeWidth={1.75} />}
          {!protectionOff && tab.blockedCount > 0 && <span className="text-2xs font-medium">{tab.blockedCount}</span>}
        </IconButton>
      )}
      {/* A site asked to send notifications without being clicked: held here, rather than a popup over the page. */}
      {quietRequest && (
        <IconButton size="sm" label={`${quietRequest.origin.replace(/^https?:\/\//, '')} wants to send notifications. Show the request`} className="text-text-muted" onClick={() => void window.scb.invoke('permissions:show-quiet', quietRequest.requestId)}>
          <BellOff size={14} strokeWidth={1.75} />
        </IconButton>
      )}
      {/* Only a browser with a coding agent can offer this: the repository, issue or pull request, in Terra Code. */}
      {tab && !compact && githubTarget(tab.url) && (
        <IconButton size="sm" label={githubTarget(tab.url)!.kind === 'pull' ? 'Review in Terra Code' : githubTarget(tab.url)!.kind === 'issue' ? 'Work on this issue in Terra Code' : 'Open in Terra Code'} onClick={() => void window.scb.invoke('coder:open-github')}>
          <SquareTerminal size={14} strokeWidth={1.75} />
        </IconButton>
      )}
      {tab && (/^https?:/.test(tab.url) || isReaderUrl(tab.url)) && !hidden.includes('reader') && !compact && (
        <IconButton
          size="sm"
          label={isReaderUrl(tab.url) ? 'Leave reader view' : 'Reader view'}
          shortcut="F9"
          aria-pressed={isReaderUrl(tab.url)}
          className={isReaderUrl(tab.url) ? 'text-accent' : undefined}
          onClick={() => void window.scb.invoke('reader:toggle')}
        >
          <BookOpen size={14} strokeWidth={1.75} />
        </IconButton>
      )}
      {tab && isReaderUrl(tab.url) && (
        <IconButton
          size="sm"
          label="Text size, font and colours"
          className="font-sans text-xs font-medium tracking-tight text-text-muted"
          onClick={(e) => {
            const { left, bottom } = e.currentTarget.getBoundingClientRect()
            void window.scb.invoke('reader:menu', left, bottom + 4)
          }}
        >
          Aa
        </IconButton>
      )}
      {tab && tab.zoomPercent !== (/^(https?|file):/.test(tab.url) ? defaultZoom : 100) && (
        <button
          type="button"
          aria-label={`Zoom ${tab.zoomPercent}%, reset`}
          onClick={() => void window.scb.invoke('zoom:reset')}
          className="shrink-0 rounded-sm px-1.5 text-2xs font-medium text-text-muted hover:bg-surface-active hover:text-text"
        >
          {tab.zoomPercent}%
        </button>
      )}
      {tab && /^(https?|file):/.test(url) && !hidden.includes('bookmark') && (
        <IconButton
          size="sm"
          label={bookmarked ? 'Edit bookmark' : 'Bookmark this page'}
          shortcut="Ctrl D"
          aria-pressed={bookmarked}
          onClick={() => void window.scb.invoke('bookmarks:edit-page', effectiveUrl(tab.url), tab.title)}
        >
          <Star
            size={14}
            strokeWidth={1.75}
            className={bookmarked ? 'fill-accent text-accent' : undefined}
          />
        </IconButton>
      )}
    </div>
  )
}
