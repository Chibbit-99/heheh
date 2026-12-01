import { studySession } from './focusTimer'
import { trackPageErrors } from './pageErrors'
import { certificateOf } from './certificates'
import { extractContext } from './ai/pageText'
import { type Settings, siteDarkened, withSiteDark, pairSplitRatio, withPairSplitRatio, isPictureFile, type DownloadInfo, MAX_PROJECT_FILE_CHARS, paletteFavourites, paletteUsage, recordPaletteUse, type PutAwayTab, DOWNLOADS_POPUP, githubTarget, githubTask, remoteIsRepo, readingMinutes, SKILL_COMMAND, snoozeHost, MAX_MENTIONED_TABS, AI_COMMAND, isSiteFont, localDay, siteFontOf, snoozeUntil, withSiteFont, VPN_PALETTE_IDS, ASK_COMMAND, MEDIA_SPEEDS, REPLY_STYLES } from '@scbrowser/shared'
import { pictureAt, pictureOfRegion } from './imageAsk'
import { tabTextMatches } from './tabText'
import { randomFillSync } from 'node:crypto'
import { reloadAfterCrash } from './crashReload'
import { existsSync, statSync } from 'node:fs'
import { join } from 'node:path'
import { pathToFileURL } from 'node:url'
import { readFile, writeFile } from 'node:fs/promises'
import { READ_ALOUD, READ_ALOUD_CSS, READ_ALOUD_WORLD } from './readAloud'
import { app, BrowserWindow, clipboard, ClipboardItem, dialog, Menu, nativeImage, nativeTheme, Notification, safeStorage, screen, shell, type Rectangle } from 'electron'
import { NATIVE_THEME } from '@scbrowser/ui/native-theme'
import iconPath from '../../build/icon.png?asset'
import {
  belongsToSite,
  effectiveUrl,
  MAX_HIDDEN_PER_SITE,
  MAX_SIDEBAR_SITES,
  siteOf,
  siteBlocks,
  withSiteBlock,
  withSiteAutoplay,
  autoplayBlocked,
  SITE_CONTENT_BLOCKS,
  NEW_TAB_URL,
  PALETTE_SHORTCUTS,
  linksMarkdown,
  engineById,
  isJavascriptUrl,
  isTypedAppUrl,
  javascriptUrlCode,
  AUTH_POPUP,
  generatePassword,
  identityName,
  originOf,
  PASSWORD_POPUP,
  PASSWORD_SUGGEST,
  passwordSuggestHeight,
  BOOKMARK_POPUP,
  CLEANUP_POPUP,
  DEFAULT_WORKSPACE,
  suggestCleanup,
  TOAST_POPUP,
  WORKSPACE_POPUP,
  SITE_POPUP,
  siteControlsHeight,
  PERMISSION_LABELS,
  type SiteAction,
  type SiteControlsState,
  type SiteContentBlock,
  type SitePermission,
  byPing,
  errorPageUrl,
  isReaderUrl,
  summarisePromptFor,
  isNewTabUrl,
  sleepMinutes,
  settingCommandPatch,
  SETTING_COMMANDS,
  type Bookmark,
  type PermissionPrompt,
  type TabId,
  type WorkspaceEdit
} from '@scbrowser/shared'
import type { BrowserActions } from './actions'
import { AiError, GROUP_TABS_PROMPT, groupTabsMessage, parseTabCleanup, parseTabCommand, parseTabGroups, parseTidyTitles, TAB_CLEANUP_PROMPT, TAB_COMMAND_PROMPT, tabCommandMessage, TIDY_TITLES_PROMPT } from '@scbrowser/ai'
import { prepareRecap } from './recap'
import { rewriteSelection, togglePageGoogleTranslation, togglePageTranslation } from './ai/pageTools'
import { AiService } from './ai/service'
import { coderBrowser } from './ai/coderBrowser'
import { CoderMcp } from './ai/coderMcp'
import { CoderCloud } from './ai/coderCloud'
import { CoderServer } from './ai/coderServer'
import { toggleLinkHints } from './linkHints'
import { CoderGithub } from './ai/coderGithub'
import { cloneRepo } from './ai/coderSetup'
import { runGit } from './ai/coderGit'
import { KvCoderTrust } from './ai/coderTrust'
import type { BrowserCore, BrowserWindowHandle, Send, WindowOptions } from './browserCore'
import { uniquePath } from './downloads'
import { HttpAuthService, type AuthPrompt } from './httpAuth'
import { registerInternalIpc } from './internalIpc'
import { registerIpc } from './ipc'
import { attachPageMenu } from './menus'
import { Overlay } from './overlay'
import { extractArticle } from './ai/pageText'
import { storeArticle } from './internal/reader'
import { currentProfile, DEFAULT_PROFILE } from './profiles'
import { loadExtraSessions, loadSession } from './session'
import { AppLinks } from './appLinks'
import { attachShortcuts, shortcutKeysNow } from './shortcuts'
import { savePageAs } from './savePage'
import { showJsonViewer } from './jsonViewer'
import { fetchIcon } from './siteIcons'
import { isPrivate, openPrivateWindow } from './private'
import { readFlags } from './flags'
import { darkenPage, recheckDark } from './forceDark'
import { rejectCookieBanner, watchConsentFrames } from './cookieBanners'
import { applySiteTweaks, pickElement } from './siteTweaks'
import { LinkPreview } from './linkPreview'
import { SidebarSites } from './sidebarSites'
import { copySecret, fillDetails, fillLogin, fillLoginInFrame, fillNewPassword, hasLoginForm, loginFrames, nextLoginField, watchForSignIn, type LoginFieldFocus } from './passwordFill'
import { pagesUnloaded, TabManager } from './tabs/TabManager'
import { notificationLabel } from './siteNotifications'
import { pluginServers } from './ai/coderPlugins'
import { extraDirsFor } from './ai/coderDirs'

const TABSTRIP_HEIGHT = 40 // keep in sync with --sc-tabstrip-height
const SLEEP_CHECK_MS = Number(process.env.SCB_E2E && process.env.SCB_SLEEP_CHECK_MS) || 60_000
const VPN_MENU_ROWS = 15
const WINDOW_KEY = 'window'
/** The palette's most recent commands, newest first, from before usage was counted; read once to start the counts. */
const PALETTE_RECENT_KEY = 'palette:recent'
/** Where split view's divider was left, by pair of sites (`withPairSplitRatio`). */
const SPLIT_PAIRS_KEY = 'split:pairs'
/** How often and how lately each palette command ran (`PaletteUse`), kept on this computer. */
const PALETTE_USAGE_KEY = 'palette:usage'
const ZOOM_KEY = 'site-zoom'
const WELCOME_KEY = 'welcome:done'
const WELCOME_URL = 'sc://welcome'
const INTRO_COLORS = { dark: { color: '#000000', symbolColor: '#ffffff' }, light: { color: '#f4f7f8', symbolColor: '#111111' } }
/** How long a just-used login waits to be saved before it's forgotten. */
const RECENT_NAME_MS = 10 * 60_000
const LOGIN_PROMPT_MS = Number(process.env.SCB_E2E && process.env.SCB_LOGIN_HOLD_MS) || 60_000
const CLIPBOARD_WAIT_MS = 2000
const CAPTURE_RETRY_MS = 200
const CAPTURE_ATTEMPTS = 15
const APP_TITLE = isPrivate ? 'scTerra (Private)' : currentProfile() === DEFAULT_PROFILE ? 'scTerra' : `scTerra (${currentProfile()})`

const APP_WINDOW_SIZE = { width: 1100, height: 760 }

/** A little window for a link from another app: small, near the middle of the screen the pointer is on. */
function littleWindowBounds(): { x: number; y: number; width: number; height: number } {
  const { workArea } = screen.getDisplayNearestPoint(screen.getCursorScreenPoint())
  const width = Math.min(860, workArea.width - 80)
  const height = Math.min(680, workArea.height - 80)
  return { x: Math.round(workArea.x + (workArea.width - width) / 2), y: Math.round(workArea.y + (workArea.height - height) / 3), width, height }
}
const CASCADE = 32
/** A new window opens a little down and across, so both can be seen. */
const cascaded = ({ x, y, width, height }: Rectangle): Rectangle => ({ x: x + CASCADE, y: y + CASCADE, width, height })

const zoomSite = (url: string) => (URL.canParse(url) ? new URL(url).host || url : url)

const nativeColors = () => (nativeTheme.shouldUseDarkColors ? NATIVE_THEME.dark : NATIVE_THEME.light)

interface SavedWindow {
  bounds: Rectangle
  maximized: boolean
}

export function createBrowserWindow(core: BrowserCore, options: WindowOptions = {}): BrowserWindowHandle {
  const { kv, settings, history, bookmarks, aiStore } = core.services
  /** Other browser windows' tabs come too, labelled with their window, so tab search reaches every tab. Tab ids are unique across windows. */
  function searchRowsEverywhere() {
    const others = core.windows.filter((handle) => handle.kind === 'browser' && handle.tabs !== tabs)
    return [
      ...tabs.searchRows(),
      ...others.flatMap((handle, index) =>
        handle.tabs.searchRows().map((row) => ({ ...row, workspaceName: [`Window ${index + 2}`, row.workspaceName].filter(Boolean).join(' · ') }))
      )
    ]
  }
  /** Palette usage, started from the old list of recent commands if there's no count yet. */
  function readPaletteUsage() {
    const usage = paletteUsage(kv.get(PALETTE_USAGE_KEY))
    if (Object.keys(usage).length > 0) return usage
    const recent = kv.get(PALETTE_RECENT_KEY)
    const now = Date.now()
    return Array.isArray(recent) ? Object.fromEntries(recent.filter((id): id is string => typeof id === 'string').map((id, index) => [id, { count: 1, last: now - index }])) : {}
  }
  /** Closed, archived and snoozed tabs for tab search, to bring back from it. Private windows keep only what they closed. */
  function putAwayRows(): PutAwayTab[] {
    const web = (url: string) => /^(https?|file):/i.test(url)
    const closed = tabs.recentlyClosed(25).flatMap(({ title, url }, index) => (web(url) ? [{ key: `closed:${index}`, kind: 'closed' as const, title: title || url, url }] : []))
    if (isPrivate) return closed
    const archived = core.archive.list().map((tab) => ({ key: `archived:${tab.id}`, kind: 'archived' as const, title: tab.title || tab.url, url: tab.url }))
    const snoozed = (core.snoozed?.list() ?? []).map((tab) => ({ key: `snoozed:${tab.id}`, kind: 'snoozed' as const, title: tab.title || tab.url, url: tab.url }))
    return [...closed, ...snoozed, ...archived]
  }
  const ownerOf = (id: TabId) => core.windows.find((handle) => handle.tabs.searchRows().some((row) => row.id === id)) ?? { tabs, window }
  const { privacy, downloads, blocker, vpn, sync, passwords, updates, extensions, permissionService } = core
  const kind = options.kind ?? 'browser'
  const isApp = kind === 'app'
  const colors = nativeColors()
  const savedWindow = isApp ? undefined : (kv.get(WINDOW_KEY) as SavedWindow | undefined)
  const openBrowsers = core.windows.filter((handle) => handle.kind === 'browser')
  const window = new BrowserWindow({
    ...(options.restore?.bounds ?? (options.little ? littleWindowBounds() : isApp ? APP_WINDOW_SIZE : openBrowsers.length > 0 ? cascaded(openBrowsers.at(-1)!.window.getNormalBounds()) : (savedWindow?.bounds ?? { width: 1320, height: 860 }))),
    minWidth: 520,
    minHeight: 360,
    show: false,
    title: 'scTerra',
    // A Mac takes the icon from the app bundle; elsewhere the window carries its own.
    ...(process.platform === 'darwin' ? {} : { icon: iconPath }),
    backgroundColor: colors.background,
    titleBarStyle: 'hidden',
    titleBarOverlay: { color: colors.background, symbolColor: colors.foreground, height: TABSTRIP_HEIGHT },
    ...(process.platform === 'darwin' ? { trafficLightPosition: { x: 14, y: 14 } } : {}),
    webPreferences: {
      preload: join(__dirname, '../preload/index.js'),
      sandbox: true,
      contextIsolation: true,
      nodeIntegration: false
    }
  })
  const chromeUi = window.webContents

  const send: Send = (channel, ...payload) => {
    if (!chromeUi.isDestroyed()) chromeUi.send(channel, ...payload)
  }
  const publishBookmarks = () => core.publishBookmarks()
  const siteColours = readFlags().includes('site-colours')
  const forceDark = readFlags().includes('force-dark-pages')
  const pageColours = new WeakMap<Electron.WebContents, string | null>()
  /** Cookie banners are left alone where the person turned tracking protection off. */
  const rejectsBanners = (url: string) => settings.get().rejectCookieBanners && /^https?:/i.test(url) && !privacy.isOff(new URL(url).host)
  const translatedInto = new WeakMap<Electron.WebContents, string>()
  const publishSiteColour = () => {
    if (!siteColours) return
    const contents = tabs.active && tabs.contentsFor(tabs.active.id)
    const color = contents ? pageColours.get(contents) : null
    send('ui:site-colour', color && /^#[0-9a-f]{6,8}$/i.test(color) ? color : null)
  }
  const focusOmnibox = () => {
    chromeUi.focus()
    send('ui:focus-omnibox')
  }
  let fullBeforeVideo = false
  /** The VPN was turned on by switching into a workspace that wants it. */
  let vpnByWorkspace = false
  const tabs = new TabManager(window, {
    otherWindow: isApp ? (url, container) => core.browser().tabs.create(url, { container }) : undefined,
    appOrigin: isApp && options.urls?.[0] ? new URL(options.urls[0]).origin : undefined,
    closeWhenEmpty: () => isApp || core.otherBrowserWindowsOpen(),
    devToolsWidth: () => settings.get().devToolsWidth,
    quietMedia: (url) => settings.get().performanceMode || autoplayBlocked(settings.get().siteAutoplay, url, settings.get().blockAutoplay),
    keepAwake: (url) => {
      const host = siteOf(url)
      return !!host && settings.get().awakeSites.some((site) => host === site || host.endsWith(`.${site}`))
    },
    onDevToolsWidth: (devToolsWidth) => settings.set({ devToolsWidth }),
    onDevToolsCreated: (contents) => {
      attachShortcuts(contents, actions)
      overlay.raise()
    },
    onChange: (snapshot) => {
      // Tabs can still report in while the window is being torn down.
      if (window.isDestroyed()) return
      send('tabs:changed', snapshot)
      if (suggestFor && !tabs.shownBounds(suggestFor.contents)) closeSuggest()
      if (!isApp) core.saver.schedule()
      core.forgetClosedSites()
      overlay.updateTabSearch(searchRowsEverywhere())
      // The padlock's panel follows the open tab: a new site closes it, a zoom or block count updates it.
      if (overlay.siteControlsOpen) overlay.updateSiteControls(siteControls())
      const active = snapshot.tabs.find((t) => t.id === snapshot.activeId)
      window.setTitle(isApp ? active?.title || APP_TITLE : `${active?.title ? `${active.title} — ` : ''}${APP_TITLE}`)
    },
    onTabCreated: (contents) => {
      trackPageErrors(contents)
      attachShortcuts(contents, actions)
      attachPageMenu(contents, actions, window, (page, params) => extensions.menuItems(page, params))
      extensions.addTab(contents, window)
      contents.on('input-event', (_event, input) => {
        if (input.type === 'mouseMove') overlay.clearTooltip()
        // Typing, scrolling or clicking elsewhere puts the list of logins away. A click into a login field brings it back.
        else if (suggestFor?.contents === contents && (input.type === 'keyDown' || input.type === 'mouseDown' || input.type === 'mouseWheel')) closeSuggest()
      })
      if (vpn.summary().enabled) contents.setWebRTCIPHandlingPolicy('disable_non_proxied_udp')
      contents.on('did-finish-load', () => {
        watchTab(contents)
        watchLoginFields(contents)
        void autoFillPassword(contents)
      })
      contents.on('did-start-navigation', (details) => {
        if (details.isMainFrame && suggestFor?.contents === contents) closeSuggest()
      })
      watchConsentFrames(contents, () => rejectsBanners(contents.getURL()))
      if (siteColours) {
        contents.on('did-change-theme-color', (_event, color) => {
          pageColours.set(contents, color)
          publishSiteColour()
        })
      }
      overlay.raise()
    },
    onTabClosed: () => {
      permissionService.refresh()
      httpAuth.refresh()
    },
    // Only focus, not a new selection: the person may already be typing.
    onNewTabLoaded: () => {
      if (!chromeUi.isDestroyed()) chromeUi.focus()
    },
    onAppLink: (contents, url, requester) => appLinks.request(url, requester, contents),
    onPreviewLink: (url, target, container) => {
      if (!settings.get().linkPreview || isApp) return false
      openPreview(url, target, container)
      return true
    },
    onPageRect: () => preview.place(),
    onResizing: (resizing) => {
      preview.setHidden(resizing)
      sidebarSites.setHidden(resizing, 'resizing')
    },
    onSplit: () => core.onboarding.mark('split'),
    keepSplitPairs: () => settings.get().splitPairs,
    // Kept by site, so docs beside an app come back the same however the pages change; not in private windows.
    pairRatio: (left, right) => {
      const [a, b] = [siteOf(left), siteOf(right)]
      const saved = kv.get(SPLIT_PAIRS_KEY)
      return a && b && saved && typeof saved === 'object' ? pairSplitRatio(saved as Record<string, number>, a, b) : undefined
    },
    onPairRatio: (left, right, ratio) => {
      const [a, b] = [siteOf(left), siteOf(right)]
      if (!a || !b || isPrivate) return
      const saved = kv.get(SPLIT_PAIRS_KEY)
      kv.set(SPLIT_PAIRS_KEY, withPairSplitRatio(saved && typeof saved === 'object' ? (saved as Record<string, number>) : {}, a, b, ratio))
    },
    siteWorkspace: (url) => settings.get().siteWorkspaces[siteOf(url) ?? ''] ?? null,
    onActivate: (tab) => {
      // A preview belongs to the page it was opened from.
      preview.close()
      const contents = tabs.contentsFor(tab.id)
      appLinks.activeChanged()
      publishSiteColour()
      if (contents) extensions.selectTab(contents)
      if (isNewTabUrl(tab.url)) focusOmnibox()
      else tabs.focusActive()
      permissionService.refresh()
      httpAuth.refresh()
    },
    // Pages can still report in during shutdown, after the database has closed.
    onVisit: (url) => {
      if (!window.isDestroyed() && !isPrivate) {
        history.recordVisit(url)
        core.readingList?.markVisited(url)
        core.snoozed?.visited(url)
      }
    },
    onPageLoaded: (contents) => void privacy.applyCosmetics(contents),
    onDomReady: (contents) => {
      // A page can finish loading while scTerra quits, after the database has closed.
      // Every page, as a site can be darkened from the padlock with Force dark pages off; the rest is cheap.
      void darkenPage(contents, () => siteDarkened(settings.get().siteDark, contents.getURL(), forceDark)).catch(() => undefined)
      void applySiteTweaks(contents, settings.get()).catch(() => undefined)
      void core.highlights?.paint(contents).catch(() => undefined)
      if (rejectsBanners(contents.getURL())) rejectCookieBanner(contents)
      if (settings.get().jsonViewer) void showJsonViewer(contents)
    },
    onTitle: (url, title) => {
      if (!window.isDestroyed() && !isPrivate) history.updateTitle(url, title)
    },
    // Only sites already bookmarked, so this keeps no record of browsing.
    onFavicon: (contents, pageUrl, iconUrl) => {
      if (!isPrivate && !window.isDestroyed() && core.needsIcon(pageUrl)) void fetchIcon(contents.session, iconUrl).then((icon) => core.storeIcon(pageUrl, icon))
    },
    onFound: (result) => send('find:result', result),
    onFullscreen: (fullscreen) => {
      // A video leaving full screen puts the window back as it was, which may itself have been full screen (F11).
      if (fullscreen) fullBeforeVideo = window.isFullScreen()
      if (fullscreen || !fullBeforeVideo) window.setFullScreen(fullscreen)
      sidebarSites.setHidden(fullscreen, 'fullscreen')
      if (fullscreen) preview.close()
      extensions.setPanelHidden(fullscreen, window)
    },
    newTabPage: (target): string | null => extensions.newTabPage(target),
    engine: () => engineById(settings.get().searchEngine),
    keywords: () => settings.get().searchKeywords,
    autoPictureInPicture: () => settings.get().autoPictureInPicture,
    tabPreviews: () => settings.get().tabPreviews,
    errorUrl: (url, reason) => errorPageUrl(url, reason, privacy.upgradedFrom(url)),
    prepareSession: (target) => core.prepareSession(target),
    onLogin: (contents, details, info, respond) => httpAuth.ask(contents, details, info, respond),
    // Pages can still report in during shutdown, after the database has closed.
    zoomFor: (url) => (window.isDestroyed() ? 1 : ((kv.get(ZOOM_KEY) as Record<string, number> | undefined)?.[zoomSite(url)] ?? settings.get().defaultZoom / 100)),
    onZoom: (url, factor) => {
      if (window.isDestroyed()) return
      const { [zoomSite(url)]: _old, ...others } = (kv.get(ZOOM_KEY) as Record<string, number> | undefined) ?? {}
      // A site at the usual zoom needs nothing kept, so it follows the default if that changes.
      kv.set(ZOOM_KEY, Math.abs(factor - settings.get().defaultZoom / 100) < 0.001 ? others : { ...others, [zoomSite(url)]: factor })
    },
    fontSizes: () => ({ defaultFontSize: settings.get().fontSize, minimumFontSize: settings.get().minimumFontSize }),
    popupsAllowed: (url) => {
      const host = siteOf(url)
      return !!host && settings.get().popupsAllowed.some((allowed) => host === allowed || host.endsWith(`.${allowed}`))
    },
    popupsBlocked: (url) => siteBlocks(settings.get().siteContent, url, 'popups'),
    siteMuted: (url) => {
      const host = siteOf(url)
      return !!host && settings.get().mutedSites.some((muted) => host === muted || host.endsWith(`.${muted}`))
    },
    onWorkspaceChange: (next, previous) => {
      if (next.focus !== previous?.focus) settings.set({ focusMode: next.focus })
      // A workspace that wants the VPN turns it on, and leaving it turns off only what it turned on.
      if (isPrivate || vpn.state().connections.length === 0) return
      if (next.vpn && !vpn.summary().enabled) {
        vpnByWorkspace = true
        void vpn.turnOn().then(() => notify(`VPN on for ${next.name}`)).catch(() => notify(`Couldn't turn the VPN on for ${next.name}`))
      } else if (!next.vpn && previous?.vpn && vpnByWorkspace && vpn.summary().enabled) {
        vpnByWorkspace = false
        void vpn.setEnabled(false).then(() => notify('VPN off'))
      }
    }
  }, core.savedWorkspaces())

  const actions: BrowserActions = {
    tabs,
    appWindow: isApp,
    openWindow: (url, container) => void core.openWindow({ urls: url ? [url] : [], container }),
    installApp: () => void installApp(),
    openInBrowser: () => {
      const active = tabs.active
      if (!active) return
      const { tabs: other, window: target } = core.browser()
      other.create(effectiveUrl(active.url), { container: active.container })
      target.focus()
      if (isApp) window.close()
    },
    focusOmnibox,
    openFind: () => {
      chromeUi.focus()
      send('ui:open-find', null)
    },
    findText: (text, tabId) => {
      chromeUi.focus()
      send('ui:open-find', { text, tabId })
    },
    toggleBookmark: () => {
      const active = tabs.active
      if (!active || !/^(https?|file):/.test(effectiveUrl(active.url))) return
      bookmarks.toggle(effectiveUrl(active.url), active.title)
      publishBookmarks()
    },
    verticalTabs: () => settings.get().tabLayout === 'vertical',
    bookmarkAllTabs: () => {
      const open = tabs.snapshot().tabs.map((tab) => ({ url: effectiveUrl(tab.url), title: tab.title })).filter((tab) => /^https?:/i.test(tab.url))
      const pages = [...new Map(open.map((tab) => [tab.url, tab])).values()]
      if (pages.length === 0) return notify('No web pages are open to bookmark')
      const day = new Date().toLocaleDateString(undefined, { day: 'numeric', month: 'short' })
      const taken = new Set(bookmarks.groups().map((group) => group.name))
      let name = `Tabs, ${day}`
      for (let n = 2; taken.has(name); n++) name = `Tabs, ${day} (${n})`
      const before = new Set(bookmarks.list().map((bookmark) => bookmark.url))
      const added = bookmarks.importMany(pages.map((page) => ({ url: page.url, title: page.title || page.url })))
      if (added === 0) return notify('Every open page was already bookmarked')
      const folder = bookmarks.addGroup(name, null)
      for (const bookmark of bookmarks.list()) if (!before.has(bookmark.url) && pages.some((page) => page.url === bookmark.url)) bookmarks.setGroup(bookmark.id, folder)
      publishBookmarks()
      const already = pages.length - added
      notify(`Bookmarked ${added} ${added === 1 ? 'tab' : 'tabs'} in “${name}”${already ? `; ${already} already were` : ''}`)
    },
    toggleBookmarksBar: () => settings.set({ bookmarksBar: settings.get().bookmarksBar === 'always' ? 'bookmarks-page' : 'always' }),
    toggleFullscreen: () => window.setFullScreen(!window.isFullScreen()),
    openPage: (page, part) => tabs.openInternal(`sc://${page}${part ? `/#${part}` : ''}`),
    openCode: () => tabs.openInternal('sc://assistant/?mode=code'),
    openGithubInCode: () => void openGithubInCode(),
    downloadsPanel: (anchor, started) => {
      // A download starting in a window behind others doesn't throw a panel over what's in front.
      if (started && !window.isFocused()) return
      const x = Math.max(8, anchor.x + anchor.width - DOWNLOADS_POPUP.width)
      const items = latestDownloads()
      overlay.toggleDownloads({ items, previews: previewsFor(items), x, y: anchor.y + anchor.height + 6 }, started)
    },
    showQuietPermission: (requestId) => core.permissionService.unquiet(requestId),
    setWindowControls: (shown) => {
      if (controlsShown === shown) return
      controlsShown = shown
      syncTheme()
    },
    sendTargets: () => core.sync.devices(),
    sendTabTo: (id, device) => {
      const tab = tabs.snapshot().tabs.find((one) => one.id === id)
      const target = core.sync.devices().find((one) => one.id === device)
      if (!tab || !target) return
      core.sync.sendTab(device, effectiveUrl(tab.url), tab.title)
      notify(`Sent to ${target.name}. It opens there the next time it syncs.`)
    },
    studyMenu: (x, y) => {
      const study = core.study
      if (!study) return notify('Private windows keep no focus timer')
      const running = study.running()
      const prefs = study.prefs()
      Menu.buildFromTemplate([
        ...study.subjects().map((subject) => ({
          label: subject.name,
          type: 'radio' as const,
          checked: running?.subjectId === subject.id,
          click: () => study.start(subject.id)
        })),
        { type: 'separator' },
        { label: 'Stopwatch', type: 'radio', checked: prefs.mode === 'stopwatch', enabled: !running, click: () => study.setPrefs({ mode: 'stopwatch' }) },
        { label: `Countdown (${prefs.rounds} × ${prefs.focusMinutes} min)`, type: 'radio', checked: prefs.mode === 'countdown', enabled: !running, click: () => study.setPrefs({ mode: 'countdown' }) },
        { type: 'separator' },
        ...(running || study.onBreak() ? [{ label: 'Stop the timer', click: () => study.stop() }] : []),
        { label: 'Open the focus timer', click: () => tabs.openInternal('sc://focus') }
      ]).popup({ window, x: Math.round(x), y: Math.round(y) })
    },
    toggleStudy: () => {
      const study = core.study
      if (!study) return notify('Private windows keep no focus timer')
      if (study.running()) {
        study.stop()
        return notify('Focus timer stopped')
      }
      const subject = study.lastSubject()
      if (!subject) return tabs.openInternal('sc://focus')
      study.start(subject.id)
      notify(`Focus timer started: ${subject.name}`)
    },
    toggleAssistant: () => send('ui:assistant-toggle'),
    passwordMenu: () => openPasswordMenu(),
    readAloud: () => {
      const contents = tabs.active && tabs.contentsFor(tabs.active.id)
      if (!contents) return
      // The mark for the sentence being read; insertCSS isn't held back by the page's own rules.
      void contents.insertCSS(READ_ALOUD_CSS).catch(() => undefined)
      void contents.executeJavaScriptInIsolatedWorld(READ_ALOUD_WORLD, [{ code: READ_ALOUD }], true).then((result: unknown) => {
        if (result === 'no-voices') notify('No text-to-speech voices are installed on this computer')
      }, () => notify('This page can’t be read aloud'))
    },
    toggleReader: () => {
      const active = tabs.active
      if (!active) return
      if (isReaderUrl(active.url)) {
        tabs.exitReader(active.id)
        return
      }
      const contents = tabs.contentsFor(active.id)
      if (!contents || !/^https?:/i.test(active.url)) return
      void extractArticle(contents)
        .then((article) => {
          if (contents.isDestroyed()) return
          if (article) void contents.loadURL(storeArticle(article))
          else notify("Reader view can't find an article on this page")
        })
        .catch(() => notify("Reader view can't open this page"))
    },
    togglePalette: () => {
      overlay.togglePalette({ recent: paletteFavourites(readPaletteUsage()), skills: isPrivate ? [] : aiStore.skills().map(({ id, name }) => ({ id, name })), hidden: settings.get().vpnInstalled ? [] : VPN_PALETTE_IDS, keys: Object.fromEntries(Object.entries(PALETTE_SHORTCUTS).map(([command, shortcut]) => [command, shortcutKeysNow(shortcut)[0] ?? ''])) })
      core.onboarding.mark('palette')
    },
    searchTabs: () => overlay.toggleTabSearch(searchRowsEverywhere(), putAwayRows()),
    notify: (text) => notify(text),
    focusFor: (minutes) => {
      settings.set({ focusMode: true, focusUntil: Date.now() + minutes * 60_000 })
      notify(`Focus Mode is on for ${minutes} minutes`)
    },
    openAddress: (id, input) => {
      const address = input.trim()
      if (isTypedAppUrl(address)) {
        appLinks.request(address, null, null)
      } else if (isJavascriptUrl(address)) {
        // The person asked for this, so it's their page to change. Never on scTerra's own pages.
        const contents = tabs.contentsFor(id)
        if (contents && /^(https?|file):/i.test(contents.getURL())) void contents.executeJavaScript(javascriptUrlCode(address), true).catch(() => undefined)
        else notify("Scripts can't run on this page")
      } else {
        tabs.navigate(id, input)
      }
    },
    openAppLink: (url, requester, contents) => appLinks.request(url, requester, contents),
    openFile: () => {
      void dialog
        .showOpenDialog(window as BrowserWindow, {
          properties: ['openFile', 'multiSelections'],
          filters: [
            { name: 'Pages and documents', extensions: ['html', 'htm', 'xhtml', 'svg', 'pdf', 'txt', 'md', 'json', 'xml', 'png', 'jpg', 'jpeg', 'gif', 'webp', 'avif'] },
            { name: 'All files', extensions: ['*'] }
          ]
        })
        .then(({ canceled, filePaths }) => {
          if (canceled || window.isDestroyed()) return
          for (const path of filePaths) tabs.create(pathToFileURL(path).toString(), { afterId: tabs.active?.id })
        })
    },
    viewSource: () => {
      const active = tabs.active
      const url = active ? effectiveUrl(active.url) : ''
      if (active && /^(https?|file):/i.test(url)) tabs.create(`view-source:${url}`, { afterId: active.id, container: active.container })
    },
    searchWeb: (text) => {
      const address = engineById(settings.get().searchEngine).template.replace('%s', encodeURIComponent(text))
      tabs.create(address, { afterId: tabs.active?.id, container: tabs.active?.container })
    },
    spellCheck: {
      enabled: () => settings.get().spellCheck,
      toggle: () => settings.set({ spellCheck: !settings.get().spellCheck })
    },
    vpnInstalled: () => settings.get().vpnInstalled,
    performanceMode: {
      enabled: () => settings.get().performanceMode,
      toggle: () => {
        const performanceMode = !settings.get().performanceMode
        settings.set({ performanceMode })
        notify(performanceMode ? 'Performance Mode is on' : 'Performance Mode is off')
      }
    },
    organiseTabs: () => void runTask('Organising tabs…', async () => {
      const candidates = tabs
        .snapshot()
        .tabs.filter((tab) => /^https?:/.test(tab.url) && !aiStore.disabledHosts().includes(new URL(tab.url).host))
      if (candidates.length < 2) return 'Open a few more tabs first'
      const groups = parseTabGroups(await ai.complete(GROUP_TABS_PROMPT, groupTabsMessage(candidates)), candidates)
      if (groups.length === 0) return "Couldn't sort these tabs"
      tabs.applyGroups(groups)
      return `Sorted into ${groups.length} ${groups.length === 1 ? 'group' : 'groups'}`
    }),
    cleanupTabs: () => void cleanupTabs(),
    tidyTitles: () => void runTask('Tidying tab titles…', async () => {
      const candidates = tabs
        .snapshot()
        .tabs.filter((tab) => /^https?:/.test(tab.url) && tab.title.trim().length > 24 && !aiStore.disabledHosts().includes(new URL(tab.url).host))
        .slice(0, 80)
      if (candidates.length === 0) return 'These tab titles are short already'
      const titles = parseTidyTitles(await ai.complete(TIDY_TITLES_PROMPT, groupTabsMessage(candidates)), candidates)
      if (titles.size === 0) return "Couldn't shorten these titles"
      tabs.setShortTitles(titles)
      return `Tidied ${titles.size} ${titles.size === 1 ? 'title' : 'titles'}. Hover a tab for its full title`
    }),
    restoreTitles: () => tabs.setShortTitles(null),
    autofillRows: (contents) => {
      const { available, exists, unlocked } = passwords.state()
      if (!available || !exists || !/^https?:/i.test(contents.getURL())) return []
      if (!unlocked) return [{ label: 'Fill address or details…', click: () => actions.openPage('passwords') }]
      const identities = passwords.identities()
      const fill = (id: string) => {
        void fillDetails(contents, passwords.identity(id)).then((count) => notify(count > 0 ? `Filled ${count} ${count === 1 ? 'field' : 'fields'}` : 'No empty fields to fill here'))
      }
      if (identities.length === 0) return [{ label: 'Add an address to fill…', click: () => actions.openPage('passwords') }]
      return [{ label: 'Fill address or details', submenu: identities.map((identity) => ({ label: identityName(identity), click: () => fill(identity.id!) })) }]
    },
    translateLanguage: () => settings.get().translateTo,
    translatePage: (language) => {
      if (language) settings.set({ translateTo: language })
      const target = language ?? settings.get().translateTo
      const active = tabs.active
      const contents = active && tabs.contentsFor(active.id)
      if (!contents || !/^https?:/.test(active.url)) return
      const useAi = settings.get().translateEngine === 'ai'
      if (useAi && aiStore.disabledHosts().includes(new URL(active.url).host)) return notify('AI is off for this site')
      const toggle = () => (useAi ? togglePageTranslation(contents, ai, target) : togglePageGoogleTranslation(contents, target))
      void runTask('Translating…', async () => {
        let outcome = await toggle()
        // Asking for another language takes the page there, by way of the original.
        if (outcome === 'restored' && translatedInto.get(contents) !== target) outcome = await toggle()
        if (outcome === 'translated' || outcome === 'partly') translatedInto.set(contents, target)
        if (outcome === 'failed') return useAi ? "Couldn't translate this page" : "Google Translate didn't answer. Try again soon"
        return { restored: 'Showing the original', translated: 'Translated', partly: 'Translated the start of this page' }[outcome]
      })
    },
    rewrite: (contents, text, style) => {
      const url = contents.getURL()
      if (URL.canParse(url) && aiStore.disabledHosts().includes(new URL(url).host)) return notify('AI is off for this site')
      void runTask('Rewriting…', async () =>
        (await rewriteSelection(contents, ai, text, style)) ? 'Rewritten. Undo with Ctrl Z' : 'The selection changed, so nothing was replaced'
      )
    },
    screenshot: () => {
      const contents = tabs.active && tabs.contentsFor(tabs.active.id)
      if (contents) void takeScreenshot(contents).catch(() => notify("Couldn't save the screenshot"))
    },
    screenshotMarkup: () => {
      const active = tabs.active
      const contents = active && tabs.contentsFor(active.id)
      if (!active || !contents) return
      void capturePage(contents).then((image) => {
        if (!image) return notify("Couldn't take a screenshot")
        core.markupShot = { png: image.toPNG(), title: active.title || 'Screenshot' }
        tabs.create('sc://markup/', { afterId: active.id })
      })
    },
    askAssistant: (prompt) => send('ui:assistant-prompt', prompt),
    askAboutImage: (contents, src, x, y) => {
      const url = contents.getURL()
      if (URL.canParse(url) && aiStore.disabledHosts().includes(new URL(url).host)) return notify('AI is off for this site')
      void pictureAt(contents, src, x, y).then((image) => {
        if (!image) return notify("Couldn't read that image")
        send('ui:assistant-prompt', { text: '', selection: null, includePage: false, image })
      })
    },
    askAboutRegion: () => {
      const contents = tabs.active && tabs.contentsFor(tabs.active.id)
      const url = contents?.getURL() ?? ''
      if (!contents || !/^(https?|file):/i.test(url)) return notify('This works on web pages')
      if (URL.canParse(url) && aiStore.disabledHosts().includes(new URL(url).host)) return notify('AI is off for this site')
      void pictureOfRegion(contents).then((image) => image && send('ui:assistant-prompt', { text: '', selection: null, includePage: false, image }))
    },
    savePage: () => {
      const active = tabs.active
      const contents = active && tabs.contentsFor(active.id)
      if (!active || !contents || !/^(https?|file):/i.test(contents.getURL())) return notify('Only web pages can be saved')
      void savePageAs(contents, active.title, settings.get().downloadDir).then((saved) => saved && notify(`Saved ${saved}`))
    },
    clearBrowsingData: () => actions.openPage('settings', 'privacy/clear-data'),
    goHome: () => {
      const home = settings.get().homePage
      const active = tabs.active
      if (!active) return void tabs.create(home || undefined)
      tabs.navigate(active.id, home || NEW_TAB_URL)
    },
    recentTabOrder: () => settings.get().tabCycleOrder === 'recent',
    copyTabLinks: (ids) => {
      const links = tabs.linksOf(ids)
      if (links.length === 0) return notify('No links to copy')
      clipboard.writeText(linksMarkdown(links))
      notify(links.length === 1 ? 'Link copied' : `${links.length} links copied as a list`)
    },
    closeDuplicates: () => {
      const closed = tabs.closeDuplicates()
      if (closed === 0) return notify('No duplicate tabs')
      const text = closed === 1 ? 'Closed 1 duplicate tab' : `Closed ${closed} duplicate tabs`
      notify(text, settings.get().undoCloseToast ? { label: 'Reopen', run: () => tabs.reopenClosedMany(closed) } : undefined)
    },
    projectTargets: () => (isPrivate || isApp ? [] : core.projects.list().slice(0, 15).map(({ id, name }) => ({ id, name }))),
    addTabToProject: (id, projectId) => {
      const state = tabs.snapshot().tabs.find((tab) => tab.id === id)
      const contents = tabs.contentsFor(id)
      if (!state || !contents) return notify('Open the tab first, so its page can be read')
      void extractContext(contents)
        .then((page) => {
          const text = page?.text.trim()
          if (!text) return notify('This page has no text to add')
          const title = (state.title || 'Page').replace(/[\\/:*?"<>|]+/g, ' ').replace(/\s+/g, ' ').trim().slice(0, 80) || 'Page'
          const body = `# ${state.title || title}\n\n${effectiveUrl(state.url)}\n\n${text}`.slice(0, MAX_PROJECT_FILE_CHARS)
          const { project, skipped } = core.projects.addText(projectId, [{ name: `${title}.md`, content: body }])
          const quoted = `“${project.name.length > 28 ? `${project.name.slice(0, 27)}…` : project.name}”`
          notify(skipped.length > 0 ? `${quoted} is full: remove a file to add this one` : `Added to ${quoted}`, { label: 'Open', run: () => tabs.create(`sc://assistant/?project=${encodeURIComponent(projectId)}`) })
        })
        .catch(() => notify("This page couldn't be read"))
    },
    closedMany: (closed, remembered) => {
      if (closed === 0 || !settings.get().undoCloseToast) return
      const text = closed === 1 ? 'Closed 1 tab' : `Closed ${closed} tabs`
      notify(text, remembered > 0 ? { label: 'Reopen', run: () => tabs.reopenClosedMany(remembered) } : undefined)
    },
    siteMuted: (url) => {
      const host = siteOf(url)
      return !!host && settings.get().mutedSites.includes(host)
    },
    sendToCode: (task) => {
      ai.setPendingCode(task)
      tabs.create('sc://assistant/?mode=code')
    },
    closedWithMouse: (title) => {
      // A tab closed by its × or a middle click can come straight back, as with Ctrl Shift T.
      if (settings.get().undoCloseToast) notify(title ? `Closed “${title.length > 28 ? `${title.slice(0, 27)}…` : title}”` : 'Tab closed', { label: 'Reopen', run: () => tabs.reopenClosed() })
    },
    siteAwake: (url) => {
      const host = siteOf(url)
      return !!host && settings.get().awakeSites.includes(host)
    },
    toggleSiteAwake: (id) => {
      const state = tabs.snapshot().tabs.find((tab) => tab.id === id)
      const host = state && siteOf(state.url)
      if (!host) return notify('Only websites can be kept awake')
      const awake = settings.get().awakeSites
      const nowAwake = !awake.includes(host)
      settings.set({ awakeSites: nowAwake ? [...awake, host] : awake.filter((other) => other !== host) })
      notify(nowAwake ? `${host} stays awake in every tab` : `${host} can sleep again`)
    },
    toggleSiteMute: (id) => {
      const state = tabs.snapshot().tabs.find((tab) => tab.id === id)
      const host = state && siteOf(state.url)
      if (!host) return notify('Only websites can be muted this way')
      const muted = settings.get().mutedSites
      const nowMuted = !muted.includes(host)
      settings.set({ mutedSites: nowMuted ? [...muted, host] : muted.filter((other) => other !== host) })
      notify(nowMuted ? `${host} is muted in every tab` : `${host} can play sound again`)
    },
    otherWindows: () =>
      core.windows
        .filter((other) => other.kind === 'browser' && other.window !== window && !other.window.isDestroyed())
        .map((other) => ({ index: core.windows.indexOf(other), title: other.tabs.active?.title || 'New tab' })),
    moveTabToWindow: (id, target) => {
      const saved = tabs.detach(id)
      if (!saved) return
      if (target === 'new') return void core.openWindow({ restore: { tabs: [saved], activeIndex: 0 } })
      const other = core.windows[target]
      if (!other || other.window.isDestroyed()) return void core.openWindow({ restore: { tabs: [saved], activeIndex: 0 } })
      other.tabs.adopt(saved)
      other.window.focus()
    },
    defaultZoom: () => settings.get().defaultZoom / 100,
    notificationRows: () => {
      const list = core.notifications.all()
      core.notifications.markRead()
      const quiet = settings.get().notificationQuiet
      const goTo = (tabId: number | null, origin: string) => {
        for (const handle of core.windows) {
          if (tabId !== null && handle.tabs.snapshot().tabs.some((tab) => tab.id === tabId)) {
            handle.tabs.activate(tabId)
            return handle.window.focus()
          }
        }
        tabs.create(origin)
      }
      return [
        ...(list.length === 0 ? [{ label: 'No notifications from sites yet', enabled: false }] : list.slice(0, 15).map((one) => ({ label: notificationLabel(one), click: () => goTo(one.tabId, one.origin) }))),
        { type: 'separator' as const },
        { label: 'Show notifications', type: 'radio' as const, checked: quiet === 'never', click: () => settings.set({ notificationQuiet: 'never' }) },
        { label: 'Hold them during focus sessions', type: 'radio' as const, checked: quiet === 'focus', click: () => settings.set({ notificationQuiet: 'focus' }) },
        { label: 'Do not disturb: hold them all', type: 'radio' as const, checked: quiet === 'always', click: () => settings.set({ notificationQuiet: 'always' }) },
        { type: 'separator' as const },
        { label: 'Clear the list', enabled: list.length > 0, click: () => core.notifications.clear() },
        { label: 'Notification settings', click: () => actions.openPage('settings', 'sites') }
      ]
    },
    popupsMenu: (x, y) => {
      const active = tabs.active
      const blocked = active?.blockedPopups ?? []
      const host = active ? siteOf(active.url) : null
      if (!active || !host) return
      const shorten = (url: string) => (url.length > 70 ? `${url.slice(0, 69)}…` : url)
      Menu.buildFromTemplate([
        { label: `Pop-ups blocked on ${host}`, enabled: false },
        ...blocked.map((url) =>
          url === 'about:blank' ? { label: 'A pop-up with no address yet', enabled: false } : { label: `Open ${shorten(url)}`, click: () => tabs.openBlockedPopup(active.id, url) }
        ),
        { type: 'separator' },
        {
          label: `Always allow pop-ups from ${host}`,
          click: () => {
            settings.set({ popupsAllowed: [...settings.get().popupsAllowed.filter((other) => other !== host), host], siteContent: withSiteBlock(settings.get().siteContent, host, 'popups', false) })
            tabs.clearBlockedPopups(active.id)
            notify(`${host} can open pop-ups. Reload the page to let it try again`)
          }
        },
        { label: 'Pop-up settings', click: () => actions.openPage('settings', 'sites') }
      ]).popup({ window, x: Math.round(x), y: Math.round(y) })
    },
    mediaAction: (id, action) => {
      if (action === 'focus') return tabs.activate(id)
      void tabs.mediaAction(id, action).then((found) => {
        if (found === 0) notify(action === 'pip' ? 'No video to float on this page' : 'Nothing to play on this page')
      })
    },
    mediaMenu: (id, x, y) => {
      const state = tabs.snapshot().tabs.find((tab) => tab.id === id)
      if (!state) return
      const speed = state.mediaSpeed ?? 1
      Menu.buildFromTemplate([
        {
          label: 'Speed',
          submenu: MEDIA_SPEEDS.map((rate) => ({
            label: rate === 1 ? 'Normal' : `${rate}×`,
            type: 'radio' as const,
            checked: speed === rate,
            click: () => void tabs.setMediaSpeed(id, rate).then((found) => found === 0 && notify('Nothing playing on this page'))
          }))
        },
        { label: 'Picture in picture', click: () => actions.mediaAction(id, 'pip') },
        { label: state.muted ? 'Unmute tab' : 'Mute tab', click: () => tabs.setMuted(id, !state.muted) },
        { type: 'separator' },
        { label: 'Go to tab', click: () => tabs.activate(id) },
        { label: 'Close tab', click: () => tabs.close(id) },
        { type: 'separator' },
        { label: 'Hide until it plays again', click: () => tabs.dismissMedia(id) },
        { label: 'Turn off Now playing', click: () => settings.set({ mediaControls: false }) }
      ]).popup({ window, x: Math.round(x), y: Math.round(y) })
    },
    styleMenu: (x, y) => {
      const current = settings.get().replyStyle
      Menu.buildFromTemplate([
        { label: 'Reply style', enabled: false },
        ...REPLY_STYLES.map((style) => ({
          label: `${style.name}: ${style.description}`,
          type: 'radio' as const,
          checked: current === style.id,
          click: () => settings.set({ replyStyle: style.id })
        }))
      ]).popup({ window, x: Math.round(x), y: Math.round(y) })
    },
    quit: () => app.quit(),
    openPrivateWindow: () => openPrivateWindow(settings.get(), bookmarks.list()),
    installUpdate: () => updates.install(),
    extensionMenu: () => extensions.menu(),
    addToSidebar: () => addSidebarSite(),
    highlight: (contents, text) => {
      const store = core.highlights
      if (!store) return notify('Private windows keep no highlights')
      const url = contents.getURL()
      if (!/^(https?|file):/i.test(url)) return notify('Only web pages can be highlighted')
      try {
        store.add(url, contents.getTitle(), text)
        void store.paint(contents)
        notify('Highlighted. Find it in Highlights')
      } catch (error) {
        notify(error instanceof Error ? error.message : "Couldn't highlight that")
      }
    },
    addToReadingList: () => {
      const list = core.readingList
      const active = tabs.active
      const url = active ? effectiveUrl(active.url) : ''
      if (!list) return notify('Private windows keep no reading list')
      if (!active || !/^(https?|file):/i.test(url)) return notify('Only web pages can go on the reading list')
      const already = list.has(url)
      const item = list.add(url, active.title)
      notify(already ? 'Already on your reading list' : 'Added to your reading list')
      // How long it takes to read, from the words on the page, read in an isolated world.
      const contents = tabs.contentsFor(active.id)
      if (!already && contents)
        void extractContext(contents)
          .then((page) => page?.text.trim() && list.patch(item.id, { minutes: readingMinutes(page.text) }))
          .catch(() => undefined)
    },
    closeGroup: (name, keep) => {
      const mark = tabs.rememberedCount
      const saved = tabs.closeGroup(name)
      const remembered = tabs.rememberedCount - mark
      const quoted = `“${name.length > 28 ? `${name.slice(0, 27)}…` : name}”`
      if (!keep || isPrivate || isApp) {
        // Deleted for good, but the tabs are still among the recently closed for a moment.
        if (remembered > 0 && settings.get().undoCloseToast) notify(`Deleted ${quoted}`, { label: 'Reopen', run: () => tabs.reopenClosedMany(remembered) })
        return
      }
      const kept = core.closedGroups.add(name, saved)
      if (kept) {
        notify(`Closed ${quoted}`, {
          label: 'Reopen',
          run: () => {
            const group = core.closedGroups.take(kept.id)
            if (group) tabs.openGroup(group.name, group.tabs)
          }
        })
      }
    },
    closedGroups: () => (isPrivate ? [] : core.closedGroups.list()),
    reopenGroup: (id) => {
      const group = core.closedGroups.take(id)
      if (group) tabs.openGroup(group.name, group.tabs)
    },
    archiveTab: (id) => {
      if (isPrivate) return notify('Private windows keep no archive')
      const saved = tabs.archiveTab(id)
      if (!saved) return notify("This tab can't be archived")
      core.archive.add([saved], true)
      notify('Archived. Find it in Archived tabs')
    },
    tweakSiteHelp: () => {
      send('ui:assistant-prompt', { text: '', selection: null, includePage: true })
      notify('Type /tweak and what to change, like: /tweak hide the sidebar')
    },
    snoozeTab: (id, choice) => {
      const store = core.snoozed
      if (!store) return notify('Private windows keep no snoozed tabs')
      const wakeAt = snoozeUntil(choice, Date.now())
      if (wakeAt === null) return
      const saved = tabs.archiveTab(id)
      if (!saved) return notify("This tab can't be snoozed")
      const wakeHost = choice === 'site' ? snoozeHost(saved.url) : null
      try {
        store.add(saved, wakeAt, { wakeHost })
        notify(wakeHost ? `Snoozed until you next open ${wakeHost}. Find it in Archived tabs` : `Snoozed until ${new Date(wakeAt).toLocaleString(undefined, { weekday: 'short', hour: 'numeric', minute: '2-digit' })}. Find it in Archived tabs`)
      } catch (error) {
        tabs.create(saved.url, { container: saved.container ?? null })
        notify(error instanceof Error ? error.message : "Couldn't snooze this tab")
      }
    },
    snoozeGroup: (name, choice) => {
      const store = core.snoozed
      if (!store) return notify('Private windows keep no snoozed tabs')
      const wakeAt = snoozeUntil(choice, Date.now())
      if (wakeAt === null) return
      const members = tabs.snapshot().tabs.filter((tab) => tab.group === name && !tab.pinned && /^(https?|file):/i.test(tab.url))
      if (members.length === 0) return notify('Nothing in this group can be snoozed')
      if (members.length >= tabs.snapshot().tabs.length) tabs.create()
      let count = 0
      for (const tab of members) {
        const saved = tabs.archiveTab(tab.id)
        if (!saved) continue
        try {
          store.add(saved, wakeAt, { group: name })
          count++
        } catch {
          tabs.create(saved.url, { container: saved.container ?? null })
        }
      }
      notify(`Snoozed “${name}” (${count} ${count === 1 ? 'tab' : 'tabs'}) until ${new Date(wakeAt).toLocaleString(undefined, { weekday: 'short', hour: 'numeric', minute: '2-digit' })}`)
    },
    watchPage: (part) => {
      const watcher = core.watcher
      const contents = tabs.active && tabs.contentsFor(tabs.active.id)
      const url = contents?.getURL() ?? ''
      if (!watcher) return notify("Private windows don't watch pages")
      if (!contents || !/^https?:/i.test(url)) return notify('Only websites can be watched')
      const title = contents.getTitle()
      void (part ? pickElement(contents, 'watch') : Promise.resolve(null))
        .then(async (selector) => {
          if (part && !selector) return
          await watcher.add(url, title, selector)
          notify(selector ? 'Watching that part. You’ll be told when it changes' : 'Watching this page. You’ll be told when it changes')
        })
        .catch((error: Error) => notify(error.message))
    },
    previewLink: (url, contents) => {
      if (!/^https?:/i.test(url)) return
      const id = tabs.tabIdFor(contents)
      openPreview(url, contents.session, id === null ? null : (tabs.snapshot().tabs.find((tab) => tab.id === id)?.container ?? null))
    },
    hidePart: () => {
      const contents = tabs.active && tabs.contentsFor(tabs.active.id)
      const url = contents?.getURL() ?? ''
      const site = siteOf(url)
      if (!contents || !site) return notify('Parts can only be hidden on websites')
      void pickElement(contents).then((selector) => {
        if (!selector || contents.isDestroyed() || siteOf(contents.getURL()) !== site) return
        const { hiddenElements } = settings.get()
        const list = hiddenElements[site] ?? []
        if (list.length >= MAX_HIDDEN_PER_SITE) return notify(`A site can have ${MAX_HIDDEN_PER_SITE} hidden parts at most`)
        if (!list.includes(selector)) settings.set({ hiddenElements: { ...hiddenElements, [site]: [...list, selector] } })
        notify('Hidden on this site. Show it again from the page menu')
      })
    },
    hasHiddenParts: (url) => {
      const site = siteOf(url)
      return !!site && Object.keys(settings.get().hiddenElements).some((hidden) => belongsToSite(site, hidden))
    },
    showHiddenParts: () => {
      const site = siteOf(tabs.active ? effectiveUrl(tabs.active.url) : '')
      if (!site) return
      const hiddenElements = Object.fromEntries(Object.entries(settings.get().hiddenElements).filter(([hidden]) => !belongsToSite(site, hidden)))
      settings.set({ hiddenElements })
      notify('Hidden parts are showing again')
    },
    showQr: () => openSiteControls(tabs.page.x + 8, tabs.page.y + 8, true),
    linkHints: () => {
      const contents = tabs.active && tabs.contentsFor(tabs.active.id)
      if (!contents || !/^(https?|file):/i.test(contents.getURL())) return notify('Link hints work on web pages')
      void toggleLinkHints(contents).then((shown) => shown === 0 && notify('No links or buttons in view'))
    },
    forgetSite: () => {
      const site = siteOf(tabs.active ? effectiveUrl(tabs.active.url) : '')
      if (!site) return notify('Only websites can be forgotten')
      if (isPrivate) return notify('Private windows forget every site when they close')
      const always = settings.get().forgetOnClose.includes(site)
      void dialog
        .showMessageBox(window as BrowserWindow, {
          type: 'question',
          message: `Forget ${site}?`,
          detail: `This signs you out of ${site} and clears its cookies, saved site data, history and permissions, including its subdomains. Bookmarks and saved passwords stay.`,
          buttons: ['Forget', 'Cancel'],
          defaultId: 1,
          cancelId: 1,
          checkboxLabel: 'Also forget it every time scTerra closes',
          checkboxChecked: always
        })
        .then(async ({ response, checkboxChecked }) => {
          if (response !== 0) return
          const others = settings.get().forgetOnClose.filter((host) => host !== site)
          if (checkboxChecked !== always) settings.set({ forgetOnClose: checkboxChecked ? [...others, site].sort() : others })
          await core.forgetSite(site)
          notify(`${site} is forgotten`)
        })
        .catch(() => notify(`Couldn't forget ${site}`))
    }
  }
  // Hidden parts and site CSS apply to open pages as soon as they change.
  let lastTweaks = JSON.stringify([settings.get().hiddenElements, settings.get().siteCss])
  const stopTweaks = settings.subscribe((next) => {
    const tweaks = JSON.stringify([next.hiddenElements, next.siteCss])
    if (tweaks === lastTweaks) return
    lastTweaks = tweaks
    for (const contents of tabs.allContents()) void applySiteTweaks(contents, next)
  })
  const stopSidebarPrune = settings.subscribe((next) => sidebarSites.prune(next.sidebarSites.map((site) => site.url)))
  // A site muted or unmuted everywhere: open tabs of it follow at once.
  let lastMuted = settings.get().mutedSites
  const stopSiteMutes = settings.subscribe((next) => {
    if (next.mutedSites === lastMuted) return
    lastMuted = next.mutedSites
    tabs.refreshSiteMutes()
  })
  const coderHome = join(app.getPath('userData'), 'terra-code')
  const coderTrust = new KvCoderTrust(kv)
  const coderMcp = new CoderMcp(kv, coderTrust, (url) => void tabs.create(url, { afterId: tabs.active?.id }), () => pluginServers(coderHome))
  const coderGithub = new CoderGithub({
    kv,
    access: () => settings.get().coderGithub,
    seal: async (text) => {
      if (!(await safeStorage.isAsyncEncryptionAvailable())) throw new Error("This system can't store the token securely yet.")
      return (await safeStorage.encryptStringAsync(text)).toString('base64')
    },
    unseal: async (sealed) => (await safeStorage.decryptStringAsync(Buffer.from(sealed, 'base64'))).result
  })
  const coderBrowserHost = coderBrowser({
    // Beside the person's tab, without taking its place.
    create: (url) => tabs.create(url, { activate: false, afterId: tabs.active?.id }),
    contentsFor: (id) => tabs.contentsFor(id),
    tabs: () => tabs.snapshot().tabs,
    isSiteOff: (url) => URL.canParse(url) && aiStore.disabledHosts().includes(new URL(url).host)
  })
  const ai = new AiService(
    aiStore,
    (id) => core.contentsFor(id),
    (contents) => core.tabIdFor(contents),
    {
      dir: coderHome,
      keep: () => settings.get().saveChats,
      trust: coderTrust,
      sandbox: () => settings.get().coderSandbox,
      autoCompact: () => settings.get().coderAutoCompact,
      autoCheck: () => settings.get().coderAutoCheck,
      autoFormat: () => settings.get().coderFormat,
      showReasoning: () => settings.get().coderShowReasoning,
      agentModel: () => settings.get().coderAgentModel,
      mcp: coderMcp,
      browser: coderBrowserHost,
      github: coderGithub,
      folder: () => settings.get().coderFolder,
      budget: () => settings.get().coderBudget,
      style: () => settings.get().coderStyle,
      lspProblems: () => settings.get().coderLspProblems,
      notify: (text) => {
        if (Notification.isSupported()) new Notification({ title: 'Terra Code', body: text.slice(0, 200) }).show()
      },
      extraDirs: (folder) => extraDirsFor(kv, folder),
      // Pages on sites the person keeps away from AI aren't listed.
      history: (words, days) => history.searchTerms(words, days > 0 ? Date.now() - days * 86_400_000 : null, null, 40).filter((entry) => !(URL.canParse(entry.url) && aiStore.disabledHosts().includes(new URL(entry.url).host))).slice(0, 25),
      historyAllowed: () => settings.get().assistantHistory && !isPrivate,
      agentPlanFirst: () => settings.get().agentPlanFirst
    },
    () => (settings.get().aiMemory ? (settings.get().memorySuggestions ? 'suggest' : true) : false),
    () => settings.get().replyStyle
  )
  const cloudRunner = async () => {
    const file = join(app.getAppPath(), 'out/cloud/runner.mjs')
    return readFile(file, 'utf8').catch(() => {
      throw new Error('The cloud runner isn’t built. Run node scripts/build-cloud-runner.mjs in apps/desktop.')
    })
  }
  const coderServer = new CoderServer({ runner: cloudRunner })
  const coderCloud = new CoderCloud({
    github: coderGithub,
    kv,
    model: (ref, where) => ai.cloudModel(ref, where),
    runner: cloudRunner,
    server: coderServer,
    serverSettings: () => ({ host: settings.get().coderServer, push: settings.get().coderServerPush, sandbox: settings.get().coderSandbox })
  })

  /** The newest downloads, for the panel under the toolbar's button. */
  const latestDownloads = () => [...core.downloads.list()].sort((a, b) => b.startedAt - a.startedAt).slice(0, DOWNLOADS_POPUP.maxRows)
  /**
   * Small pictures for finished downloads: the image itself, scaled down, or the system's icon for
   * the kind of file. Made once per file and kept; the panel is told again once a new one is ready.
   */
  const downloadPreviews = new Map<string, string | null>()
  const previewsFor = (items: DownloadInfo[]): Record<string, string> => {
    const ready: Record<string, string> = {}
    for (const item of items) {
      if (item.state !== 'completed') continue
      const key = `${item.id}:${item.path}`
      const known = downloadPreviews.get(key)
      if (known) ready[item.id] = known
      if (known !== undefined) continue
      downloadPreviews.set(key, null)
      void (async () => {
        if (!existsSync(item.path)) return null
        if (isPictureFile(item.path) && statSync(item.path).size <= 15_000_000) {
          const picture = nativeImage.createFromPath(item.path)
          if (!picture.isEmpty()) return picture.resize({ height: 64, quality: 'good' }).toDataURL()
        }
        const icon = await app.getFileIcon(item.path, { size: 'normal' })
        return icon.isEmpty() ? null : icon.toDataURL()
      })()
        .catch(() => null)
        .then((made) => {
          if (!made) return
          downloadPreviews.set(key, made)
          if (!window.isDestroyed() && overlay.downloadsOpen) {
            const latest = latestDownloads()
            overlay.updateDownloads(latest, previewsFor(latest))
          }
        })
    }
    return ready
  }
  // The panel follows its downloads at most a few times a second, which is plenty for a progress bar.
  let downloadsRefresh: ReturnType<typeof setTimeout> | null = null
  const refreshDownloads = () => {
    if (!overlay.downloadsOpen || downloadsRefresh) return
    downloadsRefresh = setTimeout(() => {
      downloadsRefresh = null
      if (!window.isDestroyed()) {
        const latest = latestDownloads()
        overlay.updateDownloads(latest, previewsFor(latest))
      }
    }, 300)
  }
  // A quiet request is a crossed bell in the address bar; the popup waits until it's pressed.
  const showPermission = (prompt: PermissionPrompt | null) => {
    overlay.setPermission(prompt && !prompt.quiet ? { prompt, x: tabs.page.x, y: tabs.page.y } : null)
    send('permissions:quiet', prompt?.quiet ? { requestId: prompt.requestId, origin: prompt.origin } : null)
  }
  const showAuth = (prompt: AuthPrompt | null) => {
    const { x, y, width } = tabs.page
    overlay.setAuth(prompt && { ...prompt, x: x + Math.max(0, (width - AUTH_POPUP.width) / 2), y: y + 48 })
  }
  const httpAuth = new HttpAuthService({
    tabIdFor: (contents) => tabs.tabIdFor(contents),
    activeTabId: () => tabs.active?.id ?? null,
    onPromptChanged: showAuth
  })
  const overlay = new Overlay(
    window,
    (index) => send('omnibox:pick', index),
    (requestId, allow) => permissionService.decide(requestId, allow),
    {
      onPaletteRun: (id) => {
        if (id.startsWith(AI_COMMAND)) return runTabCommand(id.slice(AI_COMMAND.length))
        if (id.startsWith(ASK_COMMAND)) return actions.askAssistant({ text: id.slice(ASK_COMMAND.length), selection: null, includePage: false })
        if (id.startsWith(SKILL_COMMAND)) {
          const skill = aiStore.skills().find((candidate) => candidate.id === id.slice(SKILL_COMMAND.length))
          return skill ? send('ui:assistant-prompt', { text: skill.prompt, selection: null, includePage: true }) : undefined
        }
        if (!isPrivate) kv.set(PALETTE_USAGE_KEY, recordPaletteUse(readPaletteUsage(), id))
        const patch = settingCommandPatch(id, settings.get())
        if (!patch) return paletteActions[id]?.()
        // What it was, so the note can put it back.
        const before = Object.fromEntries(Object.keys(patch).map((key) => [key, settings.get()[key as keyof Settings]]))
        settings.set(patch)
        notify(`${SETTING_COMMANDS.find((command) => command.id === id)!.label.replace(/^(\w)/, (c) => c.toUpperCase())}`, { label: 'Undo', run: () => settings.set(before) })
      },
      onPaletteClose: () => tabs.focusActive(),
      onAppLinkAnswer: (choice) => appLinks.answer(choice),
      onExtensionsAction: (action, id, x, y) => extensions.listAction(action, id, x, y, window),
      onTabSearchPick: (id, find) => {
        const owner = ownerOf(id)
        owner.tabs.reveal(id)
        if (owner.tabs !== tabs) owner.window.focus()
        // A match inside the page: its find bar opens on the words.
        if (find) ('actions' in owner ? owner.actions : actions).findText(find, id)
      },
      onTabSearchText: (query) => {
        const handles = [{ tabs }, ...core.windows.filter((handle) => handle.kind === 'browser' && handle.tabs !== tabs)]
        return tabTextMatches(
          query,
          handles.flatMap((handle) => handle.tabs.searchRows().map((row) => ({ id: row.id, url: row.url, contents: handle.tabs.contentsFor(row.id) })))
        )
      },
      onTabSearchRemove: (id) => ownerOf(id).tabs.close(id),
      onTabSearchReopen: (key) => {
        const [kind, id] = [key.slice(0, key.indexOf(':')), key.slice(key.indexOf(':') + 1)]
        if (kind === 'closed') return tabs.reopenClosed(Number(id))
        const found = kind === 'archived' ? core.archive.take(id) : core.snoozed?.take(id)
        if (found && /^(https?|file):/i.test(found.url)) tabs.create(found.url, { container: found.container })
      },
      accent: () => settings.get().accent,
      performance: () => settings.get().performanceMode,
      onBookmarkSave: ({ id, title, url, groupId }) => {
        if (!URL.canParse(url) || !/^(https?|file|javascript):/i.test(url)) return 'Enter a full web address.'
        try {
          bookmarks.edit(id, title, url)
        } catch {
          return 'Another bookmark already has this address.'
        }
        if (bookmarks.list().find((b) => b.id === id)?.groupId !== groupId) bookmarks.setGroup(id, groupId)
        publishBookmarks()
        return null
      },
      onBookmarkRemove: (id) => {
        bookmarks.remove(id)
        publishBookmarks()
      },
      onBookmarkClose: () => tabs.focusActive(),
      onAnswerAction: (action) => send('omnibox:answer-action', action),
      onAnswerLink: (href) => {
        if (/^https?:/i.test(href)) tabs.create(href, { afterId: tabs.active?.id })
      },
      onAuth: (requestId, login) => httpAuth.answer(requestId, login),
      onPasswordAnswer: (choice) => answerPassword(choice),
      onPasswordSuggest: (choice) => answerSuggest(choice),
      onCleanup: (ids) => {
        if (!ids || ids.length === 0) return
        ids.forEach((id) => tabs.close(id))
        notify(`Closed ${ids.length} ${ids.length === 1 ? 'tab' : 'tabs'}. Ctrl Shift T brings them back`)
      },
      onWorkspaceSave: saveWorkspace,
      onSiteAction: (action) => siteAction(action),
      onDownloadsAction: (id, action) => {
        if (action === 'copy-image') {
          const info = core.downloads.list().find((download) => download.id === id)
          const picture = info?.state === 'completed' && isPictureFile(info.path) && existsSync(info.path) ? nativeImage.createFromPath(info.path) : null
          if (!picture || picture.isEmpty()) return notify("That picture can't be copied")
          // As the screenshot does: a PNG on the system clipboard, with a limit in case it's busy.
          void Promise.race([
            clipboard.write([new ClipboardItem({ 'image/png': new Blob([new Uint8Array(picture.toPNG())], { type: 'image/png' }) })]).then(() => true, () => false),
            new Promise<boolean>((resolve) => setTimeout(() => resolve(false), CLIPBOARD_WAIT_MS))
          ]).then((copied) => notify(copied ? 'Picture copied' : "The picture couldn't be copied"))
          return
        }
        core.downloads.act(id, action)
        const latest = latestDownloads()
        overlay.updateDownloads(latest, previewsFor(latest))
      },
      onDownloadsAll: () => tabs.openInternal('sc://downloads'),
      onDownloadsDrag: (id) => {
        const info = core.downloads.list().find((download) => download.id === id)
        if (!info || info.state !== 'completed' || !existsSync(info.path)) return
        void app.getFileIcon(info.path, { size: 'normal' }).catch(() => null).then((icon) => {
          if (!overlay.view.webContents.isDestroyed()) overlay.view.webContents.startDrag({ file: info.path, icon: icon && !icon.isEmpty() ? icon : nativeImage.createFromPath(iconPath) })
        })
      },
      onDownloadsClear: () => {
        core.downloads.clearFinished()
        const latest = latestDownloads()
        overlay.updateDownloads(latest, previewsFor(latest))
      },
      onWorkspaceRemove: (id) => {
        core.removeWorkspace(id)
      },
      onPopupClosed: () => tabs.focusActive(),
      onTooltipCleared: () => send('overlay:clear-tooltip'),
      onPreviewAction: (action) => (action === 'close' ? preview.close() : action === 'summarise' ? summarisePreview() : preview.promote(action))
    }
  )
  let previewContainer: string | null = null
  const preview = new LinkPreview({
    window,
    page: () => tabs.page,
    show: (state, view) => overlay.setLinkPreview(state, view),
    prepare: (contents) => {
      attachShortcuts(contents, actions)
      attachPageMenu(contents, actions, window, (page, params) => extensions.menuItems(page, params))
    },
    openTab: (url, how) => {
      const id = tabs.create(url, { activate: how !== 'background', afterId: tabs.active?.id, container: previewContainer })
      if (how === 'split') tabs.startSplit(id)
    },
    watch: (contents, onBlocked) => core.watchPage(contents, onBlocked)
  })
  const sidebarSites = new SidebarSites({
    window,
    prepare: (contents) => {
      attachShortcuts(contents, actions)
      attachPageMenu(contents, actions, window, (page, params) => extensions.menuItems(page, params))
    },
    onState: (state) => send('sidebar-sites:changed', state),
    raiseOverlay: () => overlay.raise(),
    openTab: (url) => tabs.create(url, { afterId: tabs.active?.id }),
    watch: (contents, onBlocked) => core.watchPage(contents, onBlocked)
  })
  const addSidebarSite = () => {
    const active = tabs.active
    const url = active ? effectiveUrl(active.url) : ''
    if (!active || !/^https?:\/\//i.test(url)) return notify('Only websites can go in the sidebar')
    const { sidebarSites: sites } = settings.get()
    if (sites.some((site) => site.url === url)) return sidebarSites.open(url)
    if (sites.length >= MAX_SIDEBAR_SITES) return notify(`The sidebar holds ${MAX_SIDEBAR_SITES} sites at most`)
    settings.set({ sidebarSites: [...sites, { url, title: (active.title || new URL(url).host).slice(0, 200) }] })
    // The rail has to be drawn before the panel has room to open in.
    setTimeout(() => sidebarSites.open(url), 50)
  }
  const sidebarSiteMenu = (url: string, x: number, y: number) => {
    const sites = settings.get().sidebarSites
    const index = sites.findIndex((site) => site.url === url)
    if (index < 0) return
    const move = (offset: number) => {
      const next = [...sites]
      const [site] = next.splice(index, 1)
      next.splice(Math.max(0, Math.min(next.length, index + offset)), 0, site!)
      settings.set({ sidebarSites: next })
    }
    Menu.buildFromTemplate([
      { label: 'Open as tab', click: () => tabs.create(url, { afterId: tabs.active?.id }) },
      { label: 'Reload', click: () => (sidebarSites.state()?.home === url ? sidebarSites.act('reload') : sidebarSites.open(url)) },
      { type: 'separator' },
      { label: 'Move up', enabled: index > 0, click: () => move(-1) },
      { label: 'Move down', enabled: index < sites.length - 1, click: () => move(1) },
      { type: 'separator' },
      { label: 'Remove from sidebar', click: () => settings.set({ sidebarSites: sites.filter((site) => site.url !== url) }) }
    ]).popup({ window, x: Math.round(x), y: Math.round(y) })
  }
  const openPreview = (url: string, target: Electron.Session, container: string | null) => {
    previewContainer = container
    preview.open(url, target)
  }
  const onActive = (action: (id: number) => void) => () => {
    if (tabs.active) action(tabs.active.id)
  }
  const installApp = async () => {
    const active = tabs.active
    const contents = active && tabs.contentsFor(active.id)
    const url = active ? effectiveUrl(active.url) : ''
    if (!active || !contents || !/^https?:/i.test(url)) return notify('Only web pages can be installed')
    if (isPrivate) return notify("Private windows can't install apps")
    const name = (active.title || new URL(url).host).trim()
    const { response } = await dialog.showMessageBox(window, {
      type: 'question',
      message: `Install ${name}?`,
      detail: `${url}\n\nIt gets its own window and a shortcut in your apps menu, and uses the same sign-ins as your tabs.`,
      buttons: ['Install', 'Cancel'],
      defaultId: 0,
      cancelId: 1
    })
    if (response !== 0) return
    const icon = active.faviconUrl ? await fetchIcon(contents.session, active.faviconUrl).catch(() => null) : null
    try {
      core.webApps.install(name, url, icon)
      notify(`Installed ${name}`)
    } catch {
      notify("Couldn't install this app")
    }
  }
  function saveWorkspace({ id, name, focus, schedule, vpn: wantsVpn }: WorkspaceEdit) {
    const title = name.trim().slice(0, 40)
    if (!title) return
    if (id) {
      core.storeWorkspaces(tabs.workspaceList().map((workspace) => (workspace.id === id ? { ...workspace, name: title, focus, schedule, vpn: wantsVpn } : workspace)))
      if (id === tabs.workspace.id && wantsVpn && !isPrivate && vpn.state().connections.length > 0 && !vpn.summary().enabled) {
        vpnByWorkspace = true
        void vpn.turnOn().catch(() => undefined)
      }
      if (id === tabs.workspace.id && focus !== settings.get().focusMode) settings.set({ focusMode: focus })
      return
    }
    const created = { id: crypto.randomUUID(), name: title, focus, schedule, vpn: wantsVpn }
    core.storeWorkspaces([...tabs.workspaceList(), created])
    tabs.switchWorkspace(created.id)
  }
  const editWorkspace = (id: string | null, x: number, y: number) => {
    const workspace = tabs.workspaceList().find((w) => w.id === id)
    const { width, height } = window.getContentBounds()
    overlay.openWorkspaceEditor({
      id: workspace?.id ?? null,
      name: workspace?.name ?? '',
      focus: workspace?.focus ?? false,
      schedule: workspace?.schedule ?? null,
      vpn: workspace?.vpn ?? false,
      vpnAvailable: !isPrivate && vpn.summary().available,
      vpnInstalled: vpn.installed(),
      canRemove: !!workspace && workspace.id !== DEFAULT_WORKSPACE.id,
      x: Math.round(Math.max(8, Math.min(width - WORKSPACE_POPUP.width - 8, x))),
      y: Math.round(Math.max(8, Math.min(height - WORKSPACE_POPUP.height - 8, y)))
    })
  }
  /** What the padlock's panel shows for the open tab, or null when it isn't a website. */
  const siteControls = (): Omit<SiteControlsState, 'x' | 'y'> | null => {
    const active = tabs.active
    const url = active ? effectiveUrl(active.url) : ''
    const site = siteOf(url)
    if (!active || !site || !/^https?:/i.test(url)) return null
    const { host, origin } = new URL(url)
    const current = settings.get()
    return {
      site,
      host,
      secure: url.startsWith('https:'),
      certificate: url.startsWith('https:') ? certificateOf(host) : null,
      tracking: current.trackingProtection === 'off' ? null : !privacy.isOff(host),
      blocked: active.blockedCount,
      blockedHosts: tabs.blockedHostsOf(active.id).slice(0, SITE_POPUP.maxBlockedRows),
      blockedOpen: siteBlockedOpen && active.blockedCount > 0,
      font: siteFontOf(current.siteCss[site] ?? ''),
      ai: !aiStore.disabledHosts().includes(host),
      forgetOnClose: current.forgetOnClose.includes(site),
      forgetOnTabsClose: current.forgetOnTabsClose.includes(site),
      zoom: active.zoomPercent,
      url,
      qrOpen: siteQrOpen,
      workspaces: tabs.workspaceList().length > 1 ? tabs.workspaceList().map(({ id, name }) => ({ id, name })) : [],
      workspace: current.siteWorkspaces[site] ?? null,
      content: [
        ...SITE_CONTENT_BLOCKS.map(({ id, label, blocked, allowed }) => {
          const locked = id === 'drm' && !current.protectedContent
          const isBlocked = locked || siteBlocks(current.siteContent, url, id)
          return { id, label, blocked: isBlocked, locked, hint: locked ? 'Off everywhere, in Settings' : isBlocked ? blocked : allowed }
        }),
        // Autoplay can go either way from Settings' switch, so it's a choice of the site's own rather than a block.
        ...[autoplayBlocked(current.siteAutoplay, url, current.blockAutoplay)].map((held) => ({ id: 'autoplay' as const, label: 'Autoplay', blocked: held, locked: false, hint: held ? 'Sound and video wait for a press' : 'Can play by itself' })),
        // A choice too, not a block: a site that's dark already is better left alone.
        ...[siteDarkened(current.siteDark, url, forceDark)].map((darkened) => ({ id: 'dark' as const, label: 'Dark page', blocked: !darkened, locked: false, hint: darkened ? 'Darkened when it has no dark theme' : 'In its own colours' }))
      ],
      contentOpen: siteContentOpen,
      permissions: core.services.permissions
        .list()
        .filter((decision) => decision.origin === origin)
        .map(({ permission, allowed }) => ({
          permission,
          allowed,
          label: permission.startsWith('app:') ? `Open ${permission.slice(4)}: links` : (PERMISSION_LABELS[permission as SitePermission] ?? permission).replace(/^\w/, (c) => c.toUpperCase())
        }))
    }
  }
  const openSiteControls = (x: number, y: number, qr = false) => {
    siteQrOpen = qr
    const state = siteControls()
    if (!state) return
    const { width, height } = window.getContentBounds()
    overlay.openSiteControls({
      ...state,
      x: Math.round(Math.max(8, Math.min(width - SITE_POPUP.width - 8, x))),
      y: Math.round(Math.max(8, Math.min(height - siteControlsHeight(state) - 8, y)))
    })
    // What the site keeps, counted once the panel is up, so it opens at once.
    const contents = tabs.active ? tabs.contentsFor(tabs.active.id) : undefined
    if (contents && !contents.isDestroyed())
      void contents.session.cookies
        .get({ domain: state.site })
        .then((cookies: Electron.Cookie[]) => {
          const now = siteControls()
          if (now && now.site === state.site) overlay.updateSiteControls({ ...now, cookies: cookies.length })
        })
        .catch(() => undefined)
  }
  /**
   * Summarise in a link preview: the previewed page's text goes to the side assistant with a request
   * for a short summary, so a link can be judged without opening it as a tab.
   */
  const summarisePreview = () => {
    const contents = preview.contents()
    const url = contents?.getURL() ?? ''
    if (!contents || !/^https?:/i.test(url)) return
    if (URL.canParse(url) && aiStore.disabledHosts().includes(new URL(url).host)) return notify('AI is off for this site')
    void extractContext(contents)
      .then((page) => {
        if (!page?.text.trim()) return notify('There’s no text on that page to summarise')
        actions.askAssistant({ text: `Summarise the page I’m previewing, ${page.title ? `“${page.title}” ` : ''}(${url}), in three or four sentences, so I can decide whether to open it. Say what kind of page it is and anything to watch for.`, selection: page.text.slice(0, 24_000), includePage: false })
      })
      .catch(() => notify('That page couldn’t be read'))
  }
  let siteBlockedOpen = false
  let siteQrOpen = false
  let siteContentOpen = false
  const siteAction = (action: SiteAction) => {
    const state = siteControls()
    const active = tabs.active
    if (!state || !active) return overlay.closeSiteControls()
    const reload = () => tabs.reload(active.id)
    if (action === 'tracking') {
      privacy.toggleSite(state.host)
      reload()
    } else if (action === 'ai') aiStore.setSiteDisabled(state.host, state.ai)
    else if (action === 'forget-on-close') {
      const others = settings.get().forgetOnClose.filter((site) => site !== state.site)
      settings.set({ forgetOnClose: state.forgetOnClose ? others : [...others, state.site].sort() })
    } else if (action.startsWith('forget:')) {
      // One of the three: kept, forgotten as scTerra closes, or as its last tab closes.
      const mode = action.slice('forget:'.length)
      const { forgetOnClose, forgetOnTabsClose } = settings.get()
      const without = (list: string[]) => list.filter((site) => site !== state.site)
      settings.set({
        forgetOnClose: mode === 'quit' ? [...without(forgetOnClose), state.site].sort() : without(forgetOnClose),
        forgetOnTabsClose: mode === 'tabs' ? [...without(forgetOnTabsClose), state.site].sort() : without(forgetOnTabsClose)
      })
    } else if (action === 'zoom-in' || action === 'zoom-out') tabs.zoomBy(active.id, action === 'zoom-in' ? 1 : -1)
    else if (action === 'zoom-reset') tabs.setZoom(active.id, 1)
    else if (action === 'blocked-toggle') siteBlockedOpen = !siteBlockedOpen
    else if (action === 'content-toggle') {
      siteContentOpen = !siteContentOpen
      const bounds = overlay.siteControlsAt()
      if (bounds) return openSiteControls(bounds.x, bounds.y, siteQrOpen)
    }
    else if (action === 'content:dark') {
      const row = state.content.find((one) => one.id === 'dark')
      if (row) {
        settings.set({ siteDark: withSiteDark(settings.get().siteDark, state.site, row.blocked, forceDark) })
        // At once, on every tab of the site, with no reload.
        for (const contents of tabs.allContents()) if (siteOf(contents.getURL()) && belongsToSite(siteOf(contents.getURL())!, state.site)) void recheckDark(contents).catch(() => undefined)
      }
    }
    else if (action === 'content:autoplay') {
      const row = state.content.find((one) => one.id === 'autoplay')
      if (row) {
        settings.set({ siteAutoplay: withSiteAutoplay(settings.get().siteAutoplay, state.site, !row.blocked, settings.get().blockAutoplay) })
        // The page decides as it loads, so it loads again.
        reload()
      }
    }
    else if (action.startsWith('content:')) {
      const kind = action.slice('content:'.length) as SiteContentBlock
      const row = state.content.find((one) => one.id === kind)
      if (row && !row.locked) {
        settings.set({ siteContent: withSiteBlock(settings.get().siteContent, state.site, kind, !row.blocked) })
        // Scripts, pictures and protected content are decided as the page loads, so it loads again; pop-ups apply at once.
        if (kind !== 'popups') reload()
      }
    }
    else if (action === 'qr-toggle') {
      siteQrOpen = !siteQrOpen
      // The panel changes height, so it's placed again.
      const bounds = overlay.siteControlsAt()
      if (bounds) return openSiteControls(bounds.x, bounds.y, siteQrOpen)
    } else if (action === 'copy-link') {
      clipboard.writeText(state.url)
      return
    } else if (action.startsWith('workspace:')) {
      const id = action.slice('workspace:'.length)
      const { [state.site]: _old, ...others } = settings.get().siteWorkspaces
      settings.set({ siteWorkspaces: id && tabs.workspaceList().some((one) => one.id === id) ? { ...others, [state.site]: id } : others })
    }
    else if (action.startsWith('font:')) {
      const font = action.slice('font:'.length)
      if (isSiteFont(font)) {
        const { siteCss } = settings.get()
        const css = withSiteFont(siteCss[state.site] ?? '', font)
        const { [state.site]: _old, ...others } = siteCss
        settings.set({ siteCss: css ? { ...others, [state.site]: css } : others })
      }
    }
    else if (action === 'forget-now') {
      overlay.closeSiteControls()
      return actions.forgetSite()
    } else if (action === 'settings') {
      overlay.closeSiteControls()
      return actions.openPage('settings', 'sites')
    } else {
      core.services.permissions.revoke(new URL(effectiveUrl(active.url)).origin, action.slice('permission:'.length))
    }
    overlay.updateSiteControls(siteControls())
  }
  const paletteActions: Record<string, () => void> = {
    'new-tab': () => tabs.create(),
    'new-window': () => actions.openWindow(),
    'install-app': actions.installApp,
    'task-manager': () => actions.openPage('tasks'),
    'link-hints': actions.linkHints,
    'tidy-titles': actions.tidyTitles,
    'ask-region': actions.askAboutRegion,
    'qr-code': actions.showQr,
    'private-window': actions.openPrivateWindow,
    'reopen-tab': () => tabs.reopenClosed(),
    find: actions.openFind,
    bookmark: actions.toggleBookmark,
    'bookmarks-bar': actions.toggleBookmarksBar,
    reader: actions.toggleReader,
    'read-aloud': () => actions.readAloud(),
    assistant: actions.toggleAssistant,
    summarise: () => actions.askAssistant({ text: summarisePromptFor(tabs.active?.url ?? ''), selection: null, includePage: true }),
    split: () => tabs.toggleSplit(),
    'search-tabs': actions.searchTabs,
    'open-file': actions.openFile,
    'view-source': actions.viewSource,
    'pin-tab': onActive((id) => tabs.setPinned(id, !tabs.active?.pinned)),
    'mute-tab': onActive((id) => tabs.setMuted(id, !tabs.active?.muted)),
    screenshot: actions.screenshot,
    'screenshot-markup': actions.screenshotMarkup,
    'bookmark-all-tabs': actions.bookmarkAllTabs,
    notifications: () => Menu.buildFromTemplate(actions.notificationRows()).popup({ window, x: Math.round(window.getContentBounds().width / 2 - 140), y: 80 }),
    'hide-part': actions.hidePart,
    'tweak-site': () => actions.tweakSiteHelp(),
    recap: () => {
      if (isPrivate) return notify('Private windows keep no history to recap')
      if (!aiStore.status().ready) return notify('Choose a model in AI settings first')
      const ready = prepareRecap({ history, unread: () => (core.readingList?.list() ?? []).filter((item) => item.readAt === null), disabledHosts: () => aiStore.disabledHosts(), setPendingPrompt: (text) => ai.setPendingPrompt(text) })
      if (!ready) return notify('Nothing in your history from yesterday')
      tabs.create('sc://assistant')
    },
    'recap-week': () => {
      if (isPrivate) return notify('Private windows keep no history to recap')
      if (!aiStore.status().ready) return notify('Choose a model in AI settings first')
      const ready = prepareRecap({ history, unread: () => (core.readingList?.list() ?? []).filter((item) => item.readAt === null), disabledHosts: () => aiStore.disabledHosts(), setPendingPrompt: (text) => ai.setPendingPrompt(text) }, Date.now(), 'week')
      if (!ready) return notify('Nothing in your history from the past week')
      tabs.create('sc://assistant')
    },
    'add-to-sidebar': actions.addToSidebar,
    'watch-page': () => actions.watchPage(false),
    'reading-list-add': actions.addToReadingList,
    'reading-list': () => actions.openPage('reading'),
    highlights: () => actions.openPage('highlights'),
    'watched-pages': () => actions.openPage('watching'),
    'ai-briefs': () => actions.openPage('briefs'),
    'study-timer': () => actions.openPage('focus'),
    'save-split': () => {
      const pair = tabs.splitPair()
      if (!pair) return notify('Open two tabs in split view first')
      const list = tabs.snapshot().tabs
      const both = pair.flatMap((id) => list.filter((tab) => tab.id === id && /^(https?|file):/i.test(tab.url)))
      if (both.length !== 2) return notify('Only web pages can be saved as a pair')
      const short = (title: string) => (title.length > 30 ? `${title.slice(0, 29).trimEnd()}…` : title)
      const name = `${short(both[0]!.title || both[0]!.url)} + ${short(both[1]!.title || both[1]!.url)}`
      core.tabSets.add(name, both.map((tab) => ({ url: tab.url, title: tab.title, container: tab.container })), Date.now(), true)
      notify('Saved this split view. Open it again from Archived tabs')
    },
    'research-tabs': () => {
      const picked = tabs.snapshot().tabs.filter((tab) => /^https?:/i.test(tab.url)).slice(0, MAX_MENTIONED_TABS)
      if (picked.length === 0) return notify('Open some web pages to research first')
      tabs.create(`sc://assistant/?preset=brief&tabs=${picked.map((tab) => tab.id).join(',')}`)
    },
    'study-toggle': () => actions.toggleStudy(),
    'get-started': () => {
      core.onboarding.setShown(true)
      tabs.openInternal('sc://newtab')
    },
    'archived-tabs': () => actions.openPage('archive'),
    code: () => actions.openCode(),
    'reopen-group': () => {
      const [latest] = actions.closedGroups()
      if (latest) actions.reopenGroup(latest.id)
      else notify('No closed groups')
    },
    'forget-site': actions.forgetSite,
    translate: () => actions.translatePage(),
    'organise-tabs': actions.organiseTabs,
    'cleanup-tabs': actions.cleanupTabs,
    'new-workspace': () => editWorkspace(null, tabs.page.x + 16, tabs.page.y + 16),
    'ungroup-tabs': () => tabs.clearGroups(),
    'vertical-tabs': () =>
      settings.set({ tabLayout: settings.get().tabLayout === 'vertical' ? 'horizontal' : 'vertical' }),
    history: () => actions.openPage('history'),
    bookmarks: () => actions.openPage('bookmarks'),
    downloads: () => actions.openPage('downloads'),
    settings: () => actions.openPage('settings'),
    'ai-settings': () => actions.openPage('ai'),
    'focus-15': () => actions.focusFor(15),
    'focus-25': () => actions.focusFor(25),
    'focus-50': () => actions.focusFor(50),
    'study-session': () => {
      const study = core.study
      const subject = study?.lastSubject()
      if (!study || !subject) return void settings.set(studySession())
      study.start(subject.id, { mode: 'countdown', focusMode: true })
      const { focusMinutes, rounds } = study.prefs()
      notify(`Focus countdown started: ${subject.name}, round 1 of ${rounds}, ${focusMinutes} minutes`)
    },
    'focus-mode': () => {
      const focusMode = !settings.get().focusMode
      settings.set({ focusMode, focusUntil: 0, focusBreakUntil: 0, studyRound: 0 })
      notify(focusMode ? 'Focus Mode is on' : 'Focus Mode is off')
    },
    'performance-mode': () => actions.performanceMode.toggle(),
    'site-blocker': () => actions.openPage('blocker'),
    vpn: () => actions.openPage('vpn'),
    passwords: () => actions.openPage('passwords'),
    'fill-password': () => openPasswordMenu(),
    print: onActive((id) => tabs.print(id)),
    'save-page': actions.savePage,
    'clear-data': actions.clearBrowsingData,
    'go-home': actions.goHome,
    'close-duplicates': actions.closeDuplicates,
    'copy-tab-links': () => actions.copyTabLinks(),
    'mute-site': onActive((id) => actions.toggleSiteMute(id)),
    'move-tab-window': onActive((id) => actions.moveTabToWindow(id, 'new')),
    'keyboard-shortcuts': () => actions.openPage('settings', 'keyboard'),
    fullscreen: actions.toggleFullscreen,
    devtools: onActive((id) => tabs.toggleDevTools(id))
  }
  /**
   * A login waiting on the person's answer. Only ever held here, and for a minute at most. While
   * the vault is locked or not set up, nothing can say if it's already saved, so it asks anyway.
   */
  let pendingLogin: { origin: string; username: string; password: string; heldLocked: boolean; saveOnUnlock: boolean; timer: NodeJS.Timeout } | null = null
  /** Sites told "Not now" while locked, which has no lasting answer until the vault is open. */
  const dismissedWhileLocked = new Set<string>()
  const clearPendingLogin = () => {
    if (pendingLogin) clearTimeout(pendingLogin.timer)
    pendingLogin = null
    overlay.setPasswordPrompt(null)
  }
  const passwordPromptAt = (origin: string, username: string) => {
    const { x, y, width } = tabs.page
    return { host: new URL(origin).host, username, x: x + width - PASSWORD_POPUP.width - PASSWORD_POPUP.inset, y: y + PASSWORD_POPUP.inset }
  }
  /** What to ask, now the vault can answer. */
  const offerOpenVault = (login: NonNullable<typeof pendingLogin>) => {
    const offer = passwords.offerFor(login.origin, login.username, login.password)
    if (!offer) return clearPendingLogin()
    if (login.saveOnUnlock) {
      passwords.saveEntry({ url: login.origin, username: login.username, password: login.password, note: '' })
      clearPendingLogin()
      return notify('Password saved')
    }
    login.heldLocked = false
    overlay.setPasswordPrompt({ ...passwordPromptAt(login.origin, login.username), update: offer === 'update', needs: null })
  }
  const answerPassword = (choice: 'save' | 'never' | 'dismiss') => {
    const login = pendingLogin
    if (!login) return
    if (!passwords.unlocked) {
      if (choice === 'save') {
        // The minute keeps counting, so it can't wait around for long.
        login.saveOnUnlock = true
        overlay.setPasswordPrompt(null)
        actions.openPage('passwords')
      } else {
        dismissedWhileLocked.add(login.origin)
        clearPendingLogin()
      }
      return
    }
    clearPendingLogin()
    if (choice === 'save') passwords.saveEntry({ url: login.origin, username: login.username, password: login.password, note: '' })
    if (choice === 'never') passwords.neverFor(login.origin)
  }
  const watchTab = (contents: Electron.WebContents) => {
    // Pages can still report in during shutdown, after the database has closed.
    if (window.isDestroyed()) return
    const url = contents.getURL()
    const origin = /^https?:/.test(url) ? originOf(url) : null
    const { passwordOfferSave, passwordOfferLocked } = settings.get()
    const { available, exists, unlocked } = passwords.state()
    if (!origin || !available || !passwordOfferSave || (!unlocked && !passwordOfferLocked)) return
    void watchForSignIn(contents).then((login) => {
      if (contents.isDestroyed() || window.isDestroyed()) return
      // The name step of a sign-in over two pages: kept for the password step that follows.
      if (login && !login.password) {
        recentNames.set(origin, { username: login.username, at: Date.now() })
        return watchTab(contents)
      }
      if (login && !login.username) {
        const recent = recentNames.get(origin)
        if (recent && Date.now() - recent.at < RECENT_NAME_MS) login.username = recent.username
      }
      if (login) {
        const open = passwords.unlocked
        const stillOffering = settings.get().passwordOfferSave && (open || settings.get().passwordOfferLocked)
        if (stillOffering && (open || !dismissedWhileLocked.has(origin))) {
          clearPendingLogin()
          pendingLogin = { origin, ...login, heldLocked: !open, saveOnUnlock: false, timer: setTimeout(clearPendingLogin, LOGIN_PROMPT_MS) }
          if (open) offerOpenVault(pendingLogin)
          else overlay.setPasswordPrompt({ ...passwordPromptAt(origin, login.username), update: false, needs: exists || passwords.state().exists ? 'unlock' : 'setup' })
        }
      }
      // Sites that sign in without loading a new page can still be watched for another try.
      if (login) watchTab(contents)
    })
  }
  /** Names typed on the first page of a two-page sign-in, by site, for a few minutes. */
  const recentNames = new Map<string, { username: string; at: number }>()
  /** The page whose sign-in field the list of logins hangs from. */
  let suggestFor: { contents: Electron.WebContents; origin: string; kind: LoginFieldFocus['kind'] } | null = null
  const closeSuggest = () => {
    suggestFor = null
    overlay.setPasswordSuggest(null)
  }
  const pageOrigin = (contents: Electron.WebContents) => {
    const url = contents.isDestroyed() ? '' : contents.getURL()
    return /^https?:/.test(url) ? originOf(url) : null
  }
  /** Waits for a click into a sign-in field, shows the list, and waits again. */
  const watchLoginFields = (contents: Electron.WebContents) => {
    if (window.isDestroyed() || contents.isDestroyed() || !pageOrigin(contents) || !passwords.state().available) return
    void nextLoginField(contents).then((field) => {
      if (!field || contents.isDestroyed() || window.isDestroyed()) return
      showSuggest(contents, field)
      watchLoginFields(contents)
    })
  }
  const showSuggest = (contents: Electron.WebContents, field: LoginFieldFocus) => {
    const origin = pageOrigin(contents)
    const view = tabs.shownBounds(contents)
    if (!origin || !view || !settings.get().passwordSuggest) return
    const { available, exists, unlocked } = passwords.state()
    if (!available) return
    const generate = field.kind === 'new'
    const logins = exists && unlocked ? passwords.matches(origin).map(({ id, username }) => ({ id, username })) : []
    const locked = exists && !unlocked && !generate
    if (!locked && logins.length === 0 && !generate) return
    const zoom = contents.getZoomFactor()
    const width = Math.round(Math.min(PASSWORD_SUGGEST.maxWidth, Math.max(PASSWORD_SUGGEST.minWidth, field.width * zoom)))
    const height = passwordSuggestHeight({ logins, locked, generate })
    const below = view.y + (field.y + field.height) * zoom + 2
    const above = view.y + field.y * zoom - height - 2
    const y = below + height > view.y + view.height && above > view.y ? above : below
    const x = Math.min(view.x + view.width - width - 4, Math.max(view.x + 4, view.x + field.x * zoom))
    suggestFor = { contents, origin, kind: field.kind }
    overlay.setPasswordSuggest({ host: new URL(origin).host, logins, locked, generate, x: Math.round(x), y: Math.round(y), width })
  }
  const answerSuggest = (choice: string) => {
    const target = suggestFor
    suggestFor = null
    if (choice === 'manage' || choice === 'unlock') return actions.openPage('passwords')
    if (!target || choice === 'close' || target.contents.isDestroyed()) return
    // Checked again now, as the page may have moved on while the list was open.
    if (pageOrigin(target.contents) !== target.origin) return notify('This page has changed, so nothing was filled')
    target.contents.focus()
    if (choice === 'generate') {
      const password = generatePassword((values) => void randomFillSync(values))
      void fillNewPassword(target.contents, password).then((count) => {
        if (count === 0) return notify('No password field to fill')
        copySecret(password)
        notify("Strong password filled and copied. You'll be asked to save it when you sign up")
      })
      return
    }
    const id = choice.startsWith('login:') ? choice.slice(6) : ''
    if (!passwords.unlocked || !passwords.matches(target.origin).some((login) => login.id === id)) return
    const { username, password } = passwords.find(id)
    void fillLogin(target.contents, username, password).then((filled) => {
      if (!filled) notify('No sign-in form on this page')
    })
  }
  /**
   * Fills by itself only when exactly one login is saved for this exact site, in the top frame, on an
   * encrypted page (or this computer), and only into empty fields. Pages that draw their form late get one more look.
   */
  const autoFillPassword = async (contents: Electron.WebContents, retry = true): Promise<void> => {
    const origin = pageOrigin(contents)
    if (!origin || window.isDestroyed() || !settings.get().passwordAutoFill || !passwords.state().available || !passwords.unlocked) return
    const { protocol, hostname } = new URL(origin)
    if (protocol !== 'https:' && !['localhost', '127.0.0.1', '[::1]'].includes(hostname)) return
    const logins = passwords.matches(origin)
    if (logins.length !== 1) return
    if (!(await hasLoginForm(contents))) {
      if (retry) setTimeout(() => void autoFillPassword(contents, false), 1500)
      return
    }
    if (contents.isDestroyed() || pageOrigin(contents) !== origin || !passwords.unlocked) return
    const { username, password } = passwords.find(logins[0]!.id)
    await fillLogin(contents, username, password, true)
  }
  const openPasswordMenu = (x = tabs.page.x + tabs.page.width - 240, y = tabs.page.y) => {
    const { available, exists, unlocked } = passwords.state()
    if (!available) return notify("Private windows don't use saved passwords")
    if (!exists || !unlocked) return actions.openPage('passwords')
    const contents = tabs.active && tabs.contentsFor(tabs.active.id)
    const url = contents?.getURL() ?? ''
    const origin = /^https?:/.test(url) ? originOf(url) : null
    const logins = origin ? passwords.matches(origin) : []
    // Sign-in forms in frames: logins saved for the frame's own site, which may not be the page's.
    const framed = contents && origin
      ? loginFrames(contents)
          .filter((one, index, all) => one.origin !== origin && all.findIndex((other) => other.origin === one.origin) === index)
          .flatMap(({ frame, origin: frameOrigin }) => passwords.matches(frameOrigin).map((login) => ({ login, frame, frameOrigin })))
      : []
    const fill = (id: string) => {
      // Checked again now, as the page may have moved on while the menu was open.
      const current = tabs.active && tabs.contentsFor(tabs.active.id)
      if (!current || !origin || originOf(current.getURL()) !== origin) return notify('This page has changed, so nothing was filled')
      const { username, password } = passwords.find(id)
      void fillLogin(current, username, password).then(async (filled) => {
        // Not in the page itself: a frame from the same site, such as a sign-in box.
        for (const { frame, origin: frameOrigin } of filled ? [] : loginFrames(current).filter((one) => one.origin === origin)) {
          if (await fillLoginInFrame(frame, frameOrigin, username, password)) return
        }
        if (!filled) notify('No sign-in form on this page')
      })
    }
    const fillFrame = (id: string, frame: Electron.WebFrameMain, frameOrigin: string) => {
      const current = tabs.active && tabs.contentsFor(tabs.active.id)
      if (!current || current !== contents || !origin || originOf(current.getURL()) !== origin) return notify('This page has changed, so nothing was filled')
      if (!passwords.matches(frameOrigin).some((login) => login.id === id)) return
      const { username, password } = passwords.find(id)
      void fillLoginInFrame(frame, frameOrigin, username, password).then((filled) => {
        if (!filled) notify('That frame has changed, so nothing was filled')
      })
    }
    Menu.buildFromTemplate([
      ...(logins.length === 0 && framed.length === 0 ? [{ label: origin ? 'No saved logins for this site' : 'Nothing to fill on this page', enabled: false }] : []),
      ...logins.map((login) => ({ label: login.username || 'No username', click: () => fill(login.id) })),
      ...framed.map(({ login, frame, frameOrigin }) => ({ label: `${login.username || 'No username'} · in a frame from ${new URL(frameOrigin).host}`, click: () => fillFrame(login.id, frame, frameOrigin) })),
      ...logins
        .filter((login) => login.totp)
        .map((login) => ({
          label: logins.filter((other) => other.totp).length > 1 ? `Copy two-step code for ${login.username || 'no username'}` : 'Copy two-step code',
          click: () => {
            const { code, remaining } = passwords.totp(login.id)
            copySecret(code)
            notify(`Two-step code copied. It changes in ${remaining} seconds`)
          }
        })),
      ...(logins.length > 0 && origin?.startsWith('http:') ? [{ label: "This page isn't encrypted", enabled: false }] : []),
      ...(contents ? actions.autofillRows(contents) : []),
      { type: 'separator' },
      {
        label: 'Copy a new strong password',
        click: () => {
          copySecret(generatePassword((values) => void randomFillSync(values)))
          notify('Copied. It clears in 30 seconds')
        }
      },
      { label: 'Lock', click: () => passwords.lock() },
      { label: 'Manage passwords…', click: () => actions.openPage('passwords') }
    ]).popup({ window, x: Math.round(x), y: Math.round(y) })
  }

  const openVpnMenu = (x: number, y: number) => {
    const { enabled, connections, activeId, groups, pings } = vpn.state()
    const pick = (id: string) => void vpn.select(id).then(() => (vpn.summary().enabled ? undefined : vpn.setEnabled(true)))
    const row = (connection: (typeof connections)[number]) => ({
      label: `${connection.name}${pings[connection.id] ? `  ${pings[connection.id]} ms` : pings[connection.id] === null ? '  not working' : ''}`,
      type: 'radio' as const,
      checked: connection.id === activeId,
      click: () => pick(connection.id)
    })
    const list = (items: typeof connections) => byPing(items, pings).slice(0, VPN_MENU_ROWS).map(row)
    const pingAll = async () => {
      notify('Pinging…')
      await vpn.ping(connections.map(({ id }) => id), settings.get().vpnPingTimeout)
      notify('Finished pinging')
    }
    const starting = async () => {
      notify('Finding a starting VPN server…')
      await vpn.useDefault()
      notify(vpn.summary().enabled ? `VPN on: ${vpn.summary().name ?? 'Default'}` : (vpn.summary().error ?? "The VPN didn't connect"))
    }
    Menu.buildFromTemplate([
      ...(connections.length === 0
        ? [{ label: 'Use starting VPN connection', click: () => void starting() }]
        : [{ label: enabled ? 'Turn off' : 'Turn on', click: () => void (enabled ? vpn.setEnabled(false) : vpn.turnOn()) }]),
      { type: 'separator' },
      ...list(connections.filter((connection) => connection.groupId === null)),
      ...groups.map((group) => ({ label: group.name, submenu: list(connections.filter((connection) => connection.groupId === group.id)) })),
      { type: 'separator' },
      { label: 'Ping all', click: () => void pingAll() },
      { label: 'Manage connections…', click: () => actions.openPage('vpn') }
    ]).popup({ window, x: Math.round(x), y: Math.round(y) })
  }
  /**
   * The GitHub repository, issue or pull request in the active tab, in Terra Code. A folder of a saved
   * session (or the one open now) that's a clone of it is used; otherwise it's cloned where the person
   * picks. The issue or pull request becomes the task.
   */
  async function openGithubInCode(): Promise<void> {
    const active = tabs.active
    const target = active ? githubTarget(active.url) : null
    if (!active || !target) return
    const task = githubTask(target, active.title)
    const known = [...new Set([settings.get().coderFolder, ...core.services.chats.list().flatMap((chat) => (chat.folder ? [chat.folder] : []))].filter(Boolean))]
    for (const folder of known) {
      const remote = await runGit(folder, ['remote', 'get-url', 'origin'], 10_000).catch(() => ({ ok: false, out: '' }))
      if (remote.ok && remoteIsRepo(remote.out, target.repo)) return handle.openCode(folder, task)
    }
    const picked = await dialog.showOpenDialog(window, { title: `${target.repo} isn’t on this computer yet. Where should it go?`, buttonLabel: 'Clone here', properties: ['openDirectory', 'createDirectory'] })
    const parent = picked.canceled ? undefined : picked.filePaths[0]
    if (!parent) return
    const into = join(parent, target.repo.split('/')[1]!)
    notify(`Cloning ${target.repo}…`)
    try {
      await cloneRepo(target.repo, into, await coderGithub.token().catch(() => null))
    } catch (error) {
      return notify(error instanceof Error ? error.message : 'Cloning failed')
    }
    handle.openCode(into, task)
  }

  const notify = (text: string, action?: { label: string; run: () => void }) => {
    // Bottom right of the page, clear of the popups that open under the toolbar's buttons.
    const { x, y, width, height } = tabs.page
    overlay.showToast(text, x + width - TOAST_POPUP.width - TOAST_POPUP.inset * 2, y + height - TOAST_POPUP.height - TOAST_POPUP.inset * 2, action)
  }
  const runTask = async (working: string, task: () => Promise<string>) => {
    notify(working)
    try {
      notify(await task())
    } catch (error) {
      notify(error instanceof AiError ? error.message : 'That AI task failed')
    }
  }

  /**
   * A request typed into the palette, like "close all the YouTube tabs". The AI sees titles and
   * addresses, and only because the person asked. Closing is offered for a yes first; the rest is
   * easy to put back, so it's done.
   */
  const runTabCommand = (request: string) =>
    void runTask('Working on it…', async () => {
      if (!aiStore.status().ready) return 'Choose a model in AI settings first'
      const off = aiStore.disabledHosts()
      const candidates = tabs.snapshot().tabs.filter((tab) => /^https?:/.test(tab.url) && !off.includes(new URL(tab.url).host))
      if (candidates.length === 0) return 'No web pages are open to work on'
      const steps = parseTabCommand(await ai.complete(TAB_COMMAND_PROMPT, tabCommandMessage(request, candidates)), candidates)
      if (steps.length === 0) return "Couldn't turn that into something to do with your tabs"
      const done: string[] = []
      const count = (ids: number[], word: string) => `${word} ${ids.length} ${ids.length === 1 ? 'tab' : 'tabs'}`
      const toClose: number[] = []
      for (const step of steps) {
        if (step.do === 'close') toClose.push(...step.ids)
        else if (step.do === 'group') {
          tabs.setGroup(step.ids, step.name!)
          done.push(`grouped ${step.ids.length} as “${step.name}”`)
        } else if (step.do === 'ungroup') {
          tabs.setGroup(step.ids, null)
          done.push(count(step.ids, 'ungrouped'))
        } else if (step.do === 'pin' || step.do === 'unpin') {
          step.ids.forEach((id) => tabs.setPinned(id, step.do === 'pin'))
          done.push(count(step.ids, step.do === 'pin' ? 'pinned' : 'unpinned'))
        } else if (step.do === 'mute' || step.do === 'unmute') {
          step.ids.forEach((id) => tabs.setMuted(id, step.do === 'mute'))
          done.push(count(step.ids, step.do === 'mute' ? 'muted' : 'unmuted'))
        } else if (step.do === 'sleep') {
          const slept = step.ids.filter((id) => tabs.sleep(id))
          if (slept.length > 0) done.push(count(slept, 'put to sleep'))
        }
      }
      const closing = [...new Set(toClose)].flatMap((id) => candidates.filter((tab) => tab.id === id))
      if (closing.length > 0) {
        const { width } = window.getContentBounds()
        overlay.openCleanup({ rows: closing.map((tab) => ({ id: tab.id, title: tab.title || tab.url, url: tab.url, reason: 'You asked' })), x: Math.max(0, Math.round((width - CLEANUP_POPUP.width) / 2)), y: CLEANUP_POPUP.top })
        done.push(`${closing.length} ${closing.length === 1 ? 'tab' : 'tabs'} to close: check the list`)
      }
      const said = done.join(', ')
      return said ? said.charAt(0).toUpperCase() + said.slice(1) : 'Nothing needed changing'
    })

  /** Local checks first. The AI only sees titles and addresses, and only because the person asked. */
  const cleanupTabs = async () => {
    const input = tabs.cleanupInput()
    const rows = suggestCleanup(input, tabs.active?.id ?? null)
    const offered = new Set(rows.map((row) => row.id))
    const candidates = input.filter(
      (tab) => !offered.has(tab.id) && tab.id !== tabs.active?.id && /^https?:/.test(tab.url) && !aiStore.disabledHosts().includes(new URL(tab.url).host)
    )
    if (aiStore.status().ready && candidates.length > 1) {
      notify('Looking through your tabs…')
      const reply = await ai.complete(TAB_CLEANUP_PROMPT, groupTabsMessage(candidates)).catch(() => '')
      for (const { id, reason } of parseTabCleanup(reply, candidates)) {
        const tab = candidates.find((candidate) => candidate.id === id)!
        rows.push({ id, title: tab.title || tab.url, url: tab.url, reason })
      }
    }
    if (rows.length === 0) return notify('Your tabs look tidy')
    const { width } = window.getContentBounds()
    overlay.openCleanup({ rows, x: Math.max(0, Math.round((width - CLEANUP_POPUP.width) / 2)), y: CLEANUP_POPUP.top })
  }

  /** Chromium can refuse a capture until the page has painted, so it's asked to, and tried again. */
  const capturePage = async (contents: Electron.WebContents) => {
    for (let attempt = 0; attempt < CAPTURE_ATTEMPTS; attempt++) {
      contents.invalidate()
      const image = await contents.capturePage().catch(() => null)
      if (image && !image.isEmpty()) return image
      await new Promise((resolve) => setTimeout(resolve, CAPTURE_RETRY_MS))
    }
    return null
  }
  const takeScreenshot = async (contents: Electron.WebContents) => {
    const image = await capturePage(contents)
    if (!image) return notify("Couldn't take a screenshot")
    const png = image.toPNG()
    const dir = settings.get().downloadDir || app.getPath('downloads')
    const taken = new Date()
    const stamp = `${localDay(taken.getTime())} ${[taken.getHours(), taken.getMinutes(), taken.getSeconds()].map((part) => String(part).padStart(2, '0')).join('-')}`
    await writeFile(uniquePath(dir, `Screenshot ${stamp}.png`, existsSync), png)
    // Saved first, and with a limit here: a busy system clipboard can leave this waiting for good.
    const copied = await Promise.race([
      clipboard
        .write([new ClipboardItem({ 'image/png': new Blob([new Uint8Array(png)], { type: 'image/png' }) })])
        .then(() => true)
        .catch(() => false),
      new Promise<boolean>((resolve) => setTimeout(() => resolve(false), CLIPBOARD_WAIT_MS))
    ])
    notify(copied ? 'Screenshot saved and copied' : 'Screenshot saved')
  }

  const editBookmark = (bookmark: Bookmark, fromBar: boolean) => {
    const { x, y, width } = tabs.page
    const { id, title, url, groupId } = bookmark
    overlay.openBookmarkEditor({
      id,
      title,
      url,
      groupId,
      groups: bookmarks.groups(),
      editUrl: fromBar,
      x: x + width - BOOKMARK_POPUP.width - BOOKMARK_POPUP.inset,
      y: y + BOOKMARK_POPUP.inset
    })
  }

  attachShortcuts(chromeUi, actions)
  const handle: BrowserWindowHandle = {
    kind,
    window,
    tabs,
    actions,
    send,
    showPermission,
    raiseOverlay: () => overlay.raise(),
    setExtensionFrame: (rect, view) => overlay.setExtensionFrame(rect, view),
    openExtensionsPopup: (popup, refresh) => overlay.openExtensionsPopup(popup, refresh),
    coderBusy: () => ({ working: ai.coder.runningSessions().length, waiting: ai.coder.waitingSessions().length }),
    openCode: (folder, task) => {
      settings.set({ coderFolder: folder })
      if (task) ai.setPendingCode(task)
      tabs.create('sc://assistant/?mode=code')
    },
    passwordsChanged: () => {
      if (passwords.unlocked) {
        tabs.allContents().forEach(watchTab)
        if (pendingLogin?.heldLocked) offerOpenVault(pendingLogin)
      } else if (!pendingLogin?.heldLocked) {
        clearPendingLogin()
      }
    },
    hidePages: (hidden) => {
      tabs.setResizing(hidden)
      extensions.setPanelHidden(hidden, window)
    },
    saved: () => ({ ...tabs.session(), bounds: window.getNormalBounds() }),
    refreshDownloads,
    downloadFinished: (info) => {
      if (overlay.downloadsOpen) return
      notify(`Downloaded ${info.filename}`, { label: 'Open', run: () => core.downloads.act(info.id, 'open') })
    }
  }
  core.add(handle)
  /** The intro runs edge to edge, with window controls to match its light or dark scene. */
  function setIntro(tabId: number | null) {
    introActive = tabId !== null
    tabs.setImmersive(tabId)
    if (tabId === null) kv.set(WELCOME_KEY, true)
    syncTheme()
  }
  let introActive = false
  /** The window's own buttons, hidden while the toolbar is. */
  let controlsShown = true
  const disposeIpc = registerIpc(chromeUi, {
    window,
    tabs,
    history,
    bookmarks,
    settings,
    overlay,
    actions,
    onBookmarksChanged: publishBookmarks,
    editBookmark,
    updates,
    editWorkspace,
    openSiteControls,
    aiStore,
    ai,
    chats: core.services.chats,
    privacy,
    vpn,
    passwords,
    openVpnMenu,
    openPasswordMenu,
    extensions,
    sidebar: { sites: sidebarSites, addCurrent: addSidebarSite, menu: sidebarSiteMenu },
    core
  })
  const disposeInternalIpc = registerInternalIpc({
    window,
    tabs,
    actions,
    settings,
    history,
    bookmarks,
    downloads,
    permissions: core.services.permissions,
    core,
    onBookmarksChanged: publishBookmarks,
    aiStore,
    ai,
    chats: core.services.chats,
    privacy,
    extensions,
    sync,
    reporter: core.services.reporter,
    blocker,
    vpn,
    passwords,
    updates,
    setIntro,
    coderTrust,
    coderMcp,
    coderBrowser: coderBrowserHost,
    coderHome,
    coderGithub,
    coderCloud,
    coderServer,
    focusContents: (contents) => {
      window.show()
      window.focus()
      const id = tabs.tabIdFor(contents)
      if (id !== null) tabs.activate(id)
    }
  })
  const appLinks = new AppLinks(core.services.permissions, {
    show: (prompt) => overlay.setAppLink(prompt && { ...prompt, x: tabs.page.x + 8, y: tabs.page.y + 8 }),
    notify: (text) => notify(text),
    activeContents: () => (tabs.active ? tabs.contentsFor(tabs.active.id) : undefined)
  })
  chromeUi.once('did-finish-load', () => send('privacy:changed', privacy.offHosts()))

  // The chrome UI itself must never navigate away or open windows.
  chromeUi.on('will-navigate', (event) => event.preventDefault())
  chromeUi.setWindowOpenHandler(({ url }) => {
    if (/^https?:/.test(url)) void shell.openExternal(url)
    return { action: 'deny' }
  })
  // If the UI process dies, reload it: tabs live in the main process and reappear.
  reloadAfterCrash(chromeUi)

  function syncTheme() {
    const { background, foreground } = nativeColors()
    const intro = INTRO_COLORS[nativeTheme.shouldUseDarkColors ? 'dark' : 'light']
    window.setBackgroundColor(introActive ? intro.color : background)
    if (process.platform === 'darwin') return
    // With the toolbar hidden the buttons would sit over the page, so they go (the sidebar has its own).
    // A height of 0 means "the system's own height" to Electron, so 1 pixel is as near to none as it takes.
    window.setTitleBarOverlay({ ...(introActive ? intro : { color: background, symbolColor: foreground }), height: controlsShown || introActive ? TABSTRIP_HEIGHT : 1 })
  }
  nativeTheme.on('updated', syncTheme)

  const sleepTimer = setInterval(() => {
    const minutes = sleepMinutes(settings.get())
    if (minutes > 0) tabs.sleepIdle(minutes * 60_000)
    const days = settings.get().archiveAfterDays
    if (days > 0 && !isPrivate && !isApp) core.archive.add(tabs.archiveIdle(days * 86_400_000))
  }, SLEEP_CHECK_MS)

  // Windows: mouse back/forward buttons arrive as app commands.
  window.on('app-command', (_event, command) => {
    const active = tabs.active
    if (!active) return
    if (command === 'browser-backward') tabs.back(active.id)
    if (command === 'browser-forward') tabs.forward(active.id)
  })
  window.on('resize', () => tabs.applyBounds())

  window.once('ready-to-show', () => {
    if (savedWindow?.maximized && openBrowsers.length === 0) window.maximize()
    window.show()
  })
  let pagesPutAway = false
  window.on('close', (event) => {
    if (pagesPutAway) return
    pagesPutAway = true
    core.closing(handle)
    if (!isApp) kv.set(WINDOW_KEY, { bounds: window.getNormalBounds(), maximized: window.isMaximized() } satisfies SavedWindow)
    // Pages run their unload handlers before the window goes, as they would in any browser: some
    // sites only write a sign-in back to storage then. The window steps out of sight meanwhile.
    sidebarSites.destroy()
    const sessions = tabs.unloadPages()
    if (sessions.length === 0) return
    event.preventDefault()
    window.hide()
    void pagesUnloaded().then(() => {
      for (const used of sessions) used.flushStorageData()
      if (!window.isDestroyed()) window.close()
    })
  })
  window.on('closed', () => {
    clearInterval(sleepTimer)
    stopTweaks()
    stopSidebarPrune()
    stopSiteMutes()
    preview.close()
    sidebarSites.destroy()
    nativeTheme.off('updated', syncTheme)
    disposeIpc()
    disposeInternalIpc()
    ai.coder.dispose()
    void coderMcp.closeAll()
    overlay.destroy()
    // After the overlay, which went with the window: this clears any save offer it was showing.
    if (pendingLogin) clearTimeout(pendingLogin.timer)
    tabs.destroy()
    core.closed(handle)
  })

  // An installed site's window draws only a slim bar, and asks for it here.
  if (process.env.ELECTRON_RENDERER_URL) void window.loadURL(`${process.env.ELECTRON_RENDERER_URL}${isApp ? '?window=app' : ''}`)
  else void window.loadFile(join(__dirname, '../renderer/index.html'), isApp ? { query: { window: 'app' } } : {})

  chromeUi.once('did-finish-load', () => {
    if (isApp) {
      options.urls?.forEach((url) => tabs.create(url))
      return
    }
    const urls = options.urls ?? []
    if (options.restore) {
      tabs.restore(options.restore.tabs, options.restore.activeIndex, options.restore.split, options.restore.splitRatio)
      return
    }
    if (!options.first) {
      if (urls.length > 0) urls.forEach((url) => tabs.create(url, { container: options.container ?? null }))
      else tabs.create()
      return
    }
    if (!isPrivate) void core.fillMissingIcons()
    const saved = settings.get().startup === 'restore' ? loadSession(kv) : null
    const previous = loadSession(kv)
    // Startup pages open unless something else was asked for, like a link from another app.
    const startupPages = settings.get().startup === 'pages' && urls.length === 0 ? settings.get().startupPages : []
    if (saved) tabs.restore(saved.tabs, saved.activeIndex, saved.split, saved.splitRatio)
    urls.forEach((url) => tabs.create(url))
    startupPages.forEach((url, index) => tabs.create(url, { activate: index === 0 }))
    // Someone already using scTerra has no need of an introduction.
    const seen = kv.get(WELCOME_KEY) === true || !!previous || bookmarks.list().length > 0
    const eligible = !isPrivate && currentProfile() === DEFAULT_PROFILE && urls.length === 0 && (!process.env.SCB_E2E || !!process.env.SCB_WELCOME)
    if (!seen && eligible) setIntro(tabs.create(WELCOME_URL))
    else if (!saved && urls.length === 0 && startupPages.length === 0) tabs.create()
    if (seen) kv.set(WELCOME_KEY, true)
    // A brief written since scTerra was last open is what the person sees first.
    if (urls.length === 0 && core.briefs?.takeStartupBriefs()) tabs.openInternal('sc://briefs')
    if (saved) for (const restore of loadExtraSessions(kv)) core.openWindow({ restore })
  })

  return handle
}
