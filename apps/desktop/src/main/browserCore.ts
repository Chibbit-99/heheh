import { keepSessionCookies } from './sessionCookies'
import { watchCertificates } from './certificates'
import { ClosedGroups } from './closedGroups'
import { startMemorySaver } from './memorySaver'
import { startFocusTimer, STUDY_BREAK_MINUTES, STUDY_FOCUS_MINUTES } from './focusTimer'
import { hostname } from 'node:os'
import { app, ipcMain, nativeTheme, net, Notification, powerMonitor, safeStorage, session, webContents as allContents, type Session, type WebContents } from 'electron'
import { autoplayBlocked, holdNotification, isGestureAction, isReaderUrl, siteBlocks, type DownloadInfo, type PagePrefs } from '@scbrowser/shared'
import { SiteNotifications } from './siteNotifications'
import { setReaderStyle } from './internal/reader'
import { WATCH_SUMMARY_PROMPT, watchSummaryMessage, IP_TRACE_URL, parseTraceIp, SECURE_DNS, type Settings as AppSettings, readTunToggle, TUN_TOGGLE_URL, belongsToSite, bypassRules, containerPartition, DEFAULT_WORKSPACE, isWorkspaceSchedule, routineDue, routineLabel, routineRan, workspaceScheduledNow, workspaceScheduleLabel, textFragmentUrl, videoTimeUrl, type CitationTarget, type Workspace } from '@scbrowser/shared'
import type { BrowserActions } from './actions'
import { AI_PARTITION, AiService } from './ai/service'
import type { AiStore } from './ai/store'
import { SiteBlocker } from './blocker'
import { DownloadManager } from './downloads'
import { ExtensionManager } from './extensions'
import { handleInternalPages } from './internal/protocol'
import { PasswordVault } from './passwords'
import { PermissionService } from './permissions'
import { PrivacyService } from './privacy/service'
import { isPrivate } from './private'
import type { Reporter } from './reporter'
import { SessionSaver, type SavedSession } from './session'
import type { SettingsStore } from './settings'
import { attachShortcuts, setShortcutOverrides } from './shortcuts'
import { attachPageMenu } from './menus'
import { fetchSiteIcon } from './siteIcons'
import { clearSiteStorage, forgetSite, siteSessions } from './siteData'
import { PageWatcher } from './pageWatch'
import { TabArchive } from './tabArchive'
import { goToTarget, samePage } from './citations'
import { HighlightStore } from './highlights'
import { ReadingList } from './readingList'
import { MiniApps } from './miniApps'
import { ProjectsStore } from './projects'
import { BriefService } from './briefs'
import { SnoozeService } from './snooze'
import { StudyService } from './study'
import { PrivacyStats } from './privacyStats'
import { onBannerRejected } from './cookieBanners'
import { Onboarding } from './onboarding'
import { readResult, webContext } from './ai/webSearch'
import { pdfPageUrl } from './internal/pdf'
import type { BookmarksRepo } from './storage/bookmarks'
import type { ChatsRepo } from './storage/chats'
import type { DownloadsRepo } from './storage/downloads'
import type { HistoryRepo } from './storage/history'
import type { KeyValueRepo } from './storage/kv'
import type { PermissionsRepo } from './storage/permissions'
import { SyncService, type KeyVault } from './sync'
import { systemProxyFor } from './systemProxy'
import type { TabManager } from './tabs/TabManager'
import { tunnelFor } from './tun'
import { UpdateService, UPDATER_PARTITION } from './updater'
import { attachGoogleSignIn } from './googleSignIn'
import { DEFAULT_PROBE, VpnService, xrayPath, type ProbeTarget } from './vpn'
import { WebApps } from './webApps'
import type { BaseWindow, BrowserWindow, WebContentsView } from 'electron'
import type { ChromeEvents, EventChannel, ExtensionsPopupState, PageRect, PermissionPrompt, TabId } from '@scbrowser/shared'

/** How often open reading-list pages are checked for how far down they've been read. */
const READING_PROGRESS_MS = 15_000

const SYNC_FIRST_MS = 20_000
const SYNC_EVERY_MS = 10 * 60_000
const WORKSPACES_KEY = 'workspaces'

const isWorkspace = (value: unknown): value is Workspace => {
  const { id, name, focus, schedule, vpn } = (value ?? {}) as Workspace
  return typeof id === 'string' && typeof name === 'string' && typeof focus === 'boolean' && (schedule === undefined || schedule === null || isWorkspaceSchedule(schedule)) && (vpn === undefined || typeof vpn === 'boolean')
}

/** Tests point pings at a local page. */
function probeTarget(): ProbeTarget {
  const [host, port] = process.env.SCB_VPN_PROBE?.split(':') ?? []
  return host && port ? { host, port: Number(port) } : DEFAULT_PROBE
}

export interface Services {
  kv: KeyValueRepo
  settings: SettingsStore
  history: HistoryRepo
  bookmarks: BookmarksRepo
  downloads: DownloadsRepo
  permissions: PermissionsRepo
  aiStore: AiStore
  chats: ChatsRepo
  reporter: Reporter
}

export type WindowKind = 'browser' | 'app'

export type Send = <E extends EventChannel>(channel: E, ...payload: ChromeEvents[E] extends void ? [] : [ChromeEvents[E]]) => void

/** One window, as what's shared across windows sees it. */
export interface BrowserWindowHandle {
  kind: WindowKind
  window: BrowserWindow
  tabs: TabManager
  actions: BrowserActions
  send: Send
  showPermission: (prompt: PermissionPrompt | null) => void
  raiseOverlay: () => void
  setExtensionFrame: (rect: PageRect | null, view: WebContentsView | null) => void
  openExtensionsPopup: (popup: ExtensionsPopupState, refresh?: boolean) => void
  passwordsChanged: () => void
  hidePages: (hidden: boolean) => void
  /** Terra Code in a folder, with a task to start, as `scterra code …` asks. */
  openCode: (folder: string, task: string) => void
  /** What to save so this window comes back after a restart. */
  saved: () => SavedSession
  /** Terra Code sessions working in this window, and those waiting for the person. */
  coderBusy?: () => { working: number; waiting: number }
  /** Brings the downloads panel up to date, if it's open. */
  refreshDownloads?: () => void
  /** A download finished: a note with Open, unless the panel is already showing it. */
  downloadFinished?: (info: DownloadInfo) => void
}

/**
 * Timers that only need stopping. On `quit` as well as `will-quit`: app.exit (the smoke test's way
 * out) skips will-quit but still closes the database on quit, and a timer firing after that would
 * read a closed database (the 0.9.2 and 1.0.0 release runs both stopped on this).
 */
function onQuitting(stop: () => void): void {
  app.on('will-quit', stop)
  app.on('quit', stop)
}

export interface WindowOptions {
  kind?: WindowKind
  urls?: string[]
  container?: string | null
  /** Tabs to bring back. */
  restore?: SavedSession | null
  /** Set by the core on the first browser window of a run, which decides on the intro and the rest of the last session. */
  first?: boolean
  /** A small window for a link from another app, with "Open in scTerra" to move it into the browser. */
  little?: boolean
}

/**
 * What exists once per process, however many windows are open. Each window keeps its own tabs,
 * overlay and browser UI; everything here reaches them through this list.
 */
export class BrowserCore {
  readonly windows: BrowserWindowHandle[] = []
  /** Windows that come back after a restart. One closed by itself while others stay doesn't. */
  private readonly restorable = new Set<BrowserWindowHandle>()
  private lastFocused: BrowserWindowHandle | null = null
  private quitting = false
  private browserOpened = false
  private readonly prepared = new Set<Session>()
  /** Pages outside tabs, like link previews and sidebar sites, that the site blocker still screens. */
  private readonly extraPages = new WeakMap<WebContents, (url: string) => void>()
  private readonly triedIcons = new Set<string>()
  private proxyRules: string | null = null
  private spellingKey: string
  private readonly unsubscribe: (() => void)[] = []
  private readonly syncFirst: ReturnType<typeof setTimeout>
  private readonly syncTimer: ReturnType<typeof setInterval>
  private readonly lockPasswords = () => this.passwords.lock()

  readonly saver: SessionSaver
  readonly permissionService: PermissionService
  readonly extensions: ExtensionManager
  readonly blocker: SiteBlocker
  readonly privacy: PrivacyService
  readonly downloads: DownloadManager
  readonly sync: SyncService
  readonly vpn: VpnService
  readonly passwords: PasswordVault
  readonly updates: UpdateService
  readonly webApps: WebApps
  /** Private windows watch nothing and archive nothing. */
  readonly watcher: PageWatcher | null
  readonly archive: TabArchive
  readonly closedGroups: ClosedGroups
  /** Sets of tabs saved by name, which stay on the list when opened. */
  readonly tabSets: ClosedGroups
  /** Private windows keep neither. */
  readonly highlights: HighlightStore | null
  readonly readingList: ReadingList | null
  readonly miniApps: MiniApps
  readonly projects: ProjectsStore
  /** Scheduled AI research. Private windows have none. */
  readonly briefs: BriefService | null
  /** Tabs put away until later. Private windows have none. */
  readonly snoozed: SnoozeService | null
  /** The study timer. Private windows have none. */
  readonly study: StudyService | null
  /** What sites have notified lately, for the More menu, and which were held for Do not disturb. */
  readonly notifications = new SiteNotifications()
  /** The screenshot waiting on sc://markup, kept in memory only. */
  markupShot: { png: Buffer; title: string } | null = null
  /** Counts of what was blocked, for the new tab. Private windows count nothing. */
  readonly privacyStats: PrivacyStats | null
  readonly onboarding: Onboarding

  constructor(
    readonly services: Services,
    /** Passed in, as windows and this need each other. */
    private readonly openWindowImpl: (core: BrowserCore, options: WindowOptions) => BrowserWindowHandle
  ) {
    const { kv, settings, history, bookmarks, aiStore } = services
    this.saver = new SessionSaver(kv, () => [...this.restorable].map((handle) => handle.saved()))
    this.spellingKey = `${settings.get().spellCheck}:${settings.get().spellLanguage}`
    this.webApps = new WebApps(kv)
    const backgroundAi = new AiService(aiStore, (id) => this.contentsFor(id))

    this.permissionService = new PermissionService(services.permissions, {
      tabIdFor: (contents) => this.tabIdFor(contents),
      windows: () => this.windows.map((handle) => ({ activeTabId: handle.tabs.active?.id ?? null, show: handle.showPermission })),
      onExternal: (contents, url, requester) => this.ownerOf(contents)?.actions.openAppLink(url, requester, contents),
      protectedContent: (url) => settings.get().protectedContent && !siteBlocks(settings.get().siteContent, url, 'drm'),
      isOwnUi: (contents) => this.windows.some((handle) => !handle.window.isDestroyed() && handle.window.webContents === contents),
      quietMode: () => settings.get().quietNotificationRequests
    })
    // Clicks and keys in pages, so a request that follows one isn't quieted.
    app.on('web-contents-created', (_event, contents) => {
      contents.on('input-event', (_input, input) => {
        if (input.type === 'mouseDown' || input.type === 'keyDown' || input.type === 'rawKeyDown' || input.type === 'gestureTap') this.permissionService.noteInput(contents)
      })
    })
    this.extensions = new ExtensionManager(kv, {
      window: () => this.focused()?.window ?? this.browser().window,
      display: () => settings.get().extensionDisplay,
      sidePanelsBeside: () => settings.get().extensionSidePanels === 'beside',
      setFrame: (window, rect, view) => this.windows.find((handle) => handle.window === window)?.setExtensionFrame(rect, view),
      openPopup: (window, popup, refresh) => this.windows.find((handle) => handle.window === window)?.openExtensionsPopup(popup, refresh),
      ownerWindow: (contents) => this.ownerOf(contents)?.window ?? this.browser().window,
      isBrowserWindow: (window) => this.windows.some((handle) => handle.window === window),
      createTab: (url, active, target) => {
        const { tabs } = this.browser()
        const id = tabs.create(url, { activate: active, afterId: tabs.active?.id, container: tabs.containerIn(target) })
        return tabs.contentsFor(id)
      },
      selectTab: (contents) => {
        const owner = this.ownerOf(contents)
        const id = owner?.tabs.tabIdFor(contents)
        if (owner && id != null) owner.tabs.activate(id)
      },
      closeTab: (contents) => {
        const owner = this.ownerOf(contents)
        const id = owner?.tabs.tabIdFor(contents)
        if (owner && id != null) owner.tabs.close(id)
      },
      activeTab: (window) => {
        const handle = (window && this.windows.find((other) => other.window === window)) || this.focused()
        return handle?.tabs.active ? handle.tabs.contentsFor(handle.tabs.active.id) : undefined
      },
      activate: (id) => this.focused()?.send('extensions:activate', id),
      prepareView: (contents) => {
        const handle = this.focused() ?? this.browser()
        attachShortcuts(contents, handle.actions)
        attachPageMenu(contents, handle.actions, handle.window, () => [])
      },
      raiseOverlay: (window) => this.windows.find((handle) => handle.window === window)?.raiseOverlay(),
      openSettings: () => this.browser().actions.openPage('settings', 'extensions'),
      onSummary: (summary) => this.broadcast('extensions:changed', summary),
      onPanel: (state, window) => this.windows.find((handle) => handle.window === window)?.send('extensions:panel', state),
      onLoaded: (id, newTabPage) => this.windows.forEach((handle) => handle.tabs.extensionReady(id, newTabPage))
    })
    this.blocker = new SiteBlocker(settings, kv, {
      ready: () => aiStore.status().ready,
      disabled: (host) => aiStore.disabledHosts().includes(host),
      complete: (system, user) => backgroundAi.complete(system, user)
    })
    this.privacy = new PrivacyService(settings, kv, {
      onBlocked: (id, url) => {
        this.privacyStats?.noteBlocked(url)
        this.windows.forEach((handle) => handle.tabs.noteBlocked(id, url))
      },
      screen: (url, contents): string | null | Promise<string | null> => (this.ownerOf(contents) || this.extraPages.has(contents) ? this.blocker.screen(url) : null),
      onScreenedOut: (url, reason, contents) => {
        this.study?.noteDistraction(url)
        // Only a tab can show the block page, as it's an sc:// page that needs the tab's bridge.
        const elsewhere = this.extraPages.get(contents)
        if (elsewhere) return elsewhere(url)
        void contents.loadURL(this.blocker.pageFor(url, reason)).catch(() => undefined)
      },
      isTab: (contents): boolean => !!this.ownerOf(contents),
      onPdf: (url, contents) => {
        if (!isPrivate) history.recordVisit(url)
        void contents.loadURL(pdfPageUrl(url)).catch(() => undefined)
      },
      onChanged: () => this.broadcast('privacy:changed', this.privacy.offHosts())
    })
    this.privacyStats = isPrivate ? null : new PrivacyStats(kv)
    onBannerRejected(() => this.privacyStats?.noteBanner())
    app.on('will-quit', () => this.privacyStats?.destroy())
    this.downloads = new DownloadManager(services.downloads, settings, (progress) => this.broadcast('downloads:progress', progress), {
      // The window in front shows it: its button appears, and its panel opens.
      started: () => (this.focused() ?? this.browser()).send('downloads:started'),
      changed: () => this.windows.forEach((handle) => handle.refreshDownloads?.()),
      finished: (info) => (this.focused() ?? this.browser()).downloadFinished?.(info)
    })
    onQuitting(() => this.downloads.stop())
    this.prepareSession(session.defaultSession)

    const vault: KeyVault = {
      encrypt: async (value) => {
        if (!(await safeStorage.isAsyncEncryptionAvailable())) throw new Error("This system can't store this securely yet.")
        return (await safeStorage.encryptStringAsync(value)).toString('base64')
      },
      decrypt: async (value) => (await safeStorage.decryptStringAsync(Buffer.from(value, 'base64'))).result
    }
    this.sync = new SyncService({
      kv,
      settings,
      history,
      bookmarks,
      vault,
      basePath: `${app.getPath('userData')}/sync-base.json`,
      onBookmarksChanged: () => this.publishBookmarks(),
      deviceName: () => hostname().replace(/\.local$/, '') || 'Another computer',
      // In the window in front, in the background, with a note saying where they came from.
      openSent: (sent) => {
        const handle = this.browser()
        for (const tab of sent) if (/^https?:/i.test(tab.url)) handle.tabs.create(tab.url, { activate: false })
        handle.actions.notify(sent.length === 1 ? `${sent[0]!.from} sent you “${sent[0]!.title || sent[0]!.url}”` : `${sent.length} tabs arrived from ${sent[0]!.from}`)
      }
    })
    this.vpn = new VpnService({
      kv,
      vault,
      corePath: () => xrayPath(process.resourcesPath, app.getAppPath(), app.isPackaged),
      autoFastest: () => settings.get().vpnAutoFastest,
      route: () => ({ scope: settings.get().vpnScope, method: settings.get().vpnMethod }),
      failover: () => settings.get().vpnFailover,
      setMethod: (vpnMethod) => settings.set({ vpnMethod }),
      readToggle: async () => {
        // Through the default session first, so it still gets there where only the VPN can reach GitHub.
        const url = process.env.SCB_E2E ? process.env.SCB_VPN_TOGGLE_URL : TUN_TOGGLE_URL
        if (!url) return null
        const address = `${url}?t=${Date.now()}`
        const options = { headers: { 'cache-control': 'no-cache' }, signal: AbortSignal.timeout(5_000) }
        // The VPN's own servers may be what's down, so a failed try goes again outside the VPN.
        const response = await session.defaultSession.fetch(address, options).catch(() => fetch(address, options))
        return response.ok ? readTunToggle(await response.text()) : null
      },
      systemProxy: systemProxyFor(),
      tun: tunnelFor(),
      applyProxy: async (rules) => {
        this.proxyRules = rules
        // The assistant and the updater have their own sessions, and their requests should take the same route as tabs.
        for (const target of this.routedSessions()) {
          await this.applySessionProxy(target)
          await target.closeAllConnections()
        }
        // WebRTC would otherwise reveal the real address by skipping the proxy.
        const policy = rules ? 'disable_non_proxied_udp' : 'default'
        for (const contents of this.allContents()) contents.setWebRTCIPHandlingPolicy(policy)
      },
      probeTarget: probeTarget(),
      // Node's own fetch follows the computer's routes rather than the browser's proxy, which is the point.
      traceIp: async () => {
        const url = process.env.SCB_E2E ? process.env.SCB_IP_TRACE_URL : IP_TRACE_URL
        if (!url) return null
        const response = await fetch(url, { signal: AbortSignal.timeout(5_000) })
        return response.ok ? parseTraceIp(await response.text()) : null
      },
      fetchText: async (url) => {
        const response = await net.fetch(url)
        if (!response.ok) throw new Error(`The subscription answered with error ${response.status}.`)
        return response.text()
      },
      installed: () => settings.get().vpnInstalled,
      onChange: () => this.broadcast('vpn:changed', this.vpn.summary())
    })
    // Asked to always connect, nothing goes out until it has.
    if (settings.get().vpnAutoConnect && settings.get().vpnInstalled && !isPrivate) void this.vpn.holdPages().then(() => this.vpn.connectAtStart())

    let extensionDisplay = settings.get().extensionDisplay
    let bypassInUse = JSON.stringify([settings.get().vpnBypass, settings.get().vpnDirectContainers])
    let vpnInstalled = settings.get().vpnInstalled
    this.unsubscribe.push(
      // "Remove VPN" from anywhere (Settings, sc://vpn, the palette) stops Xray and the tunnel at once.
      settings.subscribe((next) => {
        if (next.vpnInstalled === vpnInstalled) return
        vpnInstalled = next.vpnInstalled
        if (vpnInstalled) this.vpn.install()
        else void this.vpn.uninstall(false)
      }),
      settings.subscribe((next) => {
        const wanted = JSON.stringify([next.vpnBypass, next.vpnDirectContainers])
        if (wanted === bypassInUse) return
        bypassInUse = wanted
        if (!this.proxyRules) return
        for (const target of this.routedSessions()) void this.applySessionProxy(target).then(() => target.closeAllConnections())
      }),
      settings.subscribe((next) => {
        this.broadcast('settings:changed', next)
        if (next.extensionDisplay !== extensionDisplay) {
          extensionDisplay = next.extensionDisplay
          this.extensions.displayChanged()
        }
        const key = `${next.spellCheck}:${next.spellLanguage}`
        if (key !== this.spellingKey) this.prepared.forEach((target) => this.applySpelling(target))
        this.spellingKey = key
      }),
      aiStore.subscribe(() => this.broadcast('ai:changed', aiStore.status()))
    )

    this.passwords = new PasswordVault({
      kv,
      available: !isPrivate,
      device: isPrivate ? undefined : vault,
      lockMinutes: () => settings.get().passwordLockMinutes,
      onChange: () => {
        this.broadcast('passwords:changed', this.passwords.state())
        this.windows.forEach((handle) => handle.passwordsChanged())
      }
    })
    powerMonitor.on('lock-screen', this.lockPasswords)
    powerMonitor.on('suspend', this.lockPasswords)

    this.syncFirst = setTimeout(() => void this.sync.run(), SYNC_FIRST_MS)
    this.syncTimer = setInterval(() => void this.sync.run(), SYNC_EVERY_MS)
    let installing = false
    this.updates = new UpdateService(
      settings,
      (state) => {
        this.broadcast('updates:changed', state)
        // Pages draw above the browser's interface, so they step aside for the update screen.
        const now = state.phase === 'installing'
        if (now !== installing) this.windows.forEach((handle) => handle.hidePages(now))
        installing = now
      },
      isPrivate ? undefined : kv
    )
    this.updates.start()
    app.on('before-quit', () => {
      this.quitting = true
      // Cookies are written in batches; a quick quit could lose the last sign-in.
      for (const target of this.prepared) void target.cookies.flushStore().catch(() => undefined)
    })
    if (!isPrivate) this.forgetOnClose()
    this.archive = new TabArchive(kv, () => undefined)
    this.closedGroups = new ClosedGroups(kv)
    this.tabSets = new ClosedGroups(kv, 'tabs:saved-sets')
    const applyDns = ({ secureDns }: AppSettings) => {
      const url = SECURE_DNS[secureDns].url
      app.configureHostResolver(url ? { secureDnsMode: 'secure', secureDnsServers: [url] } : { secureDnsMode: 'automatic', secureDnsServers: [] })
    }
    this.pageExtras()
    // Reader view's text settings: pages drawn from now on take them, and open ones are drawn again.
    setReaderStyle(settings.get().readerStyle)
    let lastReader = settings.get().readerStyle
    settings.subscribe((next) => {
      if (next.readerStyle === lastReader) return
      lastReader = next.readerStyle
      setReaderStyle(next.readerStyle)
      for (const handle of this.windows) for (const contents of handle.tabs.allContents()) if (isReaderUrl(contents.getURL())) contents.reload()
    })
    // The person's own keyboard shortcuts, kept for the whole process like the rest of the settings.
    setShortcutOverrides(settings.get().shortcuts)
    let lastShortcuts = settings.get().shortcuts
    settings.subscribe((next) => {
      if (next.shortcuts === lastShortcuts) return
      lastShortcuts = next.shortcuts
      setShortcutOverrides(next.shortcuts)
    })
    let lastDns = settings.get().secureDns
    if (lastDns !== 'default') applyDns(settings.get())
    settings.subscribe((next) => {
      if (next.secureDns === lastDns) return
      lastDns = next.secureDns
      applyDns(next)
    })
    this.highlights = isPrivate ? null : new HighlightStore(kv)
    this.readingList = isPrivate ? null : new ReadingList(kv)
    this.miniApps = new MiniApps(kv)
    this.projects = new ProjectsStore(kv)
    this.watcher = isPrivate
      ? null
      : new PageWatcher(kv, {
          onChange: () => undefined,
          summarise: async (watch, added, removed) => {
            if (!aiStore.status().ready || aiStore.disabledHosts().includes(new URL(watch.url).host)) return null
            return (await backgroundAi.complete(WATCH_SUMMARY_PROMPT, watchSummaryMessage(watch.title, added, removed))).trim() || null
          },
          openTab: (url) => {
            const { tabs, window } = this.browser()
            tabs.create(url)
            window.show()
            window.focus()
          }
        })
    onQuitting(() => this.watcher?.destroy())
    this.onboarding = new Onboarding(kv)
    this.briefs = isPrivate
      ? null
      : new BriefService({
          kv,
          hosted: () => backgroundAi.chatIsHosted(),
          write: (system, user, maxTokens) => backgroundAi.write(system, user, maxTokens),
          search: (query, options) => webContext(query, (url) => URL.canParse(url) && aiStore.disabledHosts().includes(new URL(url).host), options),
          online: () => net.isOnline(),
          readingPages: async (read) => {
            const off = (url: string) => URL.canParse(url) && aiStore.disabledHosts().includes(new URL(url).host)
            const unread = (this.readingList?.list() ?? []).filter((item) => item.readAt === null).toSorted((a, b) => b.addedAt - a.addedAt)
            if (unread.length === 0) return []
            const pages = (await Promise.all(unread.filter((item) => !off(item.url)).slice(0, read).map((item) => readResult({ url: item.url, title: item.title })))).filter((page) => page !== null)
            const list = { title: 'My unread reading list', url: 'sc://reading/', text: unread.slice(0, 40).map((item, i) => `${i + 1}. ${item.title || item.url}\n${item.url}${item.summary ? `\nSummary: ${item.summary.slice(0, 500)}` : ''}`).join('\n\n') }
            return [...pages, list]
          },
          focusWeek: () => this.study?.weekText() ?? null,
          onChange: (summary) => this.broadcast('briefs:changed', summary),
          onReady: (issue, startup) => this.briefReady(issue.id, issue.title, startup)
        })
    onQuitting(() => this.briefs?.destroy())
    this.snoozed = isPrivate
      ? null
      : new SnoozeService({
          kv,
          wake: (tab) => {
            const handle = this.lastFocused
            if (!handle || handle.window.isDestroyed()) return false
            const id = handle.tabs.create(tab.url, { activate: false, container: tab.container })
            if (tab.group && typeof id === 'number') handle.tabs.setGroup([id], tab.group)
            handle.actions.notify(tab.group ? `Back from snooze into “${tab.group}”` : `Back from snooze: ${tab.title || tab.url}`)
            return true
          }
        })
    onQuitting(() => this.snoozed?.destroy())
    this.study = isPrivate
      ? null
      : new StudyService({
          kv,
          idleSeconds: () => powerMonitor.getSystemIdleTime(),
          focusMode: () => settings.get().focusMode,
          setFocusMode: (focusMode) => settings.set({ focusMode, focusUntil: 0, focusBreakUntil: 0, studyRound: 0 }),
          onChange: (summary) => this.broadcast('study:changed', summary),
          notify: (text) => this.focused()?.actions.notify(text),
          sound: (sound, volume) => this.focused()?.send('study:sound', { sound, volume })
        })
    onQuitting(() => this.study?.destroy())
    const stopSaver = startMemorySaver({
      enabled: () => settings.get().memorySaver,
      // On Linux `free` leaves out memory the system can hand back at once (disk cache), so it reads as
      // nearly full on a healthy computer. `available` is the real figure there.
      memory: () => {
        const info = process.getSystemMemoryInfo()
        return { total: info.total, free: typeof info.available === 'number' && info.available > 0 ? info.available : info.free }
      },
      // The oldest tabs of all windows count together, a couple at a time.
      sleepOldest: (count, minIdleMs) => {
        let slept = 0
        for (const handle of this.windows) if (slept < count) slept += handle.tabs.sleepOldest(count - slept, minIdleMs)
        return slept
      }
    })
    app.on('will-quit', stopSaver)
    const say = (text: string) => this.focused()?.actions.notify(text)
    const stopFocus = startFocusTimer(settings, () => say('Focus session over. Focus Mode is off.'), undefined, (event) =>
      say(
        event.kind === 'break'
          ? `Round ${event.round} of ${event.rounds} done. Take a ${STUDY_BREAK_MINUTES}-minute break.`
          : event.kind === 'round'
            ? `Break over. Round ${event.round} of ${event.rounds}: ${STUDY_FOCUS_MINUTES} minutes of focus.`
            : `Study session done: ${event.rounds} rounds. Nice work.`
      )
    )
    app.on('will-quit', stopFocus)
    const stopSchedules = this.startWorkspaceSchedules()
    const stopRoutines = this.startRoutines(settings)
    // On `quit`, not `will-quit`: app.exit (the smoke test's way out) skips will-quit but still
    // closes the database on quit, and a check due a few seconds after start would then read it.
    app.on('quit', () => {
      stopSchedules()
      stopRoutines()
    })
    // How far down pages on the reading list have been read, from tabs showing them.
    const readingTimer = setInterval(() => {
      if (!this.readingList) return
      void this.readingList.noteProgress(this.windows.flatMap((handle) => (handle.kind === 'browser' ? handle.tabs.allContents() : [])))
    }, READING_PROGRESS_MS)
    readingTimer.unref?.()
    onQuitting(() => clearInterval(readingTimer))
  }

  /**
   * Routines open a saved tab set at their time on their days, in the first browser window,
   * switching to their workspace first. One missed while scTerra was closed runs if it's opened
   * within a few hours; each runs once a day.
   */
  private startRoutines(settings: { get(): AppSettings; set(patch: Partial<AppSettings>): void }): () => void {
    const check = () => {
      const handle = this.windows.find((one) => one.kind === 'browser')
      if (!handle) return
      const now = new Date()
      const { routines } = settings.get()
      const due = routines.filter((routine) => routineDue(routine, now))
      if (due.length === 0) return
      settings.set({ routines: routines.map((routine) => (due.includes(routine) ? routineRan(routine, now) : routine)) })
      for (const routine of due) {
        const set = this.tabSets.list().find((candidate) => candidate.id === routine.setId)
        if (!set) continue
        if (routine.workspace && handle.tabs.workspaceList().some((one) => one.id === routine.workspace)) handle.tabs.switchWorkspace(routine.workspace)
        const ids = handle.tabs.openGroup(set.name, set.tabs)
        if (set.split && ids.length === 2) handle.tabs.startSplit(ids[1]!)
        if (ids[0] !== undefined) handle.tabs.activate(ids[0])
        handle.actions.notify(`Opened ${set.name}: ${routineLabel(routine)}`)
      }
    }
    const timer = setInterval(check, 30_000)
    const soon = setTimeout(check, 5_000)
    timer.unref?.()
    soon.unref?.()
    return () => {
      clearInterval(timer)
      clearTimeout(soon)
    }
  }

  /**
   * Workspaces with hours switch every browser window to themselves as their hours begin, and back
   * to the first workspace as they end, if they're still the open one. Only the moment of change
   * counts, so switching by hand in between is left alone.
   */
  private startWorkspaceSchedules(): () => void {
    let inside = new Set<string>()
    let first = true
    const check = () => {
      const now = new Date()
      const scheduled = this.savedWorkspaces().filter((workspace) => workspace.schedule)
      const current = new Set(scheduled.filter((workspace) => workspaceScheduledNow(workspace.schedule!, now)).map((workspace) => workspace.id))
      const started = scheduled.find((workspace) => current.has(workspace.id) && !inside.has(workspace.id))
      const ended = scheduled.filter((workspace) => inside.has(workspace.id) && !current.has(workspace.id))
      for (const handle of this.windows) {
        if (handle.kind !== 'browser') continue
        for (const workspace of ended) if (handle.tabs.workspace.id === workspace.id && !started) handle.tabs.switchWorkspace(DEFAULT_WORKSPACE.id)
        if (started && handle.tabs.workspace.id !== started.id) {
          handle.tabs.switchWorkspace(started.id)
          if (!first) handle.actions.notify(`Switched to ${started.name}: ${workspaceScheduleLabel(started.schedule!)}`)
        }
      }
      // A window that isn't open yet at the start gets its turn on the next check.
      if (this.windows.length > 0) {
        inside = current
        first = false
      }
    }
    const timer = setInterval(check, 30_000)
    const soon = setTimeout(check, 3_000)
    timer.unref?.()
    soon.unref?.()
    return () => {
      clearInterval(timer)
      clearTimeout(soon)
    }
  }

  /** Clears what this computer remembers about a site, then reloads its open tabs so they start fresh. */
  async forgetSite(base: string): Promise<void> {
    await forgetSite(base, this.services)
    for (const handle of this.windows) {
      for (const contents of handle.tabs.allContents()) {
        const url = contents.getURL()
        if (/^https?:/.test(url) && URL.canParse(url) && belongsToSite(new URL(url).hostname, base)) contents.reload()
      }
    }
  }

  /** Sites from "forget when its last tab closes" that have had a tab open since they were last cleared. */
  private forgettableOpen = new Set<string>()

  /**
   * Clears a site's cookies and site data once no tab is left on it, for the sites the person asked
   * this of. Checked whenever tabs change, so a tab that leaves the site counts as well as one closing.
   */
  forgetClosedSites(): void {
    const listed = this.services.settings.get().forgetOnTabsClose
    if (listed.length === 0 && this.forgettableOpen.size === 0) return
    const hosts = this.windows.flatMap((handle) => handle.tabs.allUrls().flatMap((url) => (/^https?:/.test(url) && URL.canParse(url) ? [new URL(url).hostname] : [])))
    for (const base of listed) {
      if (hosts.some((host) => belongsToSite(host, base))) this.forgettableOpen.add(base)
      else if (this.forgettableOpen.delete(base)) void Promise.all(siteSessions().map((target) => clearSiteStorage(target, base, []))).catch(() => undefined)
    }
    // Taken off the list while open: nothing to clear later.
    for (const base of this.forgettableOpen) if (!listed.includes(base)) this.forgettableOpen.delete(base)
  }

  /**
   * Sites the person asked to be forgotten each time. Cleared as scTerra quits, after its windows
   * have gone, and again at the next start in case quitting was cut short by a crash or power cut.
   */
  private forgetOnClose(): void {
    const { settings, history } = this.services
    const clear = (withHistory: boolean) => {
      const sites = settings.get().forgetOnClose
      const origins = withHistory ? sites.map((base) => history.forgetSite(base)) : sites.map(() => [])
      return Promise.all(sites.flatMap((base, i) => siteSessions().map((target) => clearSiteStorage(target, base, origins[i]!))))
    }
    if (settings.get().forgetOnClose.length > 0) void clear(true)
    let cleared = false
    app.on('will-quit', (event) => {
      if (cleared || settings.get().forgetOnClose.length === 0) return
      cleared = true
      event.preventDefault()
      // Never holds quitting up for long: what's left is cleared at the next start.
      void Promise.race([clear(true).catch(() => undefined), new Promise((resolve) => setTimeout(resolve, 4000))]).then(() => app.quit())
    })
  }

  openWindow(options: WindowOptions = {}): BrowserWindowHandle {
    // The first browser window of a run brings back the last session, even if an installed site's came before it.
    const isBrowser = options.kind !== 'app'
    const first = isBrowser && !this.browserOpened
    if (isBrowser) this.browserOpened = true
    return this.openWindowImpl(this, { ...options, first })
  }

  add(handle: BrowserWindowHandle): void {
    this.windows.push(handle)
    if (handle.kind === 'browser') {
      this.restorable.add(handle)
      this.lastFocused ??= handle
    }
    handle.window.on('focus', () => {
      if (handle.kind === 'browser') this.lastFocused = handle
    })
  }

  /**
   * What a website's preload asks as each page starts (Global Privacy Control, gestures, middle-click
   * scrolling), and what a gesture asks for. Only tabs are answered, and only with switches.
   */
  private pageExtras(): void {
    const { settings } = this.services
    // Light or dark for scTerra's own pages, which they set as data-theme (preload/theme.ts):
    // pages don't see prefers-color-scheme follow the theme setting in Electron 45 on Linux.
    ipcMain.on('ui:dark', (event) => {
      event.returnValue = nativeTheme.shouldUseDarkColors
    })
    nativeTheme.on('updated', () => {
      const dark = nativeTheme.shouldUseDarkColors
      for (const contents of allContents.getAllWebContents()) if (!contents.isDestroyed()) contents.send('ui:dark', dark)
    })
    ipcMain.on('page:prefs', (event, address: unknown) => {
      // As a page starts, the tab can still report the page it's leaving, so the page's own address is
      // used for per-site choices (from its main frame, the one the preload runs in).
      const url = typeof address === 'string' && address.length < 8192 && /^(https?|file):/i.test(address) && event.senderFrame === event.sender.mainFrame ? address : event.sender.getURL()
      const prefs: PagePrefs | null = this.ownerOf(event.sender)
        ? {
            globalPrivacyControl: settings.get().globalPrivacyControl,
            mouseGestures: settings.get().mouseGestures,
            middleClickScroll: settings.get().middleClickScroll,
            protectedContent: settings.get().protectedContent && !siteBlocks(settings.get().siteContent, url, 'drm'),
            blockAutoplay: autoplayBlocked(settings.get().siteAutoplay, url, settings.get().blockAutoplay)
          }
        : null
      event.returnValue = prefs
    })
    // A site making a notification, which it has the permission for: listed, and held back during
    // Do not disturb (the page gets a stand-in that never shows).
    ipcMain.on('page:notification', (event, title: unknown, body: unknown) => {
      const owner = this.ownerOf(event.sender)
      if (!owner) return void (event.returnValue = false)
      const { notificationQuiet, focusMode, focusUntil } = settings.get()
      const hold = holdNotification(notificationQuiet, focusMode || focusUntil > Date.now())
      event.returnValue = this.notifications.record({ url: event.sender.getURL(), title, body, tabId: owner.tabs.tabIdFor(event.sender) ?? null, hold })
    })
    ipcMain.on('page:gesture', (event, action: unknown) => {
      const owner = this.ownerOf(event.sender)
      const id = owner?.tabs.tabIdFor(event.sender)
      if (!owner || id == null || !isGestureAction(action) || !settings.get().mouseGestures) return
      const { tabs } = owner
      if (action === 'back') tabs.back(id)
      else if (action === 'forward') tabs.forward(id)
      else if (action === 'reload') tabs.reload(id)
      else if (action === 'close') tabs.close(id)
      else if (action === 'new-tab') tabs.create()
      else if (action === 'reopen') tabs.reopenClosed()
    })
    // A right click held back to see if it was a gesture: the page's menu opens where it was.
    ipcMain.on('page:context-menu', (event, x: unknown, y: unknown) => {
      const contents = event.sender
      if (!this.ownerOf(contents) || typeof x !== 'number' || typeof y !== 'number' || !Number.isFinite(x) || !Number.isFinite(y)) return
      const zoom = contents.getZoomFactor()
      const at = { x: Math.round(x * zoom), y: Math.round(y * zoom) }
      contents.sendInputEvent({ type: 'mouseDown', button: 'right', clickCount: 1, ...at })
      contents.sendInputEvent({ type: 'mouseUp', button: 'right', clickCount: 1, ...at })
    })
  }

  /** The window's `close` event: saves what should come back, which isn't a window closed by itself. */
  closing(handle: BrowserWindowHandle): void {
    if (handle.kind !== 'browser') return
    const others = [...this.restorable].filter((other) => other !== handle)
    if (!this.quitting && others.length > 0) this.restorable.delete(handle)
    this.saver.flush()
    // The windows go one at a time when quitting, and all of them have just been saved.
    if (this.quitting) this.saver.stop()
  }

  /** The window's `closed` event. The last one out shuts everything else down. */
  closed(handle: BrowserWindowHandle): void {
    this.windows.splice(this.windows.indexOf(handle), 1)
    this.restorable.delete(handle)
    this.extensions.windowClosed(handle.window)
    if (this.lastFocused === handle) this.lastFocused = this.windows.find((other) => other.kind === 'browser') ?? null
    if (this.windows.length === 0) this.shutDown()
  }

  private shutDown(): void {
    clearTimeout(this.syncFirst)
    clearInterval(this.syncTimer)
    this.sync.stop()
    this.updates.stop()
    this.vpn.stop()
    this.unsubscribe.forEach((stop) => stop())
    powerMonitor.off('lock-screen', this.lockPasswords)
    powerMonitor.off('suspend', this.lockPasswords)
    this.saver.stop()
    this.passwords.lock()
  }

  /** The browser window in use, if there's one open. */
  focused(): BrowserWindowHandle | null {
    return this.lastFocused
  }

  /** The browser window in use, opening one if only app windows are left. */
  browser(): BrowserWindowHandle {
    return this.lastFocused ?? this.openWindow()
  }

  /** Whether closing this window's last tab should close the window too. */
  otherBrowserWindowsOpen(): boolean {
    return this.windows.filter((handle) => handle.kind === 'browser').length > 1
  }

  /**
   * A brief is ready. Soon after scTerra opened, it opens in a tab, as that's what the person
   * opened scTerra to; later on, a notification says so. The toolbar and new tab show it either way.
   */
  private briefReady(id: string, title: string, startup: boolean): void {
    const url = `sc://briefs/#${id}`
    const handle = this.lastFocused
    if (startup && handle && this.briefs?.takeStartupBriefs()) {
      // Beside the open tab, never in place of it: the person may be typing there.
      handle.tabs.create(url, { activate: false, afterId: handle.tabs.active?.id })
      return
    }
    if (!this.briefs?.prefs().notify || !Notification.isSupported()) return
    const note = new Notification({ title: 'Your brief is ready', body: title, silent: false })
    note.on('click', () => {
      const { tabs, window } = this.browser()
      tabs.openInternal(url)
      window.show()
      window.focus()
    })
    note.show()
  }

  broadcast: Send = (channel, ...payload) => {
    for (const handle of this.windows) handle.send(channel, ...payload)
  }

  /**
   * Follows a citation: to its tab if that's still on the page, or else a new tab at the address,
   * which finds the words or the moment by itself as it loads.
   */
  openSource(source: { tabId: number | null; url: string }, target: CitationTarget): void {
    for (const handle of this.windows) {
      const contents = source.tabId === null ? undefined : handle.tabs.contentsFor(source.tabId)
      if (!contents || !samePage(contents.getURL(), source.url)) continue
      handle.tabs.activate(source.tabId!)
      handle.window.focus()
      void goToTarget(contents, target)
      return
    }
    // A sleeping tab has no page to look at yet, but still knows its address.
    for (const handle of this.windows) {
      const tab = source.tabId === null ? undefined : handle.tabs.snapshot().tabs.find((candidate) => candidate.id === source.tabId)
      if (!tab || !samePage(tab.url, source.url)) continue
      handle.tabs.activate(tab.id)
      handle.window.focus()
      const woken = handle.tabs.contentsFor(tab.id)
      if (woken) void goToTarget(woken, target)
      return
    }
    const { tabs, window } = this.focused() ?? this.browser()
    tabs.create(target.seconds !== null ? videoTimeUrl(source.url, target.seconds) : textFragmentUrl(source.url, target.quote), { afterId: tabs.active?.id })
    window.focus()
  }

  /** Screens a page that isn't a tab, handing anything blocked back to be opened as a tab. */
  watchPage(contents: WebContents, onBlocked: (url: string) => void): void {
    this.extraPages.set(contents, onBlocked)
  }

  ownerOf(contents: WebContents): BrowserWindowHandle | undefined {
    return this.windows.find((handle) => handle.tabs.owns(contents))
  }

  tabIdFor(contents: WebContents): TabId | null {
    return this.ownerOf(contents)?.tabs.tabIdFor(contents) ?? null
  }

  /** Tab ids are unique across windows. */
  contentsFor(id: TabId): WebContents | undefined {
    for (const { tabs } of this.windows) {
      const contents = tabs.contentsFor(id)
      if (contents) return contents
    }
    return undefined
  }

  allContents(): WebContents[] {
    return this.windows.flatMap((handle) => handle.tabs.allContents())
  }

  savedWorkspaces(): Workspace[] {
    const saved = this.services.kv.get(WORKSPACES_KEY)
    const list = Array.isArray(saved) ? saved.filter(isWorkspace) : []
    return list.some(({ id }) => id === DEFAULT_WORKSPACE.id) ? list : [DEFAULT_WORKSPACE, ...list]
  }

  storeWorkspaces(list: Workspace[]): void {
    this.services.kv.set(WORKSPACES_KEY, list)
    for (const { tabs } of this.windows) tabs.setWorkspaces(list)
  }

  /** Its tabs join each window's first workspace, so nothing disappears with it. */
  removeWorkspace(id: string): void {
    for (const { tabs } of this.windows) tabs.removeWorkspace(id)
    this.services.kv.set(WORKSPACES_KEY, this.windows[0]?.tabs.workspaceList() ?? this.savedWorkspaces().filter((workspace) => workspace.id !== id))
  }

  publishBookmarks(): void {
    const { bookmarks } = this.services
    this.broadcast('bookmarks:changed', bookmarks.list())
    this.broadcast('bookmark-groups:changed', bookmarks.groups())
    void this.fillMissingIcons()
  }

  needsIcon(url: string): boolean {
    return URL.canParse(url) && this.services.bookmarks.list().some((b) => URL.canParse(b.url) && new URL(b.url).host === new URL(url).host && !b.icon)
  }

  storeIcon(url: string, icon: string | null): void {
    if (!icon || this.windows.length === 0) return
    this.services.bookmarks.setIcon(new URL(url).host, icon)
    this.broadcast('bookmarks:changed', this.services.bookmarks.list())
  }

  /** Bookmarks added from elsewhere have never been visited, so ask each site for its icon once. */
  async fillMissingIcons(): Promise<void> {
    for (const { url, icon } of this.services.bookmarks.list()) {
      if (icon || !/^https?:/.test(url) || !URL.canParse(url) || this.triedIcons.has(new URL(url).host)) continue
      this.triedIcons.add(new URL(url).host)
      this.storeIcon(url, await fetchSiteIcon(session.defaultSession, url))
    }
  }

  prepareSession(target: Session): void {
    if (this.prepared.has(target)) return
    this.prepared.add(target)
    if (!isPrivate) keepSessionCookies(target, () => this.services.settings.get().keepSignIns)
    attachGoogleSignIn(target, () => this.services.settings.get().globalPrivacyControl)
    this.privacy.attach(target)
    watchCertificates(target)
    this.permissionService.attach(target)
    this.downloads.attach(target)
    this.applySpelling(target)
    void this.extensions.attach(target)
    // A container opened while the VPN is on joins it straight away.
    if (this.proxyRules) void this.applySessionProxy(target)
    if (target !== session.defaultSession) handleInternalPages(target)
  }

  /** Macs always use the system's own dictionaries, and only the switch applies there. */
  private applySpelling(target: Session): void {
    const { spellCheck, spellLanguage } = this.services.settings.get()
    // Automated tests must not reach the network, and dictionaries come from Google's servers.
    if (process.env.SCB_E2E) target.setSpellCheckerDictionaryDownloadURL('http://127.0.0.1:9/')
    // Choosing a language turns checking back on, so the switch has to come after it.
    if (process.platform === 'darwin') return target.setSpellCheckerEnabled(spellCheck)
    const available = target.availableSpellCheckerLanguages
    const wanted = [spellLanguage, ...app.getPreferredSystemLanguages()]
    const match = wanted
      .flatMap((code) => (code ? [code, code.split('-')[0]!] : []))
      .flatMap((code) => available.find((language) => language === code) ?? available.find((language) => language.startsWith(`${code}-`)) ?? [])
    target.setSpellCheckerLanguages([match[0] ?? 'en-US'])
    target.setSpellCheckerEnabled(spellCheck)
  }

  /** Every session whose requests follow the VPN. The updater's is made with the same options electron-updater uses. */
  private routedSessions(): Session[] {
    return [...this.prepared, session.fromPartition(AI_PARTITION), session.fromPartition(UPDATER_PARTITION, { cache: false })]
  }

  private applySessionProxy(target: Session): Promise<void> {
    // A container the person set to go direct skips the VPN; everything else takes it.
    // With the VPN off, sessions go back to the computer's own proxy settings rather than ignoring them.
    if (!this.proxyRules) return target.setProxy({ mode: 'system' })
    const direct = this.services.settings.get().vpnDirectContainers.some((id) => session.fromPartition(containerPartition(id)) === target)
    if (direct) return target.setProxy({ mode: 'direct' })
    // Tests serve pages from this computer, which Chromium would otherwise send direct.
    const proxyBypassRules = [...(process.env.SCB_E2E ? ['<-loopback>'] : []), bypassRules(this.services.settings.get().vpnBypass)].filter(Boolean).join(';')
    return target.setProxy({ mode: 'fixed_servers', proxyRules: this.proxyRules, proxyBypassRules })
  }
}

export type { BaseWindow }
