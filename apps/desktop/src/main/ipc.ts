import { clipboard, Menu, type BaseWindow, type WebContents } from 'electron'
import { tweakSite } from './ai/siteTweak'
import { TAB_GROUP_COLOURS, TAB_GROUP_COLOUR_NAMES, type TabGroupColour, MAX_TWEAK_REQUEST, READER_CHOICES, SNOOZE_CHOICES, SNOOZE_LABELS, snoozeUntil, type ReaderStyle } from '@scbrowser/shared'
import { keyFor } from './shortcuts'
import {
  engineById,
  isCitationSource,
  isCitationTarget,
  isChatImage,
  isOmniboxScope,
  MAX_CHAT_IMAGES,
  MAX_MENTIONED_TABS,
  MAX_SUGGESTIONS,
  type AssistantMessage,
  type AssistantRequest,
  type BarItem,
  type BriefSummary,
  type StudySummary,
  type Bookmark,
  type ChromeCommands,
  type CommandChannel,
  type OverlayState,
  type PageRect,
  type SavedTurn,
  type Settings,
  type Suggestion
} from '@scbrowser/shared'
import type { BrowserActions } from './actions'
import type { AiService } from './ai/service'
import type { AiStore } from './ai/store'
import { readFlags } from './flags'
import { route, unroute } from './ipcRouter'
import { saveChatMarkdown, saveNote } from './chatExport'
import type { PasswordVault } from './passwords'
import { isPrivate } from './private'
import { isReportSave, saveReport } from './reportExport'
import type { ExtensionManager } from './extensions'
import { popupAppMenu, popupOmniboxMenu, popupBookmarkGroup, popupBookmarkMenu, popupBookmarkOverflow, popupProfilesMenu, popupSelectionMenu, popupTabMenu } from './menus'
import { fetchSearchSuggestions } from './omnibox/searchSuggestions'
import type { Overlay } from './overlay'
import type { PrivacyService } from './privacy/service'
import type { UpdateService } from './updater'
import type { SettingsStore } from './settings'
import type { BookmarksRepo } from './storage/bookmarks'
import type { ChatsRepo } from './storage/chats'
import type { HistoryRepo } from './storage/history'
import type { TabManager } from './tabs/TabManager'
import { useVpnForAi, type VpnService } from './vpn'
import type { SidebarSites } from './sidebarSites'

type Handlers = { [C in CommandChannel]: (...args: Parameters<ChromeCommands[C]>) => ReturnType<ChromeCommands[C]> | Promise<ReturnType<ChromeCommands[C]>> }
type Validators = { [C in CommandChannel]: (args: unknown[]) => args is Parameters<ChromeCommands[C]> }

const isId = (value: unknown): value is number => Number.isInteger(value)
const isRect = (value: unknown): value is PageRect =>
  typeof value === 'object' &&
  value !== null &&
  ['x', 'y', 'width', 'height'].every((k) => Number.isFinite((value as Record<string, unknown>)[k]))

const noArgs = (args: unknown[]): args is [] => args.length === 0
const idArg = (args: unknown[]): args is [number] => args.length === 1 && isId(args[0])
const queryArg = (args: unknown[]): args is [string] =>
  args.length === 1 && typeof args[0] === 'string' && args[0].length <= 2048

const isShortString = (value: unknown, max = 8192): value is string => typeof value === 'string' && value.length <= max
const record = (value: unknown): value is Record<string, unknown> => typeof value === 'object' && value !== null

const isSuggestion = (value: unknown): value is Suggestion => {
  if (!record(value) || !record(value.action)) return false
  const { action } = value
  const validAction =
    (action.type === 'navigate' && isShortString(action.url)) || (action.type === 'switch-tab' && isId(action.tabId)) ||
    ((action.type === 'ask' || action.type === 'ask-page' || action.type === 'copy' || action.type === 'fill') && isShortString(action.text)) ||
    (action.type === 'scope' && isOmniboxScope(action.scope))
  return validAction && isShortString(value.id) && isShortString(value.kind, 32) && isShortString(value.title) &&
    (value.detail === undefined || isShortString(value.detail)) &&
    (value.icon === undefined || (isShortString(value.icon, MAX_ICON_CHARS) && value.icon.startsWith('data:image/')))
}

const MAX_CONVERSATION_CHARS = 2_000_000
/** Saved site icons are small; this only keeps a runaway one out. */
const MAX_ICON_CHARS = 200_000

export const isAssistantRequest = (value: unknown): value is AssistantRequest => {
  if (!record(value) || !Array.isArray(value.messages) || value.messages.length === 0 || value.messages.length > 500) return false
  const messagesOk = value.messages.every(
    (m: unknown) =>
      record(m) &&
      (m.role === 'user' || m.role === 'assistant') &&
      isShortString(m.content, MAX_CONVERSATION_CHARS) &&
      (m.images === undefined || (m.role === 'user' && Array.isArray(m.images) && m.images.every(isChatImage)))
  )
  const pictures = value.messages.reduce((count: number, m: Record<string, unknown>) => count + (Array.isArray(m.images) ? m.images.length : 0), 0)
  return (
    messagesOk &&
    pictures <= MAX_CHAT_IMAGES &&
    (value.tabId === null || isId(value.tabId)) &&
    Array.isArray(value.extraTabIds) &&
    value.extraTabIds.length <= MAX_MENTIONED_TABS &&
    value.extraTabIds.every(isId) &&
    typeof value.includePage === 'boolean' &&
    (value.webSearch === undefined || typeof value.webSearch === 'boolean') &&
    (value.projectId === undefined || isShortString(value.projectId, 64)) &&
    (value.selection === null || isShortString(value.selection, MAX_CONVERSATION_CHARS))
  )
}

export const isTurns = (value: unknown): value is SavedTurn[] =>
  Array.isArray(value) &&
  value.length <= 500 &&
  value.every(
    (t: unknown) =>
      record(t) &&
      (t.role === 'user' || t.role === 'assistant') &&
      isShortString(t.content, MAX_CONVERSATION_CHARS) &&
      (t.pageTitle === undefined || isShortString(t.pageTitle, 2048)) &&
      (t.source === undefined || ['page', 'transcript', 'pdf'].includes(t.source as string)) &&
      (t.truncated === undefined || typeof t.truncated === 'boolean') &&
      (t.sources === undefined || (Array.isArray(t.sources) && t.sources.length <= MAX_MENTIONED_TABS + 1 && t.sources.every((source: unknown) => isCitationSource(source))))
  )

const chatIdArg = (args: unknown[]): args is [string] => args.length === 1 && isShortString(args[0], 64)

const isAnswer = (value: unknown): boolean =>
  record(value) &&
  isShortString(value.question, 4000) &&
  isShortString(value.text, MAX_CONVERSATION_CHARS) &&
  typeof value.streaming === 'boolean' &&
  typeof value.canContinue === 'boolean' &&
  (value.error === null || isShortString(value.error, 2000))

const isOverlayState = (value: unknown): value is OverlayState => {
  if (!record(value)) return false
  const { omnibox, tooltip } = value
  const omniboxOk =
    omnibox === null ||
    (record(omnibox) &&
      isRect(omnibox.anchor) &&
      (omnibox.answer === null || isAnswer(omnibox.answer)) &&
      Number.isInteger(omnibox.selectedIndex) &&
      (omnibox.query === undefined || isShortString(omnibox.query, 4096)) &&
      Array.isArray(omnibox.suggestions) &&
      omnibox.suggestions.length <= MAX_SUGGESTIONS &&
      omnibox.suggestions.every(isSuggestion))
  const tooltipOk =
    tooltip === null ||
    (record(tooltip) &&
      isRect(tooltip.anchor) &&
      isShortString(tooltip.label, 600) &&
      (tooltip.shortcut === undefined || isShortString(tooltip.shortcut, 40)) &&
      (tooltip.detail === undefined || isShortString(tooltip.detail, 200)) &&
      (tooltip.placement === undefined || tooltip.placement === 'below' || tooltip.placement === 'right') &&
      (tooltip.wrap === undefined || typeof tooltip.wrap === 'boolean'))
  return omniboxOk && tooltipOk
}

const validators: Validators = {
  'tabs:create': (args): args is [string?] => args.length === 0 || (args.length === 1 && typeof args[0] === 'string'),
  'tabs:close': idArg,
  'tabs:activate': idArg,
  'tabs:navigate': (args): args is [number, string] =>
    args.length === 2 && isId(args[0]) && typeof args[1] === 'string' && args[1].length <= 8192,
  'tabs:back': idArg,
  'tabs:forward': idArg,
  'tabs:reload': idArg,
  'tabs:stop': idArg,
  'tabs:snapshot': noArgs,
  'layout:page-rect': (args): args is [PageRect] => args.length === 1 && isRect(args[0]),
  'history:search': queryArg,
  'search:suggestions': queryArg,
  'omnibox:copy': (args): args is [string] => args.length === 1 && isShortString(args[0], 200),
  'overlay:set': (args): args is [OverlayState] => args.length === 1 && isOverlayState(args[0]),
  'tabs:move': (args): args is [number, number] => args.length === 2 && isId(args[0]) && isId(args[1]),
  'tabs:mute': (args): args is [number, boolean] => args.length === 2 && isId(args[0]) && typeof args[1] === 'boolean',
  'tabs:search': noArgs,
  'tabs:open-in-browser': noArgs,
  'tabs:devtools-close': (args): args is [] => args.length === 0,
  'tabs:devtools-width': (args): args is [number] => args.length === 1 && typeof args[0] === 'number' && Number.isFinite(args[0]),
  'browser:new-window': noArgs,
  'tabs:split-toggle': noArgs,
  'tabs:split-ratio': (args): args is [number] => args.length === 1 && typeof args[0] === 'number' && Number.isFinite(args[0]),
  'tabs:split-swap': noArgs,
  'tabs:split-with': (args): args is [number, 'left' | 'right'] => args.length === 2 && isId(args[0]) && (args[1] === 'left' || args[1] === 'right'),
  'tabs:collapse': idArg,
  'tabs:memory': idArg,
  'tabs:preview': idArg,
  'popups:menu': (args): args is [number, number] => args.length === 2 && Number.isFinite(args[0]) && Number.isFinite(args[1]),
  'tabs:home': noArgs,
  'reader:menu': (args): args is [number, number] => args.length === 2 && Number.isFinite(args[0]) && Number.isFinite(args[1]),
  'tabs:capture': noArgs,
  'omnibox:context-menu': noArgs,
  'omnibox:refocus': noArgs,
  'history:forget': (args): args is [string] => args.length === 1 && isShortString(args[0]),
  'tabs:split-link': noArgs,
  'tabs:split-keep': (args): args is [number] => args.length === 1 && Number.isInteger(args[0]),
  'tabs:context-menu': idArg,
  'tabs:selection-menu': (args): args is [number[]] => args.length === 1 && Array.isArray(args[0]) && args[0].length >= 1 && args[0].length <= 500 && args[0].every(isId),
  'tabs:sleep': idArg,
  'tabs:set-group': (args): args is [number, string | null] => args.length === 2 && isId(args[0]) && (args[1] === null || isShortString(args[1], 60)),
  'tabs:rename-group': (args): args is [string, string] => args.length === 2 && isShortString(args[0], 60) && isShortString(args[1], 60),
  'tabs:group-menu': (args): args is [string] => args.length === 1 && isShortString(args[0], 60),
  'tabs:open-in-background': (args): args is [string] =>
    args.length === 1 && typeof args[0] === 'string' && /^https?:/i.test(args[0]) && args[0].length <= 8192,
  'bookmarks:list': noArgs,
  'bookmarks:toggle': (args): args is [string, string] =>
    args.length === 2 && isShortString(args[0]) && isShortString(args[1], 1024),
  'bookmarks:context-menu': idArg,
  'bookmarks:groups': noArgs,
  'vpn:summary': noArgs,
  'vpn:use-default': noArgs,
  'browser:is-private': noArgs,
  'passwords:summary': noArgs,
  'flags:get': noArgs,
  'passwords:menu': (args): args is [number, number] => args.length === 2 && typeof args[0] === 'number' && typeof args[1] === 'number',
  'layout:resizing': (args): args is [boolean] => args.length === 1 && typeof args[0] === 'boolean',
  'window:controls': (args): args is [boolean] => args.length === 1 && typeof args[0] === 'boolean',
  'window:control': (args): args is ['minimize' | 'maximize' | 'close'] => args.length === 1 && (args[0] === 'minimize' || args[0] === 'maximize' || args[0] === 'close'),
  'extensions:summary': noArgs,
  'extensions:menu': (args): args is [number, number] => args.length === 2 && Number.isFinite(args[0]) && Number.isFinite(args[1]),
  'extensions:anchor': (args): args is [PageRect] => args.length === 1 && isRect(args[0]),
  'extensions:open': (args): args is [string] => args.length === 1 && isShortString(args[0], 64),
  'extensions:panel-state': noArgs,
  'extensions:panel-rect': (args): args is [PageRect] => args.length === 1 && isRect(args[0]),
  'extensions:panel-toggle': (args): args is [string] => args.length === 1 && isShortString(args[0], 64),
  'extensions:panel-close': noArgs,
  'bookmarks:move-group': (args): args is [number, number | null] => args.length === 2 && isId(args[0]) && (args[1] === null || isId(args[1])),
  'vpn:menu': (args): args is [number, number] => args.length === 2 && typeof args[0] === 'number' && typeof args[1] === 'number',
  'bookmarks:arrange': (args): args is [BarItem[]] =>
    args.length === 1 &&
    Array.isArray(args[0]) &&
    args[0].length <= 10_000 &&
    args[0].every((item: BarItem) => record(item) && (item.kind === 'bookmark' || item.kind === 'group') && isId(item.id)),
  'bookmarks:set-group': (args): args is [number, number | null] => args.length === 2 && isId(args[0]) && (args[1] === null || isId(args[1])),
  'bookmarks:group-menu': (args): args is [number, number, number] => args.length === 3 && isId(args[0]) && typeof args[1] === 'number' && typeof args[2] === 'number',
  'bookmarks:edit-page': (args): args is [string, string] => args.length === 2 && isShortString(args[0]) && isShortString(args[1]),
  'settings:get': noArgs,
  'settings:set': (args): args is [Partial<Settings>] => args.length === 1 && record(args[0]),
  'find:query': (args): args is [string, { forward: boolean; findNext: boolean; matchCase?: boolean }] =>
    args.length === 2 &&
    isShortString(args[0], 1024) &&
    record(args[1]) &&
    typeof args[1].forward === 'boolean' &&
    typeof args[1].findNext === 'boolean' &&
    (args[1].matchCase === undefined || typeof args[1].matchCase === 'boolean'),
  'find:stop': noArgs,
  'zoom:reset': noArgs,
  'menu:open': (args): args is [number, number, boolean] =>
    args.length === 3 && Number.isFinite(args[0]) && Number.isFinite(args[1]) && typeof args[2] === 'boolean',
  'downloads:open-page': noArgs,
  'ai:status': noArgs,
  'ai:send': (args): args is [string, AssistantRequest] =>
    args.length === 2 && isShortString(args[0], 64) && isAssistantRequest(args[1]),
  'ai:cancel': (args): args is [string] => args.length === 1 && isShortString(args[0], 64),
  'ai:set-site': (args): args is [string, boolean] =>
    args.length === 2 && isShortString(args[0], 512) && typeof args[1] === 'boolean',
  'ai:open-settings': noArgs,
  'ai:enable-hosted': noArgs,
  'ai:open-assistant': (args): args is [string] => args.length === 1 && isShortString(args[0]),
  'ai:open-chat': chatIdArg,
  'ai:agent-start': (args): args is [string, string, number] =>
    args.length === 3 && isShortString(args[0], 64) && isShortString(args[1], 4000) && isId(args[2]),
  'ai:agent-answer': (args): args is [string, boolean] => args.length === 2 && isShortString(args[0], 64) && typeof args[1] === 'boolean',
  'tabs:organise': noArgs,
  'chats:list': noArgs,
  'chats:get': chatIdArg,
  'chats:save': (args): args is [string, SavedTurn[]] =>
    args.length === 2 && isShortString(args[0], 64) && isTurns(args[1]),
  'chats:delete': chatIdArg,
  'report:save': isReportSave,
  'privacy:toggle-site': (args): args is [string] => args.length === 1 && isShortString(args[0], 512),
  'reader:toggle': noArgs,
  'coder:open-github': noArgs,
  'downloads:panel': (args): args is [{ x: number; y: number; width: number; height: number }, boolean] =>
    args.length === 2 && typeof args[1] === 'boolean' && !!args[0] && typeof args[0] === 'object' && ['x', 'y', 'width', 'height'].every((key) => Number.isFinite((args[0] as Record<string, unknown>)[key])),
  'permissions:show-quiet': (args): args is [number] => args.length === 1 && isId(args[0]),
  'tabs:cleanup': noArgs,
  'workspaces:switch': (args): args is [string] => args.length === 1 && isShortString(args[0], 64),
  'site:controls': (args): args is [number, number] => args.length === 2 && Number.isFinite(args[0]) && Number.isFinite(args[1]),
  'site:tweak': (args): args is [number, string] => args.length === 2 && isId(args[0]) && typeof args[1] === 'string' && args[1].length <= MAX_TWEAK_REQUEST,
  'workspaces:edit': (args): args is [string | null, number, number] =>
    args.length === 3 && (args[0] === null || isShortString(args[0], 64)) && Number.isFinite(args[1]) && Number.isFinite(args[2]),
  'updates:state': noArgs,
  'updates:install': noArgs,
  'updates:seen': noArgs,
  'briefs:summary': noArgs,
  'briefs:open': noArgs,
  'briefs:dismiss': noArgs,
  'study:summary': noArgs,
  'study:open': noArgs,
  'study:toggle': noArgs,
  'study:menu': (args): args is [number, number] => args.length === 2 && Number.isFinite(args[0]) && Number.isFinite(args[1]),
  'bookmarks:overflow-menu': (args): args is [BarItem[], number, number] =>
    args.length === 3 &&
    Array.isArray(args[0]) &&
    args[0].length <= 10_000 &&
    args[0].every((item: BarItem) => record(item) && (item.kind === 'bookmark' || item.kind === 'group') && isId(item.id)) &&
    Number.isFinite(args[1]) &&
    Number.isFinite(args[2]),
  'profiles:menu': (args): args is [number, number] => args.length === 2 && Number.isFinite(args[0]) && Number.isFinite(args[1]),
  'ai:open-source': (args): args is [{ tabId: number | null; url: string }, { quote: string | null; seconds: number | null }] => args.length === 2 && isCitationSource(args[0]) && isCitationTarget(args[1]),
  'sidebar-sites:toggle': (args): args is [string] => args.length === 1 && isShortString(args[0], 2048),
  'sidebar-sites:rect': (args): args is [PageRect] => args.length === 1 && isRect(args[0]),
  'sidebar-sites:state': noArgs,
  'sidebar-sites:action': (args): args is ['back' | 'reload' | 'open-tab' | 'close'] => args.length === 1 && ['back', 'reload', 'open-tab', 'close'].includes(args[0] as string),
  'sidebar-sites:add-current': noArgs,
  'sidebar-sites:menu': (args): args is [string, number, number] => args.length === 3 && isShortString(args[0], 2048) && Number.isFinite(args[1]) && Number.isFinite(args[2]),
  'chats:export': (args): args is [SavedTurn[]] => args.length === 1 && isTurns(args[0]),
  'ai:compact': (args): args is [AssistantMessage[]] => args.length === 1 && isTurns(args[0]) && args[0].length > 0,
  'notes:save': (args): args is [string, string] => args.length === 2 && isShortString(args[0], 2_000_000) && isShortString(args[1], 500),
  'ai:voice': (args): args is [] => args.length === 0,
  'ai:transcribe': (args): args is [string] => args.length === 1 && isShortString(args[0], 17_000_000) && /^[A-Za-z0-9+/=]*$/.test(args[0].slice(0, 200)),
  'memory:add': (args): args is [string] => args.length === 1 && isShortString(args[0], 500),
  'ai:style-menu': (args): args is [number, number] => args.length === 2 && Number.isFinite(args[0]) && Number.isFinite(args[1]),
  'media:action': (args): args is [number, 'toggle' | 'pip' | 'focus'] => args.length === 2 && isId(args[0]) && ['toggle', 'pip', 'focus'].includes(args[1] as string),
  'media:menu': (args): args is [number, number, number] => args.length === 3 && isId(args[0]) && Number.isFinite(args[1]) && Number.isFinite(args[2])
}

interface IpcServices {
  window: BaseWindow
  tabs: TabManager
  history: HistoryRepo
  bookmarks: BookmarksRepo
  settings: SettingsStore
  overlay: Overlay
  actions: BrowserActions
  onBookmarksChanged: () => void
  /** `fromBar` also offers the address. */
  editBookmark: (bookmark: Bookmark, fromBar: boolean) => void
  vpn: VpnService
  openVpnMenu: (x: number, y: number) => void
  openPasswordMenu: (x?: number, y?: number) => void
  extensions: ExtensionManager
  passwords: PasswordVault
  updates: UpdateService
  editWorkspace: (id: string | null, x: number, y: number) => void
  openSiteControls: (x: number, y: number) => void
  aiStore: AiStore
  ai: AiService
  chats: ChatsRepo
  privacy: PrivacyService
  core: { openSource: (source: { tabId: number | null; url: string }, target: { quote: string | null; seconds: number | null }) => void; briefs: { summary: () => BriefSummary; markSeen: (id: string | null) => void } | null; study: { summary: () => StudySummary } | null; onboarding: { mark: (id: 'assistant') => void } }
  sidebar: { sites: SidebarSites; addCurrent: () => void; menu: (url: string, x: number, y: number) => void }
}

/**
 * Registers the chrome UI command handlers. Only the chrome UI's own WebContents may call
 * them, and every argument list is validated before it reaches the TabManager.
 */
export function registerIpc(chromeUi: WebContents, services: IpcServices): () => void {
  const { passwords, openPasswordMenu, window, tabs, history, bookmarks, settings, overlay, actions, onBookmarksChanged, editBookmark, aiStore, ai, chats, privacy, vpn, openVpnMenu, updates, editWorkspace, openSiteControls, extensions, sidebar, core } = services
  const menuHooks = { repo: bookmarks, onChange: onBookmarksChanged, actions, window, edit: (bookmark: Bookmark) => editBookmark(bookmark, true) }

  const handlers: Handlers = {
    'tabs:create': (url) => tabs.create(url),
    'tabs:close': (id) => {
      const closing = tabs.snapshot().tabs.find((tab) => tab.id === id)
      tabs.close(id)
      if (closing) actions.closedWithMouse(closing.title)
    },
    'tabs:activate': (id) => tabs.activate(id),
    'tabs:navigate': (id, input) => actions.openAddress(id, input),
    'tabs:back': (id) => tabs.back(id),
    'tabs:forward': (id) => tabs.forward(id),
    'tabs:reload': (id) => tabs.reload(id),
    'tabs:stop': (id) => tabs.stop(id),
    'tabs:snapshot': () => tabs.snapshot(),
    'layout:page-rect': (rect) =>
      tabs.setPageRect({
        x: Math.round(rect.x),
        y: Math.round(rect.y),
        width: Math.max(0, Math.round(rect.width)),
        height: Math.max(0, Math.round(rect.height))
      }),
    'history:search': (query) => history.search(query),
    'search:suggestions': async (query) => {
      const { searchSuggestions, searchEngine } = settings.get()
      return searchSuggestions ? fetchSearchSuggestions(query, engineById(searchEngine)) : []
    },
    'omnibox:copy': (text) => clipboard.writeText(text),
    'overlay:set': (state) => overlay.set(state),
    'tabs:move': (id, index) => tabs.move(id, index),
    'tabs:mute': (id, muted) => tabs.setMuted(id, muted),
    'tabs:search': () => actions.searchTabs(),
    'tabs:open-in-browser': () => actions.openInBrowser(),
    'tabs:devtools-width': (width) => tabs.setDevToolsWidth(width),
    'tabs:devtools-close': () => tabs.closeShownDevTools(),
    'browser:new-window': () => actions.openWindow(),
    'tabs:split-toggle': () => tabs.toggleSplit(),
    'tabs:split-ratio': (ratio) => tabs.setSplitRatio(ratio),
    'tabs:split-swap': () => tabs.swapSplit(),
    'tabs:split-with': (id, side) => tabs.splitWith(id, side),
    'tabs:collapse': (id) => tabs.toggleCollapsed(id),
    'tabs:memory': async (id) => tabs.memoryOf(id),
    'tabs:preview': (id) => tabs.preview(id),
    'popups:menu': (x, y) => actions.popupsMenu(x, y),
    'tabs:home': () => actions.goHome(),
    'reader:menu': (x, y) => {
      const style = settings.get().readerStyle
      const pick = <K extends keyof ReaderStyle>(key: K, title: string) => ({
        label: title,
        submenu: (READER_CHOICES[key] as unknown as readonly { id: ReaderStyle[K]; label: string }[]).map((option) => ({
          label: option.label,
          type: 'radio' as const,
          checked: style[key] === option.id,
          click: () => settings.set({ readerStyle: { ...settings.get().readerStyle, [key]: option.id } })
        }))
      })
      Menu.buildFromTemplate([
        pick('size', 'Text size'),
        pick('font', 'Font'),
        pick('width', 'Line width'),
        pick('theme', 'Colours'),
        { type: 'separator' },
        { label: 'Leave reader view', accelerator: keyFor('reader'), registerAccelerator: false, click: actions.toggleReader }
      ]).popup({ window, x: Math.round(x), y: Math.round(y) })
    },
    'tabs:capture': () => tabs.capture(),
    'omnibox:context-menu': () => popupOmniboxMenu(actions, window),
    'omnibox:refocus': () => {
      if (!chromeUi.isDestroyed()) chromeUi.focus()
    },
    'history:forget': (url) => history.delete(url),
    'tabs:split-link': () => tabs.toggleSplitLinked(),
    'tabs:split-keep': (id) => tabs.keepSplitSide(id),
    'tabs:context-menu': (id) => popupTabMenu(id, actions, window),
    'tabs:selection-menu': (ids) => popupSelectionMenu(ids, actions, window, () => !chromeUi.isDestroyed() && chromeUi.send('tabs:selection-done')),
    'tabs:sleep': (id) => tabs.sleep(id),
    'tabs:set-group': (id, name) => tabs.setGroup([id], name === '' ? tabs.freshGroupName() : name),
    'tabs:rename-group': (from, to) => {
      tabs.renameGroup(from, to)
      // Keeps it folded if it was.
      const { collapsedTabGroups, tabGroupColours } = settings.get()
      const renamed = to.trim().slice(0, 60)
      if (collapsedTabGroups.includes(from)) settings.set({ collapsedTabGroups: collapsedTabGroups.map((name) => (name === from ? renamed : name)) })
      // And keeps its colour.
      const colour = tabGroupColours[from]
      if (colour) {
        const { [from]: _old, ...others } = tabGroupColours
        settings.set({ tabGroupColours: { ...others, [renamed]: colour } })
      }
    },
    'tabs:group-menu': (name) =>
      new Promise<'rename' | null>((resolve) => {
        let picked: 'rename' | null = null
        const collapsed = settings.get().collapsedTabGroups.includes(name)
        const fold = (on: boolean) => {
          const others = settings.get().collapsedTabGroups.filter((other) => other !== name)
          settings.set({ collapsedTabGroups: on ? [...others, name] : others })
        }
        const colourGroup = (colour: TabGroupColour | null) => {
          const { [name]: _old, ...others } = settings.get().tabGroupColours
          settings.set({ tabGroupColours: colour ? { ...others, [name]: colour } : others })
        }
        Menu.buildFromTemplate([
          { label: 'Rename group', click: () => (picked = 'rename') },
          { label: collapsed ? 'Expand group' : 'Collapse group', click: () => fold(!collapsed) },
          {
            label: 'Colour',
            submenu: [
              { label: 'None', type: 'radio' as const, checked: !settings.get().tabGroupColours[name], click: () => colourGroup(null) },
              ...TAB_GROUP_COLOURS.map((colour) => ({ label: TAB_GROUP_COLOUR_NAMES[colour], type: 'radio' as const, checked: settings.get().tabGroupColours[name] === colour, click: () => colourGroup(colour) }))
            ]
          },
          {
            label: 'New tab in group',
            click: () => {
              const id = tabs.create()
              if (id !== null && id !== undefined) tabs.setGroup([id], name)
            }
          },
          {
            label: 'Snooze group',
            submenu: SNOOZE_CHOICES.filter((choice) => choice !== 'site' && snoozeUntil(choice, Date.now()) !== null).map((choice) => ({ label: SNOOZE_LABELS[choice], click: () => actions.snoozeGroup(name, choice) }))
          },
          { label: 'Copy links', click: () => actions.copyTabLinks(tabs.snapshot().tabs.filter((tab) => tab.group === name).map((tab) => tab.id)) },
          { type: 'separator' },
          { label: 'Ungroup', click: () => tabs.ungroup(name) },
          { label: 'Close group', toolTip: 'Keeps it, to reopen from the tab menu or the archive page', click: () => actions.closeGroup(name, true) },
          { label: 'Delete group', click: () => actions.closeGroup(name, false) }
        ]).popup({ window, callback: () => setTimeout(() => resolve(picked), 0) })
      }),
    'tabs:open-in-background': (url) => {
      tabs.create(url, { activate: false, afterId: tabs.active?.id })
    },
    'bookmarks:list': () => bookmarks.list(),
    'bookmarks:toggle': (url, title) => {
      bookmarks.toggle(url, title)
      onBookmarksChanged()
    },
    'bookmarks:context-menu': (id) => {
      const bookmark = bookmarks.list().find((b) => b.id === id)
      if (bookmark) popupBookmarkMenu(bookmark, menuHooks)
    },
    'bookmarks:groups': () => bookmarks.groups(),
    'vpn:summary': () => vpn.summary(),
    'vpn:use-default': () => useVpnForAi(vpn),
    'browser:is-private': () => isPrivate,
    'vpn:menu': (x, y) => openVpnMenu(x, y),
    'passwords:summary': () => passwords.state(),
    'flags:get': () => readFlags(),
    'passwords:menu': (x, y) => openPasswordMenu(x, y),
    'window:controls': (shown) => actions.setWindowControls(shown),
    'window:control': (action) => {
      if (action === 'minimize') window.minimize()
      else if (action === 'maximize') (window.isMaximized() ? window.unmaximize() : window.maximize())
      else window.close()
    },
    'layout:resizing': (resizing) => {
      tabs.setResizing(resizing)
      extensions.setPanelHidden(resizing, window)
    },
    'extensions:summary': () => extensions.summary(),
    'extensions:menu': (x, y) => extensions.popupMenu(x, y),
    'extensions:anchor': (rect) => extensions.setAnchor(rect, window),
    'extensions:open': (id) => extensions.open(id),
    'extensions:panel-state': () => extensions.panelState(window),
    'extensions:panel-rect': ({ x, y, width, height }) =>
      extensions.setPanelBounds({ x: Math.round(x), y: Math.round(y), width: Math.max(0, Math.round(width)), height: Math.max(0, Math.round(height)) }, window),
    'extensions:panel-toggle': (id) => extensions.togglePanel(id),
    'extensions:panel-close': () => extensions.closePanel(),
    'bookmarks:move-group': (id, parentId) => {
      bookmarks.moveGroup(id, parentId)
      onBookmarksChanged()
    },
    'bookmarks:arrange': (items) => {
      bookmarks.arrange(items)
      onBookmarksChanged()
    },
    'bookmarks:set-group': (id, groupId) => {
      bookmarks.setGroup(id, groupId)
      onBookmarksChanged()
    },
    'bookmarks:group-menu': (id, x, y) => {
      const group = bookmarks.groups().find((g) => g.id === id)
      const open = (url: string) => {
        if (tabs.active) actions.openAddress(tabs.active.id, url)
      }
      if (group) popupBookmarkGroup(group, menuHooks, open, x, y)
    },
    'bookmarks:edit-page': (url, title) => {
      if (!bookmarks.has(url)) {
        bookmarks.toggle(url, title)
        onBookmarksChanged()
      }
      const bookmark = bookmarks.list().find((b) => b.url === url)
      if (bookmark) editBookmark(bookmark, false)
    },
    'settings:get': () => settings.get(),
    'settings:set': (patch) => settings.set(patch),
    'find:query': (text, options) => tabs.find(text, options),
    'find:stop': () => tabs.stopFind(),
    'zoom:reset': () => {
      if (tabs.active) tabs.setZoom(tabs.active.id, actions.defaultZoom())
    },
    'menu:open': (x, y, compact) => popupAppMenu(actions, settings.get().bookmarksBar === 'always', updates.state(), compact, window, x, y),
    'downloads:open-page': () => actions.openPage('downloads'),
    'ai:status': () => aiStore.status(),
    'ai:send': (streamId, request) => {
      core.onboarding.mark('assistant')
      void ai.send(streamId, request, (event) => {
        if (!chromeUi.isDestroyed()) chromeUi.send('ai:event', event)
      })
    },
    'ai:cancel': (streamId) => ai.cancel(streamId),
    'ai:compact': (messages) => ai.compactChat(messages.map(({ role, content }) => ({ role, content }))),
    'notes:save': (markdown, title) => saveNote(window, markdown, title, settings.get().notesFolder),
    'ai:voice': () => (settings.get().voiceInput ? ai.voiceStatus() : { available: false, service: null }),
    'ai:transcribe': (wav) => ai.transcribe(wav),
    'memory:add': (note) => aiStore.addMemory(note.trim()),
    'ai:set-site': (host, disabled) => aiStore.setSiteDisabled(host, disabled),
    'ai:open-settings': () => actions.openPage('ai'),
    'ai:enable-hosted': () => aiStore.enableHosted(),
    'ai:open-assistant': (text) => {
      ai.setPendingPrompt(text)
      if (tabs.active) tabs.navigate(tabs.active.id, 'sc://assistant')
    },
    'ai:open-chat': (id) => {
      tabs.create(`sc://assistant/?chat=${encodeURIComponent(id)}`, { afterId: tabs.active?.id })
    },
    'ai:agent-start': (streamId, goal, tabId) => {
      void ai.runAgent(streamId, goal, tabId, (event) => {
        if (!chromeUi.isDestroyed()) chromeUi.send('ai:event', event)
      })
    },
    'ai:agent-answer': (approvalId, allow) => ai.answerApproval(approvalId, allow),
    'tabs:organise': () => actions.organiseTabs(),
    'chats:list': () => chats.list(),
    'chats:get': (id) => chats.get(id),
    'chats:save': (id, turns) => {
      if (settings.get().saveChats) chats.save(id, turns)
    },
    'chats:delete': (id) => {
      chats.delete(id)
      void ai.coder.forget(id)
    },
    'report:save': (name, format, content) => saveReport(window, name, format, content, (system, user) => ai.complete(system, user)),
    'privacy:toggle-site': (host) => {
      privacy.toggleSite(host)
      if (tabs.active) tabs.reload(tabs.active.id)
    },
    'reader:toggle': () => actions.toggleReader(),
    'coder:open-github': () => actions.openGithubInCode(),
    'downloads:panel': (anchor, started) => actions.downloadsPanel(anchor, started),
    'permissions:show-quiet': (requestId) => actions.showQuietPermission(requestId),
    'tabs:cleanup': () => actions.cleanupTabs(),
    'workspaces:switch': (id) => tabs.switchWorkspace(id),
    'workspaces:edit': (id, x, y) => editWorkspace(id, x, y),
    'site:controls': (x, y) => openSiteControls(x, y),
    'site:tweak': (tabId, request) =>
      tweakSite(tabs.contentsFor(tabId), request.trim(), {
        settings,
        ready: () => aiStore.status().ready,
        isSiteOff: (host) => aiStore.disabledHosts().includes(host),
        complete: (system, user) => ai.complete(system, user)
      }),
    'updates:state': () => updates.state(),
    'updates:install': () => updates.install(),
    'updates:seen': () => updates.seenWhatsNew(),
    'briefs:summary': () => core.briefs?.summary() ?? { unseen: 0, latest: null },
    'briefs:open': () => {
      const latest = core.briefs?.summary().latest
      tabs.openInternal(latest ? `sc://briefs/#${latest.id}` : 'sc://briefs')
    },
    'briefs:dismiss': () => core.briefs?.markSeen(null),
    'study:summary': () => core.study?.summary() ?? { running: null, breakUntil: null, next: null, mode: 'stopwatch', todayBefore: 0, goalMinutes: 0 },
    'study:open': () => tabs.openInternal('sc://focus'),
    'study:toggle': () => actions.toggleStudy(),
    'study:menu': (x, y) => actions.studyMenu(x, y),
    'bookmarks:overflow-menu': (items, x, y) => {
      const open = (url: string) => {
        if (tabs.active) actions.openAddress(tabs.active.id, url)
      }
      popupBookmarkOverflow(items, menuHooks, open, x, y)
    },
    'profiles:menu': (x, y) => popupProfilesMenu(actions, window, x, y),
    'ai:open-source': (source, target) => core.openSource(source, target),
    // Only sites the person put in the rail can open there.
    'sidebar-sites:toggle': (url) => {
      if (settings.get().sidebarSites.some((site) => site.url === url)) sidebar.sites.toggle(url)
    },
    'sidebar-sites:rect': ({ x, y, width, height }) =>
      sidebar.sites.setBounds({ x: Math.round(x), y: Math.round(y), width: Math.max(0, Math.round(width)), height: Math.max(0, Math.round(height)) }),
    'sidebar-sites:state': () => sidebar.sites.state(),
    'sidebar-sites:action': (action) => sidebar.sites.act(action),
    'sidebar-sites:add-current': () => sidebar.addCurrent(),
    'sidebar-sites:menu': (url, x, y) => sidebar.menu(url, x, y),
    'chats:export': (turns) => saveChatMarkdown(window, turns, settings.get().downloadDir),
    'ai:style-menu': (x, y) => actions.styleMenu(x, y),
    'media:action': (id, action) => actions.mediaAction(id, action),
    'media:menu': (id, x, y) => actions.mediaMenu(id, x, y)
  }

  const channels = Object.keys(handlers) as CommandChannel[]
  for (const channel of channels) {
    route(chromeUi, channel, (_event, ...args: unknown[]) => {
      if (!validators[channel](args)) throw new Error(`Invalid arguments for ${channel}`)
      return (handlers[channel] as (...a: unknown[]) => unknown)(...args)
    })
  }
  return () => unroute(chromeUi)
}
