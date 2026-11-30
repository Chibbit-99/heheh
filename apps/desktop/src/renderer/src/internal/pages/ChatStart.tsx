import { ArrowRight, BookOpenText, CalendarDays, Mail, MessageSquare, Scale } from 'lucide-react'
import { useEffect, useState, type ReactNode } from 'react'
import { calendarDaysBetween, isCodeChat, type ChatSummary } from '@scbrowser/shared'
import type { PickableTab } from '../../shared/TabPicker'

const hostOf = (url: string) => (URL.canParse(url) ? new URL(url).host.replace(/^www\./, '') || url : url)

/** By the clock on this computer. */
export function greeting(hour = new Date().getHours()): string {
  if (hour >= 5 && hour < 12) return 'Good morning'
  if (hour >= 12 && hour < 18) return 'Good afternoon'
  return 'Good evening'
}

const when = (time: number) => {
  const days = calendarDaysBetween(time, Date.now())
  return days === 0 ? 'Today' : days === 1 ? 'Yesterday' : new Date(time).toLocaleDateString(undefined, { day: 'numeric', month: 'short' })
}

/** Starters for an empty box, each a sentence to finish rather than a question sent for you. */
const STARTERS = [
  { icon: BookOpenText, label: 'Explain something simply', text: 'Explain this simply, as if to someone new to it: ' },
  { icon: CalendarDays, label: 'Plan my week', text: 'Help me plan my week. Here’s what I have on: ' },
  { icon: Mail, label: 'Write a reply', text: 'Write a short, polite reply to this message: ' },
  { icon: Scale, label: 'Compare two options', text: 'Compare these two options and tell me which suits me better: ' }
]

function Block({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section aria-label={title} className="flex min-w-0 flex-col gap-2">
      <h2 className="px-1 text-2xs font-semibold tracking-[0.06em] text-text-faint uppercase">{title}</h2>
      <ul className="flex flex-col divide-y divide-border overflow-hidden rounded-lg border border-border bg-surface">{children}</ul>
    </section>
  )
}

const rowClass = 'group flex h-11 w-full items-center gap-3 px-3 text-left transition-colors hover:bg-surface-hover focus-visible:bg-surface-hover focus-visible:outline-none'

/**
 * What the chat shows under its box before a conversation starts: the open tabs to ask about,
 * and the chats from before (or a few ways to start, when there are none). Real things to pick up,
 * so the page isn't a lone box on white.
 */
export function ChatStart({ chats, loadTabs, picked, onAskTab, onStarter }: { chats: ChatSummary[]; loadTabs: () => Promise<PickableTab[]>; /** Tabs already going with the message, which aren't offered again. */ picked: number[]; onAskTab: (tab: PickableTab, summarise: boolean) => void; onStarter: (text: string) => void }) {
  const [open, setOpen] = useState<PickableTab[]>([])
  useEffect(() => void loadTabs().then(setOpen), [loadTabs])
  const tabs = open.filter((tab) => /^https?:/i.test(tab.url) && !picked.includes(tab.id)).slice(-4).reverse()
  const recent = chats.filter((chat) => !isCodeChat(chat.id) && !chat.archived).slice(0, 4)
  const starters = (
    <Block title="Start with">
      {STARTERS.map(({ icon: Icon, label, text }) => (
        <li key={label}>
          <button type="button" className={rowClass} onClick={() => onStarter(text)}>
            <Icon aria-hidden size={14} strokeWidth={1.75} className="shrink-0 text-text-faint" />
            <span className="min-w-0 flex-1 truncate text-sm">{label}</span>
            <ArrowRight aria-hidden size={13} strokeWidth={1.75} className="shrink-0 text-text-faint opacity-0 transition-opacity group-hover:opacity-100" />
          </button>
        </li>
      ))}
    </Block>
  )
  // Nothing open and nothing said yet: just the ways to start, as tiles.
  if (tabs.length === 0 && recent.length === 0)
    return (
      <section aria-label="Start with" className="flex flex-col gap-2">
        <h2 className="px-1 text-2xs font-semibold tracking-[0.06em] text-text-faint uppercase">Start with</h2>
        <ul className="grid grid-cols-2 gap-2 max-[560px]:grid-cols-1">
          {STARTERS.map(({ icon: Icon, label, text }) => (
            <li key={label}>
              <button type="button" onClick={() => onStarter(text)} className="group flex h-12 w-full items-center gap-3 rounded-lg border border-border bg-surface px-3.5 text-left transition-colors hover:border-border-strong focus-visible:outline-2 focus-visible:outline-focus-ring">
                <Icon aria-hidden size={15} strokeWidth={1.75} className="shrink-0 text-text-muted" />
                <span className="min-w-0 flex-1 truncate text-sm">{label}</span>
                <ArrowRight aria-hidden size={13} strokeWidth={1.75} className="shrink-0 text-text-faint opacity-0 transition-opacity group-hover:opacity-100" />
              </button>
            </li>
          ))}
        </ul>
      </section>
    )
  return (
    <div className="grid grid-cols-2 gap-4 max-[760px]:grid-cols-1">
      {tabs.length > 0 ? (
        <Block title="Ask about a tab">
          {tabs.map((tab) => (
            <li key={tab.id} className="relative">
              <button type="button" className={rowClass} title="Add it to your message" onClick={() => onAskTab(tab, false)}>
                <span aria-hidden className="grid size-5 shrink-0 place-items-center rounded-sm bg-surface-active text-2xs font-semibold text-text-muted uppercase">
                  {(tab.title || hostOf(tab.url)).trim().charAt(0)}
                </span>
                <span className="flex min-w-0 flex-1 flex-col leading-tight">
                  <span className="truncate text-sm">{tab.title || hostOf(tab.url)}</span>
                  <span className="truncate text-2xs text-text-faint">{hostOf(tab.url)}</span>
                </span>
                {/* Room for the button over the row's end. */}
                <span aria-hidden className="w-18 shrink-0" />
              </button>
              <button
                type="button"
                aria-label={`Summarise ${tab.title || hostOf(tab.url)}`}
                onClick={() => onAskTab(tab, true)}
                className="absolute top-1/2 right-2 h-7 -translate-y-1/2 rounded-md px-2 text-xs text-text-muted opacity-0 transition-[opacity,background-color] hover:bg-surface-active hover:text-text focus-visible:opacity-100 [li:hover_&]:opacity-100"
              >
                Summarise
              </button>
            </li>
          ))}
        </Block>
      ) : (
        starters
      )}
      {recent.length > 0 ? (
        <Block title="Recent chats">
          {recent.map((chat) => (
            <li key={chat.id}>
              <a href={`sc://assistant/?chat=${encodeURIComponent(chat.id)}`} className={rowClass}>
                <MessageSquare aria-hidden size={14} strokeWidth={1.75} className="shrink-0 text-text-faint" />
                <span className="min-w-0 flex-1 truncate text-sm">{chat.name ?? chat.title}</span>
                <span className="shrink-0 text-2xs text-text-faint tabular-nums">{when(chat.updatedAt)}</span>
              </a>
            </li>
          ))}
        </Block>
      ) : (
        starters
      )}
    </div>
  )
}
