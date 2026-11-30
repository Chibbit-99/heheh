import { BrushCleaning, Copy, Layers, Minus, PanelLeftClose, PanelLeftOpen, Plus, Search, Square, X } from 'lucide-react'
import { Fragment, useEffect, useMemo, useRef, useState } from 'react'
import { cx, IconButton } from '@scbrowser/ui'
import { sidebarBackground, treeFolds } from '@scbrowser/shared'
import { ResizeHandle } from '../shared/ResizeHandle'
import { useApp } from '../state/app'
import { useTabs } from '../state/tabs'
import { Tab } from './Tab'
import { TabGroupHeader } from './TabGroupHeader'
import { VerticalBookmarks, useVerticalBookmarks } from './VerticalBookmarks'
import { WorkspaceBar } from './WorkspaceBar'
import { SidebarTimer } from './SidebarTimer'
import { NowPlaying } from './NowPlaying'

const MIN_SIDEBAR = 180
const MAX_SIDEBAR = 480
/** How long the pointer may be away before a revealed sidebar hides again, so a quick slip past its edge doesn't close it. */
const HIDE_DELAY_MS = 350

/**
 * The sidebar that hides itself: a strip at the window's left edge (the page's own view would
 * swallow the pointer, so the strip is the browser's) reveals it, and leaving it, or clicking into
 * the page, hides it again.
 */
function useAutoHide(enabled: boolean): { shown: boolean; reveal: () => void; leave: () => void; stay: () => void } {
  const [shown, setShown] = useState(false)
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null)
  const clear = () => {
    if (timer.current) clearTimeout(timer.current)
    timer.current = null
  }
  useEffect(() => {
    if (!enabled) setShown(false)
    // A click in the page takes focus from the browser's own view.
    const hide = () => {
      clear()
      setShown(false)
    }
    window.addEventListener('blur', hide)
    return () => {
      window.removeEventListener('blur', hide)
      clear()
    }
  }, [enabled])
  return {
    shown: enabled ? shown : true,
    reveal: () => {
      clear()
      setShown(true)
    },
    leave: () => {
      clear()
      timer.current = setTimeout(() => setShown(false), HIDE_DELAY_MS)
    },
    stay: clear
  }
}

/**
 * The window's own buttons, at the top of the sidebar while the toolbar hides (the system's would sit
 * over the page). A Mac keeps its traffic lights, so the row only makes room for them. The row moves
 * the window when dragged.
 */
function WindowButtons({ rail }: { rail: boolean }) {
  const control = (action: 'minimize' | 'maximize' | 'close') => () => void window.scb.invoke('window:control', action)
  const [maximized, setMaximized] = useState(false)
  if (window.scb.platform === 'darwin') return <div aria-hidden className="sc-drag h-7 shrink-0" />
  const button = 'sc-no-drag grid size-6 place-items-center rounded-md text-text-muted transition-colors hover:bg-surface-hover hover:text-text'
  return (
    <div role="group" aria-label="Window" className={cx('sc-drag flex shrink-0 items-center gap-0.5 pb-1', rail ? 'flex-col' : 'h-7 justify-end')}>
      <button type="button" aria-label="Minimise window" className={button} onClick={control('minimize')}>
        <Minus aria-hidden size={13} strokeWidth={1.75} />
      </button>
      <button
        type="button"
        aria-label={maximized ? 'Restore window' : 'Maximise window'}
        className={button}
        onClick={() => {
          control('maximize')()
          setMaximized(!maximized)
        }}
      >
        {maximized ? <Copy aria-hidden size={11} strokeWidth={1.75} /> : <Square aria-hidden size={11} strokeWidth={1.75} />}
      </button>
      <button type="button" aria-label="Close window" className={cx(button, 'hover:bg-danger hover:text-on-accent')} onClick={control('close')}>
        <X aria-hidden size={13} strokeWidth={1.75} />
      </button>
    </div>
  )
}

export function VerticalTabs() {
  const tabs = useTabs((s) => s.tabs)
  const activeId = useTabs((s) => s.activeId)
  const splitIds = useTabs((s) => s.splitIds)
  // A narrow window has no room for titles, whatever the setting says.
  const compact = useApp((s) => s.compact)
  const collapsed = useApp((s) => s.settings.verticalTabsCollapsed) || compact
  const savedWidth = useApp((s) => s.settings.sidebarWidth)
  const [dragWidth, setDragWidth] = useState<number | null>(null)
  const [draggingId, setDraggingId] = useState<number | null>(null)
  const newTab = () => void window.scb.invoke('tabs:create')
  const searchTabs = () => void window.scb.invoke('tabs:search')
  const pinnedCount = tabs.filter((tab) => tab.pinned).length
  const toggle = () => void window.scb.invoke('settings:set', { verticalTabsCollapsed: !collapsed })
  const sideBookmarks = useVerticalBookmarks()
  const showTimer = useApp((s) => s.settings.sidebarTimer)
  const folded = useApp((s) => s.settings.collapsedTabGroups)
  const groupSize = (name: string) => tabs.filter((tab) => tab.group === name).length
  // The rail has no tree to fold, so everything shows there.
  const tabTree = useApp((s) => s.settings.tabTree)
  const folds = useMemo(() => (tabTree && !collapsed ? treeFolds(tabs) : null), [tabTree, collapsed, tabs])
  const autoHide = useApp((s) => s.settings.sidebarAutoHide)
  const color = useApp((s) => s.settings.sidebarColor)
  const peek = useAutoHide(autoHide)
  const hidingToolbar = useApp((s) => s.settings.toolbarAutoHide)
  const background = sidebarBackground(color)

  // Hidden, only a thin strip is left, which brings the sidebar out when the pointer reaches it.
  if (!peek.shown)
    return <div aria-hidden data-testid="sidebar-edge" onMouseEnter={peek.reveal} className="w-1.5 shrink-0 border-r border-border" style={background ? { background } : undefined} />

  return (
    <aside
      aria-label="Sidebar"
      onMouseEnter={autoHide ? peek.stay : undefined}
      onMouseLeave={autoHide ? peek.leave : undefined}
      className={cx(
        'relative flex shrink-0 flex-col gap-1 border-r border-border px-1.5 py-1.5 ease-out',
        collapsed && 'w-12',
        autoHide && 'sc-sidebar-reveal',
        dragWidth === null && 'transition-[width] duration-(--sc-duration-base)'
      )}
      style={{ ...(collapsed ? {} : { width: dragWidth ?? savedWidth }), ...(background ? { background } : {}) }}
    >
      {!collapsed && (
        <ResizeHandle
          label="Sidebar width"
          edge="right"
          width={dragWidth ?? savedWidth}
          min={MIN_SIDEBAR}
          max={MAX_SIDEBAR}
          onWidth={setDragWidth}
          onCommit={(sidebarWidth) => {
            void window.scb.invoke('settings:set', { sidebarWidth })
            setDragWidth(null)
          }}
          onDragging={(dragging) => void window.scb.invoke('layout:resizing', dragging)}
        />
      )}
      {hidingToolbar && <WindowButtons rail={collapsed} />}
      {sideBookmarks && <VerticalBookmarks rail={collapsed} />}
      <div
        role="tablist"
        aria-label="Tabs"
        aria-orientation="vertical"
        // Like Firefox, double-clicking the empty space opens a new tab.
        onDoubleClick={(e) => {
          if (e.target === e.currentTarget) void window.scb.invoke('tabs:create')
        }}
        className="sc-scroll-quiet flex min-h-0 flex-1 flex-col gap-px overflow-y-auto"
      >
        {/* Pinned tabs are tiles, a grid of the sites kept open, as Arc and Zen keep theirs. */}
        {pinnedCount > 0 && (
          <div className={cx('shrink-0', collapsed ? 'flex flex-col items-center gap-0.5 border-b border-border pb-1' : 'grid grid-cols-[repeat(auto-fill,minmax(2.75rem,1fr))] gap-1.5 pb-2')}>
            {tabs.slice(0, pinnedCount).map((tab, index) => (
              <Tab
                key={tab.id}
                tab={tab}
                index={index}
                active={tab.id === activeId}
                split={splitIds.includes(tab.id)}
                layout={collapsed ? 'rail' : 'vertical'}
                draggingId={draggingId}
                onDragState={setDraggingId}
              />
            ))}
          </div>
        )}
        {tabs.map((tab, index) => index < pinnedCount ? null : (
          <Fragment key={tab.id}>
            {tab.group !== (tabs[index - 1]?.group ?? null) &&
              (collapsed ? (
                <div aria-hidden className="mx-3 my-1 shrink-0 border-t border-border-strong" />
              ) : tab.group ? (
                <TabGroupHeader name={tab.group} count={groupSize(tab.group)} layout="vertical" />
              ) : (
                // Out of a group again: a hairline says so, without a heading to read.
                <div role="presentation" className="mx-2 my-1.5 shrink-0 border-t border-border" />
              ))}
            {/* A folded group or branch still shows its open tab, so the page in view is never hidden. */}
            {!(tab.group && folded.includes(tab.group) && tab.id !== activeId && !collapsed) && !(folds?.hidden.has(tab.id) && tab.id !== activeId) && <Tab
              tab={tab}
              index={index}
              active={tab.id === activeId}
              split={splitIds.includes(tab.id)}
              layout={collapsed ? 'rail' : 'vertical'}
              draggingId={draggingId}
              onDragState={setDraggingId}
              fold={folds?.parents.has(tab.id) ? { collapsed: !!tab.collapsed, count: folds.counts.get(tab.id) ?? 0 } : undefined}
              grouped={!!tab.group && !collapsed}
            />}
          </Fragment>
        ))}
        {collapsed ? (
          <IconButton label="New tab" shortcut="Ctrl T" className="size-9 self-center" onClick={newTab}>
            <Plus size={15} strokeWidth={1.75} />
          </IconButton>
        ) : (
          // Laid out like a tab, so the icon and text line up with the tabs above.
          <button
            type="button"
            onClick={newTab}
            className="flex h-8 w-full shrink-0 items-center gap-2 rounded-md px-2 text-text-muted transition-colors hover:bg-surface-hover hover:text-text"
          >
            <span className="grid size-5 shrink-0 place-items-center">
              <Plus aria-hidden size={15} strokeWidth={1.75} />
            </span>
            New tab
          </button>
        )}
      </div>
      <NowPlaying variant={collapsed ? 'rail' : 'sidebar'} />
      {showTimer && <SidebarTimer rail={collapsed} />}
      {collapsed && (
        <div className="shrink-0 self-center border-t border-border pt-1">
          <WorkspaceBar direction="column" showAdd />
        </div>
      )}
      {collapsed ? (
        <>
          <IconButton label="Search tabs" shortcut="Ctrl Shift E" className="size-9 self-center" onClick={searchTabs}>
            <Search size={15} strokeWidth={1.75} />
          </IconButton>
          {!compact && (
            <IconButton label="Expand tabs" className="size-9 self-center" onClick={toggle}>
              <PanelLeftOpen size={16} strokeWidth={1.75} />
            </IconButton>
          )}
        </>
      ) : (
        <div className="group/footer flex shrink-0 items-center gap-0.5 border-t border-border pt-1">
          <div className="min-w-0 flex-1">
            <WorkspaceBar direction="row" showAdd />
          </div>
          {/* The two less used ones stay out of sight until the pointer is here. */}
          <div className="flex items-center gap-0.5 opacity-0 transition-opacity group-focus-within/footer:opacity-100 group-hover/footer:opacity-100">
            <IconButton size="sm" label="Clean up tabs" onClick={() => void window.scb.invoke('tabs:cleanup')}>
              <BrushCleaning size={14} strokeWidth={1.75} />
            </IconButton>
            <IconButton size="sm" label="Organise tabs" onClick={() => void window.scb.invoke('tabs:organise')}>
              <Layers size={14} strokeWidth={1.75} />
            </IconButton>
          </div>
          <IconButton size="sm" label="Search tabs" shortcut="Ctrl Shift E" onClick={searchTabs}>
            <Search size={14} strokeWidth={1.75} />
          </IconButton>
          <IconButton size="sm" label="Collapse tabs" onClick={toggle}>
            <PanelLeftClose size={14} strokeWidth={1.75} />
          </IconButton>
        </div>
      )}
    </aside>
  )
}
