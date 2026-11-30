import { Bot, Database, Gauge, Globe, Info, Keyboard, Palette, PanelsTopLeft, Puzzle, Search, Shield, SlidersHorizontal, type LucideIcon } from 'lucide-react'
import { useEffect, useState } from 'react'

/**
 * The pages of Settings, in order, each with a line saying what's on it. Kept apart so the sidebar
 * doesn't load the whole page to list them. Ids are addresses (sc://settings/#privacy), so they stay
 * put when a page's name changes.
 */
export const SETTINGS_GROUPS = [
  { id: 'browsing', title: 'General', icon: SlidersHorizontal, description: 'How scTerra starts, how pages open, downloads and spelling.' },
  { id: 'appearance', title: 'Appearance', icon: Palette, description: 'Theme, colours, page zoom and the new tab page.' },
  { id: 'tabs', title: 'Tabs and bookmarks', icon: PanelsTopLeft, description: 'Where tabs sit, how they behave, the bookmarks bar and the toolbar.' },
  { id: 'search', title: 'Search', icon: Search, description: 'The search engine, address bar suggestions and search keywords.' },
  { id: 'privacy', title: 'Privacy and security', icon: Shield, description: 'Tracking protection, clearing your data, and what scTerra sends.' },
  { id: 'sites', title: 'Site permissions', icon: Globe, description: 'What sites may do: notifications, pop-ups, camera, location and more.' },
  { id: 'performance', title: 'Performance', icon: Gauge, description: 'Memory, sleeping tabs and Performance Mode.' },
  { id: 'ai', title: 'AI', icon: Bot, description: 'The assistant, how it replies, and translation.' },
  { id: 'extensions', title: 'Extensions and apps', icon: Puzzle, description: 'Chrome extensions, sites installed as apps, and mini apps.' },
  { id: 'data', title: 'Your data', icon: Database, description: 'Sync, importing from another browser, profiles and backups.' },
  { id: 'keyboard', title: 'Keyboard shortcuts', icon: Keyboard, description: 'Every shortcut, and your own for any of them.' },
  { id: 'about', title: 'About', icon: Info, description: 'Version, updates and what’s new.' }
] as const satisfies readonly { id: string; title: string; icon: LucideIcon; description: string }[]

export type SettingsGroupId = (typeof SETTINGS_GROUPS)[number]['id']

const isGroup = (id: string): id is SettingsGroupId => SETTINGS_GROUPS.some((group) => group.id === id)

/** The open page of Settings, from the address's #fragment, like sc://settings/#privacy. */
export function currentSettingsGroup(): SettingsGroupId {
  // A part of a page can follow, like #privacy/clear-data.
  const id = decodeURIComponent(location.hash.slice(1)).toLowerCase().split('/')[0]!
  return isGroup(id) ? id : SETTINGS_GROUPS[0].id
}

export function useSettingsGroup(): SettingsGroupId {
  const [group, setGroup] = useState(currentSettingsGroup)
  useEffect(() => {
    const changed = () => setGroup(currentSettingsGroup())
    addEventListener('hashchange', changed)
    return () => removeEventListener('hashchange', changed)
  }, [])
  return group
}

const SEARCHING = 'sc-settings-searching'

/** Tells the sidebar whether Settings is showing search results rather than one page. */
export function announceSearching(searching: boolean) {
  dispatchEvent(new CustomEvent(SEARCHING, { detail: searching }))
}

export function useSettingsSearching(): boolean {
  const [searching, setSearching] = useState(false)
  useEffect(() => {
    const changed = (event: Event) => setSearching((event as CustomEvent<boolean>).detail)
    addEventListener(SEARCHING, changed)
    return () => removeEventListener(SEARCHING, changed)
  }, [])
  return searching
}

export function openSettingsGroup(id: SettingsGroupId) {
  // Replacing keeps Back for leaving Settings, rather than stepping through every page looked at.
  history.replaceState(null, '', `#${id}`)
  dispatchEvent(new HashChangeEvent('hashchange'))
  document.querySelector('main')?.scrollTo({ top: 0 })
}
