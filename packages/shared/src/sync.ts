import type { FolderEntry } from './library'
import type { Settings } from './settings'

export interface SyncStatus {
  /** The chosen folder, or null when sync is off. */
  folder: string | null
  lastSync: number | null
  error: string | null
  running: boolean
}

export interface SyncedVisit {
  title: string
  visitCount: number
  lastVisit: number
}

/** What travels between devices. Everything is encrypted before it reaches the folder. */
export interface SyncData {
  bookmarks: Record<string, string>
  history: Record<string, SyncedVisit>
  settings: Partial<Settings>
  /** Bookmark group names. Files written by older versions leave these two out. */
  groups?: Record<string, true>
  /** The group each bookmark is in, by address. */
  placements?: Record<string, string>
  /** The folder each folder sits inside, by name. */
  folders?: Record<string, string>
  /** The order of what's in each folder by name, and on the bar under '', as `orderKey`s. */
  order?: Record<string, string[]>
  /** Each device that syncs, by its own id, to send tabs to. */
  devices?: Record<string, SyncDevice>
  /** Tabs on their way to another device, by a random id. The device they're for opens them, then takes them out. */
  sent?: Record<string, SentTab>
}

export interface SyncDevice {
  name: string
  /** When it last synced. */
  seen: number
}

export interface SentTab {
  /** The device id it's for, and the name of the one it came from. */
  to: string
  from: string
  url: string
  title: string
  at: number
}

/** A tab sent and never opened (that device gone quiet) is dropped after this long. */
export const SENT_TAB_DAYS = 30
export const MAX_SENT_TABS = 100
/** Devices not seen for this long aren't offered under Send to. */
export const DEVICE_STALE_DAYS = 90

/** Other devices to send a tab to, most recently seen first. */
export function sendTargets(devices: Record<string, SyncDevice> | undefined, self: string, now = Date.now()): { id: string; name: string }[] {
  return Object.entries(devices ?? {})
    .filter(([id, device]) => id !== self && now - device.seen < DEVICE_STALE_DAYS * 86_400_000)
    .sort((a, b) => b[1].seen - a[1].seen)
    .map(([id, { name }]) => ({ id, name }))
}

/** How a bookmark or folder is named in a synced order: by address and by name, as ids differ between devices. */
export const orderKey = (entry: FolderEntry): string => (entry.kind === 'group' ? `f:${entry.item.name}` : `b:${entry.item.url}`)

/** Puts items in a synced order: the ones it names first, as it has them, then the rest as they were. */
export function inSyncedOrder<T>(items: readonly T[], keyOf: (item: T) => string, wanted: readonly string[]): T[] {
  const rank = new Map(wanted.map((key, index) => [key, index]))
  const at = (item: T) => rank.get(keyOf(item)) ?? Number.MAX_SAFE_INTEGER
  return items
    .map((item, index) => ({ item, index }))
    .sort((a, b) => at(a.item) - at(b.item) || a.index - b.index)
    .map(({ item }) => item)
}

export const EMPTY_SYNC: SyncData = { bookmarks: {}, history: {}, settings: {} }

/** These describe this computer, not the person. */
export const LOCAL_SETTINGS: (keyof Settings)[] = ['vpnInstalled', 'vpnFailover', 'secureDns', 'vpnScope', 'vpnMethod', 'vpnAutoConnect', 'vpnAutoFastest', 'assistantWidth', 'extensionPanelWidth', 'reportWidth', 'sidebarWidth', 'passwordLockMinutes', 'passwordOfferSave', 'downloadDir', 'verticalTabsCollapsed', 'syncHistory', 'crashReports', 'usageStats', 'focusMode', 'autoUpdate', 'performanceMode', 'devToolsWidth', 'passwordOfferLocked', 'sidebarSiteWidth', 'coderFolder', 'coderMode', 'coderSandbox', 'coderPanel', 'coderGithub', 'coderServer', 'coderServerPush', 'notesFolder', 'memorySaver', 'downloadRules', 'focusUntil', 'vpnDirectContainers', 'coderStatusLine']

export const MAX_SYNCED_HISTORY = 5000

const same = (a: unknown, b: unknown) => JSON.stringify(a) === JSON.stringify(b)

/**
 * Three-way merge: `base` is how things looked after the last sync, so something missing
 * from one side was deleted there rather than never seen. When both sides changed the same
 * entry, `resolve` picks the result; deleting wins over an edit.
 */
export function mergeEntries<T>(
  base: Record<string, T>,
  local: Record<string, T>,
  remote: Record<string, T>,
  resolve: (local: T, remote: T) => T = (a) => a
): Record<string, T> {
  const merged: Record<string, T> = {}
  for (const key of new Set([...Object.keys(local), ...Object.keys(remote)])) {
    const before = Object.hasOwn(base, key) ? base[key] : undefined
    const mine = Object.hasOwn(local, key) ? local[key] : undefined
    const theirs = Object.hasOwn(remote, key) ? remote[key] : undefined
    if (mine === undefined || theirs === undefined) {
      // Only on one side: new there, or deleted on the other side since the last sync.
      if (before === undefined) merged[key] = (mine ?? theirs)!
    } else if (same(mine, theirs) || same(theirs, before)) merged[key] = mine
    else if (same(mine, before)) merged[key] = theirs
    else merged[key] = resolve(mine, theirs)
  }
  return merged
}

const newestVisit = (a: SyncedVisit, b: SyncedVisit): SyncedVisit => ({
  title: (a.lastVisit >= b.lastVisit ? a.title : b.title) || a.title || b.title,
  visitCount: Math.max(a.visitCount, b.visitCount),
  lastVisit: Math.max(a.lastVisit, b.lastVisit)
})

/** Keeps the bundle to a sensible size by dropping the oldest visits. */
function recent(history: Record<string, SyncedVisit>): Record<string, SyncedVisit> {
  const entries = Object.entries(history)
  if (entries.length <= MAX_SYNCED_HISTORY) return history
  return Object.fromEntries(entries.sort(([, a], [, b]) => b.lastVisit - a.lastVisit).slice(0, MAX_SYNCED_HISTORY))
}

export function mergeSync(base: SyncData, local: SyncData, remote: SyncData): SyncData {
  // An older version rewrote the file without groups, which isn't the same as deleting them.
  const groups = remote.groups ? mergeEntries(base.groups ?? {}, local.groups ?? {}, remote.groups) : (local.groups ?? {})
  const placements = remote.placements ? mergeEntries(base.placements ?? {}, local.placements ?? {}, remote.placements) : (local.placements ?? {})
  const folders = remote.folders ? mergeEntries(base.folders ?? {}, local.folders ?? {}, remote.folders) : (local.folders ?? {})
  // When both devices reordered the same folder, this one's order stands.
  const order = remote.order ? mergeEntries(base.order ?? {}, local.order ?? {}, remote.order) : (local.order ?? {})
  return {
    groups,
    placements,
    folders,
    order,
    bookmarks: mergeEntries(base.bookmarks, local.bookmarks, remote.bookmarks),
    history: recent(mergeEntries(base.history, local.history, remote.history, newestVisit)),
    settings: mergeEntries(base.settings, local.settings, remote.settings) as Partial<Settings>,
    devices: mergeEntries(base.devices ?? {}, local.devices ?? {}, remote.devices ?? {}, (a, b) => (a.seen >= b.seen ? a : b)),
    sent: freshSent(mergeEntries(base.sent ?? {}, local.sent ?? {}, remote.sent ?? {}))
  }
}

/** Tabs still on their way: not too old, and not too many. */
function freshSent(sent: Record<string, SentTab>, now = Date.now()): Record<string, SentTab> {
  return Object.fromEntries(
    Object.entries(sent)
      .filter(([, tab]) => now - tab.at < SENT_TAB_DAYS * 86_400_000)
      .sort((a, b) => b[1].at - a[1].at)
      .slice(0, MAX_SENT_TABS)
  )
}
