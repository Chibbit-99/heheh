import { useEffect, useRef, useState } from 'react'
import { cx, TooltipProvider } from '@scbrowser/ui'
import { AppWindowBar } from './components/AppWindowBar'
import { AssistantPanel, AssistantReport } from './components/AssistantPanel'
import { BookmarksBar } from './components/BookmarksBar'
import { ExtensionPanel } from './components/ExtensionPanel'
import { SidebarRail, SidebarSitePanel } from './components/SidebarSites'
import { FindBar } from './components/FindBar'
import { PageSlot } from './components/PageSlot'
import { TabStrip } from './components/TabStrip'
import { Toolbar } from './components/Toolbar'
import { UpdatingScreen } from './components/UpdatingScreen'
import { BookmarksSidebar, useVerticalBookmarks } from './components/VerticalBookmarks'
import { VerticalTabs } from './components/VerticalTabs'
import { connectApp, useApp } from './state/app'
import { connectAssistant } from './state/assistant'
import { connectOverlay, overlayTooltipHost } from './state/overlay'
import { connectTabs } from './state/tabs'
import { playChime } from './shared/chime'

/** An installed site's window, which only has the page and a slim bar above it. */
const isAppWindow = new URLSearchParams(location.search).get('window') === 'app'

export function App() {
  useEffect(connectTabs, [])
  useEffect(connectApp, [])
  useEffect(connectOverlay, [])
  useEffect(connectAssistant, [])
  useEffect(() => window.scb.on('study:sound', ({ sound, volume }) => playChime(sound, volume)), [])
  const vertical = useApp((s) => s.settings.tabLayout === 'vertical')
  const sideBookmarks = useVerticalBookmarks()
  const bookmarksDown = useApp((s) => s.settings.bookmarksLayout === 'vertical')
  const hideToolbar = useApp((s) => s.settings.toolbarAutoHide)

  if (isAppWindow) {
    return (
      <TooltipProvider host={overlayTooltipHost}>
        <UpdatingScreen />
        <div className="flex h-full flex-col">
          <AppWindowBar />
          <FindBar />
          <div className="flex min-h-0 flex-1">
            <PageSlot />
          </div>
        </div>
      </TooltipProvider>
    )
  }

  return (
    <TooltipProvider host={overlayTooltipHost}>
      <UpdatingScreen />
      <div className="flex h-full flex-col">
        {!vertical && <TabStrip />}
        {vertical && hideToolbar ? (
          <HidingToolbar bookmarks={!bookmarksDown} />
        ) : vertical ? (
          <>
            <Toolbar titleBar />
            {!bookmarksDown && <BookmarksBar />}
          </>
        ) : (
          // Under tabs across the top, the bar is the open tab's colour, so the two read as one.
          <div className="border-y border-border bg-surface">
            <Toolbar titleBar={false} />
            {!bookmarksDown && <BookmarksBar />}
          </div>
        )}
        <FindBar />
        <div className="flex min-h-0 flex-1">
          {vertical && <VerticalTabs />}
          {!vertical && sideBookmarks && <BookmarksSidebar />}
          <PageSlot />
          <AssistantReport />
          <AssistantPanel />
          <ExtensionPanel />
          <SidebarSitePanel />
          <SidebarRail />
        </div>
      </div>
    </TooltipProvider>
  )
}

/** How long the pointer may be away before a shown toolbar tucks away again. */
const TOOLBAR_HIDE_DELAY_MS = 450

/**
 * The toolbar that hides (Arc's and Zen's compact mode): a strip at the window's top brings it down,
 * as does Ctrl L, and it goes again once the pointer leaves and nothing in it has focus. The window's
 * own buttons move to the top of the sidebar, as they'd otherwise sit over the page.
 */
function HidingToolbar({ bookmarks }: { bookmarks: boolean }) {
  const [shown, setShown] = useState(false)
  const box = useRef<HTMLDivElement>(null)
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null)
  const hovering = useRef(false)
  const show = () => {
    if (timer.current) clearTimeout(timer.current)
    timer.current = null
    setShown(true)
  }
  const hideSoon = () => {
    if (timer.current) clearTimeout(timer.current)
    timer.current = setTimeout(() => {
      // Under the pointer, or typing an address, it stays.
      if (hovering.current || (box.current?.contains(document.activeElement) && document.hasFocus())) return
      setShown(false)
    }, TOOLBAR_HIDE_DELAY_MS)
  }
  useEffect(() => window.scb.on('ui:focus-omnibox', show), [])
  // The window's own buttons would sit over the page, so the sidebar has them instead while this is on.
  useEffect(() => {
    void window.scb.invoke('window:controls', false)
  }, [])
  useEffect(() => {
    // Clicking into the page takes focus from the browser's own view (a popup from the toolbar does too, with the pointer still on it).
    const away = () => !hovering.current && setShown(false)
    window.addEventListener('blur', away)
    return () => {
      window.removeEventListener('blur', away)
      if (timer.current) clearTimeout(timer.current)
      void window.scb.invoke('window:controls', true)
    }
  }, [])
  // Kept in place while away, folded to nothing, so Ctrl L can still reach the address bar.
  return (
    <>
      {!shown && <div aria-hidden data-testid="toolbar-edge" onMouseEnter={show} className="h-1.5 shrink-0 border-b border-border bg-bg" />}
      <div
        ref={box}
        data-testid="hiding-toolbar"
        onMouseEnter={() => {
          hovering.current = true
          show()
        }}
        onMouseLeave={() => {
          hovering.current = false
          hideSoon()
        }}
        onFocus={show}
        onBlur={hideSoon}
        className={cx('shrink-0', shown ? 'sc-toolbar-reveal' : 'h-0 overflow-hidden')}
      >
        <Toolbar titleBar />
        {bookmarks && <BookmarksBar />}
      </div>
    </>
  )
}
