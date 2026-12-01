import { Fragment, useEffect, useLayoutEffect, useRef, useState } from 'react'
import { Button, cx, TooltipBubble } from '@scbrowser/ui'
import {
  EMPTY_OVERLAY,
  OVERLAY_MARGIN,
  PERMISSION_LABELS,
  PERMISSION_POPUP,
  POPUP_GAP,
  shortcutLabel,
  TOAST_POPUP,
  TOOLTIP_GAP,
  tooltipBox,
  TAB_PREVIEW,
  type TooltipState,
  type OverlayEvents,
  type PermissionPopupState
} from '@scbrowser/shared'
import { AnswerCard } from './AnswerCard'
import { AppLinkPrompt } from './AppLinkPrompt'
import { AuthPopup } from './AuthPopup'
import { PasswordPrompt } from './PasswordPrompt'
import { PasswordSuggest } from './PasswordSuggest'
import { BookmarkEditor } from './BookmarkEditor'
import { CleanupPopup } from './CleanupPopup'
import { CommandPalette } from './CommandPalette'
import { DownloadsPanel } from './DownloadsPanel'
import { ExtensionsPopup } from './ExtensionsPopup'
import { SuggestionList } from './SuggestionList'
import { TabSearch } from './TabSearch'
import { WorkspaceEditor } from './WorkspaceEditor'
import { SiteControls } from './SiteControls'
import { LinkPreviewCard } from './LinkPreviewCard'

type Payload = OverlayEvents['overlay:state']

export function OverlayApp() {
  const [{ state, origin }, setPayload] = useState<Payload>({ state: { ...EMPTY_OVERLAY, permission: null, palette: null, tabSearch: null, appLink: null, extensionsPopup: null, extensionFrame: null, accent: 'teal', performance: false, toast: null, bookmarkEditor: null, auth: null, passwordPrompt: null, passwordSuggest: null, cleanup: null, workspaceEditor: null, linkPreview: null, siteControls: null, downloads: null }, origin: { x: 0, y: 0 } })

  useEffect(() => window.scbOverlay.on('overlay:state', setPayload), [])

  // A tooltip must never get in the way: this view takes the pointer wherever it's drawn.
  useEffect(() => {
    const clear = () => void window.scbOverlay.invoke('overlay:tooltip-clear')
    window.addEventListener('pointermove', clear)
    return () => window.removeEventListener('pointermove', clear)
  }, [])

  const { omnibox, tooltip, permission, palette, tabSearch, appLink, extensionsPopup, extensionFrame, accent, performance, toast, bookmarkEditor, auth, passwordPrompt, passwordSuggest, cleanup, workspaceEditor, linkPreview, siteControls, downloads } = state

  useEffect(() => {
    document.documentElement.dataset.accent = accent
  }, [accent])
  useEffect(() => {
    document.documentElement.toggleAttribute('data-performance', performance)
  }, [performance])
  return (
    <>
      {omnibox && (omnibox.answer || omnibox.suggestions.length > 0) && (
        <div
          className="absolute"
          style={{
            left: omnibox.anchor.x - origin.x,
            top: omnibox.anchor.y + omnibox.anchor.height + POPUP_GAP - origin.y,
            width: omnibox.anchor.width
          }}
        >
          {omnibox.answer ? (
            <AnswerCard answer={omnibox.answer} />
          ) : (
            <SuggestionList
              suggestions={omnibox.suggestions}
              selectedIndex={omnibox.selectedIndex}
              query={omnibox.query}
              onPick={(index) => void window.scbOverlay.invoke('overlay:pick', index)}
            />
          )}
        </div>
      )}
      {palette && <CommandPalette x={palette.x - origin.x} y={palette.y - origin.y} recent={palette.recent ?? []} skills={palette.skills ?? []} hidden={palette.hidden ?? []} keys={palette.keys ?? {}} />}
      {tabSearch && <TabSearch rows={tabSearch.rows} putAway={tabSearch.putAway} x={tabSearch.x - origin.x} y={tabSearch.y - origin.y} />}
      {toast && (
        <div
          role="status"
          className={cx('sc-glass-strong absolute flex items-center gap-2 rounded-lg pl-3 shadow-3', toast.action ? 'pr-1.5' : 'sc-tooltip pr-3')}
          style={{ left: toast.x - origin.x, top: toast.y - origin.y, width: TOAST_POPUP.width, height: TOAST_POPUP.height }}
        >
          <span className="min-w-0 flex-1 truncate">{toast.text}</span>
          {toast.action && (
            <button type="button" onClick={() => void window.scbOverlay.invoke('overlay:toast-action')} className="h-7 shrink-0 rounded-md px-2.5 text-xs font-medium text-text transition-colors hover:bg-surface-hover">
              {toast.action}
            </button>
          )}
        </div>
      )}
      {bookmarkEditor && <BookmarkEditor key={bookmarkEditor.id} editor={bookmarkEditor} x={bookmarkEditor.x - origin.x} y={bookmarkEditor.y - origin.y} />}
      {linkPreview && <LinkPreviewCard preview={linkPreview} origin={origin} />}
      {permission && <PermissionPopup popup={permission} origin={origin} />}
      {passwordSuggest && <PasswordSuggest suggest={passwordSuggest} x={passwordSuggest.x - origin.x} y={passwordSuggest.y - origin.y} />}
      {passwordPrompt && <PasswordPrompt prompt={passwordPrompt} x={passwordPrompt.x - origin.x} y={passwordPrompt.y - origin.y} />}
      {extensionFrame && (
        <div
          aria-hidden
          className="absolute rounded-lg border border-border bg-surface shadow-3"
          style={{ left: extensionFrame.x - 1 - origin.x, top: extensionFrame.y - 1 - origin.y, width: extensionFrame.width + 2, height: extensionFrame.height + 2 }}
        />
      )}
      {downloads && <DownloadsPanel popup={downloads} x={downloads.x - origin.x} y={downloads.y - origin.y} />}
      {extensionsPopup && <ExtensionsPopup popup={extensionsPopup} x={extensionsPopup.x - origin.x} y={extensionsPopup.y - origin.y} />}
      {appLink && <AppLinkPrompt key={appLink.url} prompt={appLink} x={appLink.x - origin.x} y={appLink.y - origin.y} />}
      {auth && <AuthPopup key={auth.requestId} auth={auth} x={auth.x - origin.x} y={auth.y - origin.y} />}
      {cleanup && <CleanupPopup cleanup={cleanup} x={cleanup.x - origin.x} y={cleanup.y - origin.y} />}
      {siteControls && <SiteControls state={siteControls} x={siteControls.x - origin.x} y={siteControls.y - origin.y} />}
      {workspaceEditor && <WorkspaceEditor key={workspaceEditor.id ?? 'new'} editor={workspaceEditor} x={workspaceEditor.x - origin.x} y={workspaceEditor.y - origin.y} />}
      {tooltip && (tooltip.detail || tooltip.wrap || tooltip.placement === 'right') ? (
        <TooltipCard key={`${tooltip.label}:${tooltip.anchor.x}:${tooltip.anchor.y}`} tooltip={tooltip} origin={origin} />
      ) : tooltip && (
        <PlacedTooltip
          key={`${tooltip.label}:${tooltip.anchor.x}`}
          centerX={tooltip.anchor.x + tooltip.anchor.width / 2 - origin.x}
          top={tooltip.anchor.y + tooltip.anchor.height + TOOLTIP_GAP - origin.y}
          label={tooltip.label}
          shortcut={tooltip.shortcut}
        />
      )}
    </>
  )
}

function PermissionPopup({ popup, origin }: { popup: PermissionPopupState; origin: { x: number; y: number } }) {
  const { prompt, x, y } = popup
  const answer = (allow: boolean) => void window.scbOverlay.invoke('overlay:permission', prompt.requestId, allow)
  const wants = prompt.permissions.map((p) => PERMISSION_LABELS[p]).join(' and ')
  return (
    <div
      role="alertdialog"
      aria-label="Site permission"
      className="sc-glass-strong sc-tooltip absolute flex flex-col justify-between gap-3 rounded-lg p-3 shadow-3"
      style={{
        left: x + PERMISSION_POPUP.inset - origin.x,
        top: y + PERMISSION_POPUP.inset - origin.y,
        width: PERMISSION_POPUP.width,
        height: PERMISSION_POPUP.height
      }}
    >
      <p>
        <span className="block truncate font-medium">{new URL(prompt.origin).host}</span>
        <span className="text-text-muted">wants to {wants}</span>
      </p>
      <div className="flex justify-end gap-2">
        <Button onClick={() => answer(false)}>Block</Button>
        <Button variant="primary" onClick={() => answer(true)}>
          Allow
        </Button>
      </div>
    </div>
  )
}

/** Lets an address wrap after its slashes and other separators, rather than mid-word. */
function breakAtSlashes(address: string) {
  return address.split(/(?<=[/?&=#])/).map((part, index) => (
    <Fragment key={index}>
      {index > 0 && <wbr />}
      {part}
    </Fragment>
  ))
}

/**
 * A tooltip with more to say: a side tab's hover card (title, then site and memory) beside it, or
 * a whole address under the address bar. Sized as `tooltipBox` worked out, so the overlay fits it.
 */
function TooltipCard({ tooltip, origin }: { tooltip: TooltipState; origin: { x: number; y: number } }) {
  // The overlay is sized to exactly this box, so it goes where it was worked out to.
  const box = tooltipBox(tooltip)
  return (
    <div
      role="tooltip"
      className="sc-tooltip absolute flex flex-col justify-center rounded-md border border-border bg-surface px-3 py-1.5 text-xs leading-4 text-text shadow-2"
      style={{ left: box.x - origin.x, top: box.y - origin.y, width: box.width, height: box.height }}
    >
      {tooltip.image && (
        <img
          alt=""
          src={tooltip.image}
          className="mb-2 shrink-0 rounded-sm border border-border object-cover object-top"
          style={{ width: TAB_PREVIEW.width, height: TAB_PREVIEW.height }}
        />
      )}
      <span className={cx(tooltip.wrap ? '[overflow-wrap:anywhere]' : 'line-clamp-2 font-medium')}>{tooltip.wrap ? breakAtSlashes(tooltip.label) : tooltip.label}</span>
      {tooltip.detail && <span className="mt-1 truncate text-text-muted">{tooltip.detail}</span>}
    </div>
  )
}

/** Centres the tooltip under its anchor, nudged inwards if it would be cut off. */
function PlacedTooltip({ centerX, top, label, shortcut }: { centerX: number; top: number; label: string; shortcut?: string }) {
  const ref = useRef<HTMLDivElement>(null)
  const [left, setLeft] = useState<number | null>(null)

  useLayoutEffect(() => {
    const width = ref.current?.offsetWidth ?? 0
    const max = window.innerWidth - width - OVERLAY_MARGIN / 2
    setLeft(Math.max(OVERLAY_MARGIN / 2, Math.min(max, centerX - width / 2)))
  }, [centerX, label, shortcut])

  return (
    <div ref={ref} className="absolute" style={{ left: left ?? centerX, top, visibility: left === null ? 'hidden' : 'visible' }}>
      <TooltipBubble label={label} shortcut={shortcut && shortcutLabel(shortcut, window.scbOverlay.platform)} />
    </div>
  )
}
