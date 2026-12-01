import type { WorkspaceSchedule } from './tabs'
import type { SiteFont } from './siteFont'
import type { BookmarkGroup, DownloadAction, DownloadInfo, PermissionPrompt } from './library'
import type { Suggestion } from './omnibox'
import type { AccentId } from './privacy'
import type { CleanupRow, PageRect, PutAwayTab, TabSearchRow } from './tabs'
import type { SiteContentBlock } from './siteContent'

/**
 * The overlay is a transparent view stacked above web pages so popups drawn by the chrome
 * UI (omnibox dropdown, tooltips) aren't hidden under the page. The chrome UI describes
 * what to show in window coordinates; the main process sizes the overlay to fit.
 */
export interface OmniboxPopupState {
  anchor: PageRect
  suggestions: Suggestion[]
  selectedIndex: number
  /** Replaces the rows once the person has asked a question. */
  answer: OmniboxAnswer | null
  /** What was typed, so rows can show the part that matched. */
  query?: string
}

export interface OmniboxAnswer {
  question: string
  text: string
  streaming: boolean
  error: string | null
  /** Saved chats are on, so this can carry on in the assistant. */
  canContinue: boolean
}

export interface TooltipState {
  anchor: PageRect
  label: string
  shortcut?: string
  /** A second, quieter line, which makes it a small card (tab hover cards). */
  detail?: string
  /** Below the anchor, or beside it to the right (for side tabs). */
  placement?: 'below' | 'right'
  /** Lets a long label wrap, for full addresses. */
  wrap?: boolean
  /** A small picture of the tab's page, over the title (tab hover cards with previews on). */
  image?: string
}

/** A card's width: a label over this many characters wraps. */
export const TOOLTIP_CARD = { width: 300, wrapWidth: 480, lineHeight: 16, padding: 12 }
/** The picture of a page in a hover card, inside the card's padding. */
export const TAB_PREVIEW = { width: 276, height: 156, gap: 8 }

/** How much room a tooltip or card takes, worked out from its text, since the overlay sizes to fit before drawing. */
export function tooltipSize(tooltip: Pick<TooltipState, 'label' | 'shortcut' | 'detail' | 'wrap' | 'image'>): { width: number; height: number } {
  const { label, shortcut, detail, wrap, image } = tooltip
  if (image) {
    const size = tooltipSize({ label, detail })
    return { width: TOOLTIP_CARD.width, height: size.height + TAB_PREVIEW.height + TAB_PREVIEW.gap }
  }
  if (!detail && !wrap) {
    const text = label.length + (shortcut ? shortcut.length + 2 : 0)
    return { width: Math.min(TOOLTIP_REGION.maxWidth, text * TOOLTIP_REGION.charWidth + TOOLTIP_REGION.padding), height: TOOLTIP_REGION.height }
  }
  const max = wrap ? TOOLTIP_CARD.wrapWidth : TOOLTIP_CARD.width
  const perLine = Math.floor((max - TOOLTIP_CARD.padding * 2) / TOOLTIP_REGION.charWidth)
  // Titles stop at two lines; addresses wrap as far as they go.
  const labelLines = Math.min(wrap ? 12 : 2, Math.max(1, Math.ceil(label.length / perLine)))
  const width = Math.min(max, Math.max(label.length, detail?.length ?? 0) * TOOLTIP_REGION.charWidth + TOOLTIP_CARD.padding * 2)
  return { width, height: (labelLines + (detail ? 1 : 0)) * TOOLTIP_CARD.lineHeight + TOOLTIP_CARD.padding + (detail ? 4 : 0) }
}

/** Where a tooltip's box goes in the window. */
export function tooltipBox(tooltip: TooltipState): PageRect {
  const { anchor } = tooltip
  const { width, height } = tooltipSize(tooltip)
  // Centred on the tab beside it, but never above the window's top, where a tall card with a picture would start for the first tabs.
  if (tooltip.placement === 'right') return { x: anchor.x + anchor.width + TOOLTIP_GAP, y: Math.max(TOOLTIP_GAP, Math.round(anchor.y + anchor.height / 2 - height / 2)), width, height }
  // A wrapped address starts where the text does; anything else centres under its anchor.
  const x = tooltip.wrap ? anchor.x - TOOLTIP_CARD.padding / 2 : anchor.x + anchor.width / 2 - width / 2
  // A card under the first tab across the top would start off the window's left edge.
  return { x: Math.max(TOOLTIP_GAP, x), y: anchor.y + anchor.height + TOOLTIP_GAP, width, height }
}

export interface OverlayState {
  omnibox: OmniboxPopupState | null
  tooltip: TooltipState | null
}

/** Popups the main process owns, shown near the top-left of the page. */
export interface PermissionPopupState {
  prompt: PermissionPrompt
  x: number
  y: number
}

/** The small form for editing a bookmark. */
export interface BookmarkEditorState {
  id: number
  title: string
  url: string
  groupId: number | null
  groups: BookmarkGroup[]
  /** Editing from the toolbar also offers the address; from the page it's the page's own. */
  editUrl: boolean
  x: number
  y: number
}

/** Whether to keep a login someone just used. The password stays in the main process. */
export interface PasswordPromptState {
  host: string
  username: string
  update: boolean
  /** The vault has to be opened or created first, so saving goes by way of that. */
  needs: 'unlock' | 'setup' | null
  x: number
  y: number
}

/** The list under a sign-in field: saved logins to fill, or a new strong password for a sign-up form. */
export interface PasswordSuggestState {
  host: string
  logins: { id: string; username: string }[]
  /** The vault is locked, so the only row is to open it. */
  locked: boolean
  /** A field for a new password, so the list offers to make one. */
  generate: boolean
  x: number
  y: number
  width: number
}

export const PASSWORD_SUGGEST = { rowHeight: 34, maxRows: 5, minWidth: 260, maxWidth: 380, footer: 30 }

export function passwordSuggestHeight(state: Pick<PasswordSuggestState, 'logins' | 'locked' | 'generate'>): number {
  const rows = state.locked ? 1 : Math.min(PASSWORD_SUGGEST.maxRows, state.logins.length) + (state.generate ? 1 : 0)
  return Math.max(1, rows) * PASSWORD_SUGGEST.rowHeight + PASSWORD_SUGGEST.footer + POPUP_PADDING * 2
}

/** A site or proxy asking for a username and password. */
export interface AuthPopupState {
  requestId: number
  host: string
  /** Written by the site, so it's shown as a quote and never as our own words. */
  realm: string
  /** The password would travel unencrypted. */
  insecure: boolean
  x: number
  y: number
}

export interface CleanupPopupState {
  rows: CleanupRow[]
  x: number
  y: number
}

export interface TabSearchState {
  rows: TabSearchRow[]
  /** Recently closed, archived and snoozed tabs, listed under the open ones once something is typed. */
  putAway: PutAwayTab[]
  x: number
  y: number
}

/** Asks before a link opens another app, such as `claude://`. */
export interface AppLinkPromptState {
  url: string
  scheme: string
  appName: string
  /** The site asking, or null when the person entered the address themselves. */
  host: string | null
  x: number
  y: number
}

export interface ExtensionRow {
  id: string
  name: string
  /** A data address. */
  icon: string | null
  pinned: boolean
  hasAction: boolean
}

export interface ExtensionsPopupState {
  rows: ExtensionRow[]
  height: number
  x: number
  y: number
}

/** The panel hanging from the toolbar's Downloads button, as Firefox has it: the latest downloads and how each is going. */
export interface DownloadsPopupState {
  items: DownloadInfo[]
  /** Finished files by download id: a small picture of an image, or the system's icon for the kind of file, as data addresses. */
  previews?: Record<string, string>
  x: number
  y: number
}

export const DOWNLOADS_POPUP = { width: 372, row: 60, header: 44, footer: 45, maxRows: 5, empty: 96 }

export const downloadsPopupHeight = (state: Pick<DownloadsPopupState, 'items'>) =>
  DOWNLOADS_POPUP.header + DOWNLOADS_POPUP.footer + (state.items.length === 0 ? DOWNLOADS_POPUP.empty : Math.min(state.items.length, DOWNLOADS_POPUP.maxRows) * DOWNLOADS_POPUP.row + 8)

export const isDownloadAction = (value: unknown): value is DownloadAction => value === 'pause' || value === 'resume' || value === 'cancel' || value === 'open' || value === 'show' || value === 'remove' || value === 'open-when-done' || value === 'copy-image'

export interface WorkspaceEditorState {
  /** Null while creating one. */
  id: string | null
  name: string
  focus: boolean
  schedule: WorkspaceSchedule | null
  vpn: boolean
  /** Whether any VPN connection has been added, so the switch can do something. */
  vpnAvailable: boolean
  /** False after "Remove VPN", which hides the workspace's VPN switch. */
  vpnInstalled?: boolean
  canRemove: boolean
  x: number
  y: number
}

/** What can be changed for the open site, from the padlock in the address bar. */
export interface SiteControlsState {
  /** The site without `www.`, as settings key it. */
  site: string
  host: string
  secure: boolean
  /** Null while tracking protection is off everywhere. */
  tracking: boolean | null
  blocked: number
  /** What was blocked on this page, most first. */
  blockedHosts: { host: string; count: number }[]
  blockedOpen: boolean
  font: SiteFont
  ai: boolean
  forgetOnClose: boolean
  /** Its data is cleared when its last tab closes. */
  forgetOnTabsClose: boolean
  zoom: number
  permissions: { permission: string; label: string; allowed: boolean }[]
  /** The page's address, for its QR code. */
  url: string
  /** Who vouched for the site's connection and until when, once Chromium has checked it this run. */
  certificate?: { issuer: string; subject: string; validFrom: number; validTo: number } | null
  /** How many cookies the site keeps, counted after the panel opens. */
  cookies?: number | null
  /** Shows the page's QR code in place of the controls. */
  qrOpen: boolean
  /** Every workspace, when there's more than one, and the one this site always opens in (null: wherever you are). */
  workspaces: { id: string; name: string }[]
  workspace: string | null
  /** What the site may do (scripts, images, pop-ups, protected content), folded under "Site settings". */
  content: { id: SiteContentBlock | 'autoplay' | 'dark'; label: string; hint: string; blocked: boolean; locked: boolean }[]
  contentOpen: boolean
  x: number
  y: number
}

export type SiteAction = 'tracking' | 'ai' | 'forget-on-close' | `forget:${'keep' | 'quit' | 'tabs'}` | 'zoom-in' | 'zoom-out' | 'zoom-reset' | 'forget-now' | 'settings' | 'blocked-toggle' | 'qr-toggle' | 'copy-link' | `font:${SiteFont}` | `permission:${string}` | `workspace:${string}` | 'content-toggle' | `content:${SiteContentBlock | 'autoplay' | 'dark'}`

export const isSiteAction = (value: unknown): value is SiteAction =>
  typeof value === 'string' && (/^(tracking|ai|forget-on-close|forget:(?:keep|quit|tabs)|zoom-in|zoom-out|zoom-reset|forget-now|settings|blocked-toggle|qr-toggle|copy-link|content-toggle|content:(?:scripts|images|popups|drm|autoplay|dark)|font:(?:default|sans|serif|mono))$/.test(value) || /^permission:[\w:.-]{1,64}$/.test(value) || /^workspace:[\w-]{0,64}$/.test(value))

export const SITE_POPUP = { width: 320, header: 58, row: 44, permissionRow: 36, contentRow: 42, footer: 48, blockedRow: 24, maxBlockedRows: 6, qr: 280 }

export function siteControlsHeight(state: Pick<SiteControlsState, 'permissions'> & Partial<Pick<SiteControlsState, 'blockedOpen' | 'blockedHosts' | 'qrOpen' | 'workspaces' | 'content' | 'contentOpen'>>): number {
  if (state.qrOpen) return SITE_POPUP.header + SITE_POPUP.qr + SITE_POPUP.footer
  const permissions = state.permissions.length > 0 ? 28 + state.permissions.length * SITE_POPUP.permissionRow : 0
  const blocked = state.blockedOpen ? Math.min(state.blockedHosts?.length ?? 0, SITE_POPUP.maxBlockedRows) * SITE_POPUP.blockedRow + 8 : 0
  const rows = 5 + ((state.workspaces?.length ?? 0) > 1 ? 1 : 0)
  const content = state.content ? SITE_POPUP.permissionRow + (state.contentOpen ? state.content.length * SITE_POPUP.contentRow + 4 : 0) : 0
  return SITE_POPUP.header + rows * SITE_POPUP.row + blocked + content + permissions + SITE_POPUP.footer + 10
}

/** The palette's place, with what it shows before anything is typed and the skills it can run. */
export interface PaletteState {
  x: number
  y: number
  /** Command ids, newest first. */
  recent: string[]
  skills: { id: string; name: string }[]
  /** Commands not offered here, such as the VPN's once it's removed. */
  hidden?: string[]
  /** Each command's key as it's set now, by command id ('' when the person took it away). */
  keys?: Record<string, string>
}

export interface WorkspaceEdit {
  id: string | null
  name: string
  focus: boolean
  schedule: WorkspaceSchedule | null
  vpn: boolean
}

export interface BookmarkEdit {
  id: number
  title: string
  url: string
  groupId: number | null
}

/** A link opened over the page, without making a tab. Its page is a native view inside `card`, under the header. */
export interface LinkPreviewState {
  /** The dimmed page area behind it, which closes the preview when clicked. */
  backdrop: PageRect
  card: PageRect
  title: string
  url: string
  loading: boolean
}

export interface OverlayView extends OverlayState {
  permission: PermissionPopupState | null
  /** Left edge and top of the command palette, when it's open. */
  palette: PaletteState | null
  tabSearch: TabSearchState | null
  appLink: AppLinkPromptState | null
  extensionsPopup: ExtensionsPopupState | null
  /** The border and shadow of an extension's panel, whose page is a native view above this. */
  extensionFrame: PageRect | null
  accent: AccentId
  performance: boolean
  /** Brief confirmation near the top right of the page. */
  /** A short note in the corner, with one button when there's something to undo. */
  toast: { text: string; x: number; y: number; action?: string } | null
  bookmarkEditor: BookmarkEditorState | null
  auth: AuthPopupState | null
  passwordPrompt: PasswordPromptState | null
  passwordSuggest: PasswordSuggestState | null
  cleanup: CleanupPopupState | null
  workspaceEditor: WorkspaceEditorState | null
  linkPreview: LinkPreviewState | null
  siteControls: SiteControlsState | null
  downloads: DownloadsPopupState | null
}

export const EMPTY_OVERLAY: OverlayState = { omnibox: null, tooltip: null }

/** Transparent space kept around popups so their shadows aren't clipped. */
export const OVERLAY_MARGIN = 12
export const SUGGESTION_ROW_HEIGHT = 36
export const POPUP_PADDING = 4
export const POPUP_GAP = 4
export const TOOLTIP_GAP = 6
/** Tooltips block clicks where they're drawn, so they take no more room than their text needs. */
export const TOOLTIP_REGION = { maxWidth: 320, height: 28, charWidth: 7, padding: 24 }
export const PALETTE_POPUP = { width: 560, height: 380, top: 72 }
export const TOAST_POPUP = { width: 300, height: 40, inset: 8 }
export const BOOKMARK_POPUP = { width: 320, height: 248, inset: 8 }
export const PERMISSION_POPUP = { width: 340, height: 120, inset: 8 }
export const ANSWER_HEIGHT = 300
export const AUTH_POPUP = { width: 340, height: 248 }
export const EXTENSIONS_POPUP = { width: 320, rowHeight: 36, chrome: 98, maxHeight: 460 }
export const APP_LINK_POPUP = { width: 360, height: 132 }
export const PASSWORD_POPUP = { width: 340, height: 96, inset: 8 }
export const CLEANUP_POPUP = { width: 480, height: 420, top: 72 }
export const WORKSPACE_POPUP = { width: 320, height: 362 }
/** The header above a link preview's page, and how far the card keeps from the page's edges. */
export const LINK_PREVIEW = { header: 44, inset: 40, maxWidth: 1180, minWidth: 360 }

/** Where a link preview's card goes in the page area, and where its page sits inside the card. */
export function linkPreviewLayout(page: PageRect): { card: PageRect; view: PageRect } {
  const inset = page.width < 720 ? 12 : LINK_PREVIEW.inset
  const width = Math.max(Math.min(LINK_PREVIEW.minWidth, page.width), Math.min(LINK_PREVIEW.maxWidth, page.width - inset * 2))
  const height = Math.max(LINK_PREVIEW.header + 80, page.height - inset * 2)
  const card = { x: Math.round(page.x + (page.width - width) / 2), y: Math.round(page.y + (page.height - height) / 2), width: Math.round(width), height: Math.round(height) }
  return { card, view: { x: card.x, y: card.y + LINK_PREVIEW.header, width: card.width, height: card.height - LINK_PREVIEW.header } }
}

/** Window-space rectangle each popup occupies, including its shadow margin. */
export function overlayRegions(state: OverlayView): PageRect[] {
  const regions: PageRect[] = []
  if (state.omnibox && (state.omnibox.answer || state.omnibox.suggestions.length > 0)) {
    const { anchor, suggestions, answer } = state.omnibox
    regions.push({
      x: anchor.x - OVERLAY_MARGIN,
      y: anchor.y + anchor.height + POPUP_GAP - OVERLAY_MARGIN,
      width: anchor.width + OVERLAY_MARGIN * 2,
      height: (answer ? ANSWER_HEIGHT : suggestions.length * SUGGESTION_ROW_HEIGHT + POPUP_PADDING * 2) + OVERLAY_MARGIN * 2
    })
  }
  const popups = [
    state.auth && { ...state.auth, ...AUTH_POPUP },
    state.passwordPrompt && { ...state.passwordPrompt, width: PASSWORD_POPUP.width, height: PASSWORD_POPUP.height },
    state.passwordSuggest && { ...state.passwordSuggest, height: passwordSuggestHeight(state.passwordSuggest) },
    state.appLink && { ...state.appLink, ...APP_LINK_POPUP },
    state.extensionsPopup && { ...state.extensionsPopup, width: EXTENSIONS_POPUP.width },
    state.extensionFrame,
    state.cleanup && { ...state.cleanup, ...CLEANUP_POPUP },
    state.workspaceEditor && { ...state.workspaceEditor, ...WORKSPACE_POPUP },
    state.siteControls && { ...state.siteControls, width: SITE_POPUP.width, height: siteControlsHeight(state.siteControls) },
    state.downloads && { ...state.downloads, width: DOWNLOADS_POPUP.width, height: downloadsPopupHeight(state.downloads) }
  ]
  for (const popup of popups) {
    if (popup) regions.push({ x: popup.x - OVERLAY_MARGIN, y: popup.y - OVERLAY_MARGIN, width: popup.width + OVERLAY_MARGIN * 2, height: popup.height + OVERLAY_MARGIN * 2 })
  }
  if (state.tooltip) regions.push(tooltipBox(state.tooltip))
  if (state.bookmarkEditor) {
    regions.push({
      x: state.bookmarkEditor.x - OVERLAY_MARGIN,
      y: state.bookmarkEditor.y - OVERLAY_MARGIN,
      width: BOOKMARK_POPUP.width + OVERLAY_MARGIN * 2,
      height: BOOKMARK_POPUP.height + OVERLAY_MARGIN * 2
    })
  }
  for (const popup of [state.palette, state.tabSearch]) {
    if (!popup) continue
    regions.push({
      x: popup.x - OVERLAY_MARGIN,
      y: popup.y - OVERLAY_MARGIN,
      width: PALETTE_POPUP.width + OVERLAY_MARGIN * 2,
      height: PALETTE_POPUP.height + OVERLAY_MARGIN * 2
    })
  }
  if (state.linkPreview) regions.push(state.linkPreview.backdrop)
  if (state.toast) {
    regions.push({
      x: state.toast.x - OVERLAY_MARGIN,
      y: state.toast.y - OVERLAY_MARGIN,
      width: TOAST_POPUP.width + OVERLAY_MARGIN * 2,
      height: TOAST_POPUP.height + OVERLAY_MARGIN * 2
    })
  }
  if (state.permission) {
    regions.push({
      x: state.permission.x + PERMISSION_POPUP.inset - OVERLAY_MARGIN,
      y: state.permission.y + PERMISSION_POPUP.inset - OVERLAY_MARGIN,
      width: PERMISSION_POPUP.width + OVERLAY_MARGIN * 2,
      height: PERMISSION_POPUP.height + OVERLAY_MARGIN * 2
    })
  }
  return regions
}

/** Most important first: anything that needs an answer outranks what's only passing through. */
const OVERLAY_LAYERS: (keyof OverlayView)[] = ['linkPreview', 'auth', 'permission', 'passwordPrompt', 'appLink', 'palette', 'tabSearch', 'bookmarkEditor', 'workspaceEditor', 'cleanup', 'siteControls', 'downloads', 'extensionFrame', 'extensionsPopup', 'omnibox', 'passwordSuggest', 'toast', 'tooltip']

const touches = (a: PageRect, b: PageRect) => a.x < b.x + b.width && b.x < a.x + a.width && a.y < b.y + b.height && b.y < a.y + a.height

/**
 * Where the overlay view goes. It's one rectangle that takes every click inside it, so two popups
 * far apart must never share it: the empty space between them would be an invisible sheet over the
 * tabs and the page, which also keeps the pointer from ever clearing a tooltip. Only what touches
 * the most important popup is shown; anything else waits its turn, clipped outside the view.
 */
export function overlayBounds(state: OverlayView): PageRect | null {
  let bounds: PageRect | null = null
  for (const key of OVERLAY_LAYERS) {
    if (!state[key]) continue
    const layer = unionRect(overlayRegions({ [key]: state[key] } as unknown as OverlayView))
    if (!layer) continue
    if (!bounds) bounds = layer
    else if (touches(bounds, layer)) bounds = unionRect([bounds, layer])
  }
  return bounds
}

export function unionRect(rects: PageRect[]): PageRect | null {
  if (rects.length === 0) return null
  const left = Math.min(...rects.map((r) => r.x))
  const top = Math.min(...rects.map((r) => r.y))
  const right = Math.max(...rects.map((r) => r.x + r.width))
  const bottom = Math.max(...rects.map((r) => r.y + r.height))
  return { x: left, y: top, width: right - left, height: bottom - top }
}
