import { RotateCcw } from 'lucide-react'
import { createContext, useCallback, useContext, useEffect, useState, type ComponentProps, type ReactNode } from 'react'
import { cx, IconButton, Select } from '@scbrowser/ui'
import { isChangedSetting, type Settings } from '@scbrowser/shared'
import { ConfirmButton } from './ConfirmButton'

/** Fired when a search result's name is clicked: Settings leaves the search and shows it on its page. */
export const JUMP_TO_SETTING = 'sc-settings-jump'
export interface SettingJump {
  group: string
  label: string
}

/** The page a row is on, and how it tells the page which settings it holds (for "Reset this page"). */
const GroupScope = createContext<{ id: string; register: (key: keyof Settings, on: boolean) => void } | null>(null)

/**
 * Settings search: each row knows the words around it (its page, its section, its own label, hint
 * and keywords), and hides itself when they don't hold every word searched for. Sections and pages
 * with nothing left showing are hidden by CSS (`[data-settings-searching]` in internal.css).
 */
const SearchScope = createContext<{ words: string[]; around: string }>({ words: [], around: '' })

/** Each setting's row name and page, noted as rows appear, so Changed lately can name them. */
export const SETTING_LABELS = new Map<keyof Settings, { label: string; group: string }>()

export const searchWords = (query: string) => query.toLowerCase().split(/\s+/).filter(Boolean)

const holds = (words: string[], text: string) => {
  const haystack = text.toLowerCase()
  return words.every((word) => haystack.includes(word))
}

/** The values rows compare with their defaults, and whether only changed ones show. */
interface SettingValues {
  values: Settings | null
  changedOnly: boolean
  reset: (key: keyof Settings) => void
}
const Values = createContext<SettingValues>({ values: null, changedOnly: false, reset: () => {} })

export function SearchProvider({ words, values, children }: { words: string[]; values?: SettingValues; children: ReactNode }) {
  return (
    <Values.Provider value={values ?? { values: null, changedOnly: false, reset: () => {} }}>
      <SearchScope.Provider value={{ words, around: '' }}>{children}</SearchScope.Provider>
    </Values.Provider>
  )
}

/** Adds words that rows inside count as their own, like their section's title. */
function Around({ text, children }: { text: string; children: ReactNode }) {
  const scope = useContext(SearchScope)
  return <SearchScope.Provider value={{ words: scope.words, around: `${scope.around} ${text}` }}>{children}</SearchScope.Provider>
}

/** Whether something with this text shows under the current search. */
export function useShown(text: string): boolean {
  const { words, around } = useContext(SearchScope)
  return words.length === 0 || holds(words, `${around} ${text}`)
}

/** A page of settings. `titled` shows its name over it, as search results from several pages do; alone, the page's header names it. */
export function Group({ id, title, titled = true, children }: { id: string; title: string; titled?: boolean; children: ReactNode }) {
  const [keys, setKeys] = useState<(keyof Settings)[]>([])
  const register = useCallback((key: keyof Settings, on: boolean) => setKeys((current) => (on ? (current.includes(key) ? current : [...current, key]) : current.filter((other) => other !== key))), [])
  const { values, changedOnly, reset } = useContext(Values)
  const { words } = useContext(SearchScope)
  const changed = values ? keys.filter((key) => isChangedSetting(key, values[key])) : []
  return (
    <GroupScope.Provider value={{ id, register }}>
      <div data-settings-group={id} className="flex flex-col gap-6">
        {titled && <h2 className="text-md font-semibold tracking-[-0.01em]">{title}</h2>}
        <Around text={title}>{children}</Around>
        {/* A quiet way back to how scTerra comes, for this page only, asking first. */}
        {words.length === 0 && !changedOnly && changed.length > 0 && (
          <div className="flex items-center justify-end gap-2 border-t border-border pt-3 text-xs text-text-faint">
            <span>
              {changed.length} {changed.length === 1 ? 'setting' : 'settings'} on this page {changed.length === 1 ? 'differs' : 'differ'} from the defaults.
            </span>
            <ConfirmButton variant="ghost" confirmLabel={`Reset ${changed.length === 1 ? 'it' : `all ${changed.length}`}?`} onConfirm={() => changed.forEach(reset)}>
              Reset this page to defaults
            </ConfirmButton>
          </div>
        )}
      </div>
    </GroupScope.Provider>
  )
}

export function Section({ title, description, keywords = '', children }: { title: string; description?: ReactNode; keywords?: string; children: ReactNode }) {
  return (
    <section aria-label={title} data-settings-section className="flex flex-col gap-1.5">
      <div className="px-1 pb-0.5">
        <h3 className="text-sm font-medium">{title}</h3>
        {description && <p className="text-xs text-text-faint">{description}</p>}
      </div>
      <div className="flex flex-col divide-y divide-border rounded-lg border border-border bg-surface">
        <Around text={`${title} ${keywords}`}>{children}</Around>
      </div>
    </section>
  )
}

/** A setting: its name and what it does on the left, its control on the right. */
export function Row({ label, hint, keywords = '', tone, setting, children }: { label: string; hint?: ReactNode; keywords?: string; tone?: 'danger'; setting?: keyof Settings; children?: ReactNode }) {
  const shown = useShown(`${label} ${typeof hint === 'string' ? hint : ''} ${keywords}`)
  const { values, changedOnly, reset } = useContext(Values)
  const { words } = useContext(SearchScope)
  const scope = useContext(GroupScope)
  const register = scope?.register
  useEffect(() => {
    if (!setting || !register) return
    register(setting, true)
    return () => register(setting, false)
  }, [setting, register])
  useEffect(() => {
    if (setting && scope && !SETTING_LABELS.has(setting)) SETTING_LABELS.set(setting, { label, group: scope.id })
  }, [setting, scope, label])
  const changed = !!setting && !!values && isChangedSetting(setting, values[setting])
  if (!shown || (changedOnly && !changed)) return null
  // In search results the name leads to the setting on its own page.
  const jumps = !!scope && (words.length > 0 || changedOnly)
  return (
    // Wraps rather than squeezing the words, so a wide control drops under them in a narrow window.
    <div data-setting data-setting-label={label} className="flex min-h-12 flex-wrap items-center justify-between gap-x-6 gap-y-2 px-3 py-2 first:rounded-t-[inherit] last:rounded-b-[inherit] [&>*:last-child:not(:first-child)]:shrink-0">
      <div className="min-w-0 flex-1 basis-48 [overflow-wrap:anywhere]">
        <div className={cx(tone === 'danger' && 'text-danger')} role={tone === 'danger' ? 'alert' : undefined}>
          {jumps ? (
            <button type="button" title="Show it on its page" className="text-left decoration-text-faint underline-offset-2 hover:underline" onClick={() => dispatchEvent(new CustomEvent<SettingJump>(JUMP_TO_SETTING, { detail: { group: scope!.id, label } }))}>
              {label}
            </button>
          ) : (
            label
          )}
        </div>
        {hint && <div className="text-xs text-text-faint">{hint}</div>}
      </div>
      {changed ? (
        <div className="flex items-center gap-1">
          <IconButton size="sm" label={`Reset ${label} to default`} className="text-text-faint" onClick={() => reset(setting!)}>
            <RotateCcw aria-hidden size={12} strokeWidth={2} />
          </IconButton>
          {children}
        </div>
      ) : (
        children
      )}
    </div>
  )
}

/** Anything in a section that isn't a plain row, shown while its words hold for the search. */
export function Searchable({ text, children }: { text: string; children: ReactNode }) {
  if (!useShown(text)) return null
  return (
    <div data-setting className="flex flex-col divide-y divide-border">
      {children}
    </div>
  )
}

/** The same width everywhere, so the choices line up in a column down the page. */
export function RowSelect(props: ComponentProps<typeof Select>) {
  return <Select {...props} className="w-60 max-w-full shrink-0" />
}

/** A set of on-or-off choices in one row, instead of a row and a switch for each. */
export function ChipToggles<T extends string>({ label, options, isOn, onToggle }: { label: string; options: readonly { id: T; name: string }[]; isOn: (id: T) => boolean; onToggle: (id: T, on: boolean) => void }) {
  return (
    <div role="group" aria-label={label} className="flex flex-wrap justify-end gap-1.5">
      {options.map((option) => {
        const on = isOn(option.id)
        return (
          <button
            key={option.id}
            type="button"
            aria-pressed={on}
            onClick={() => onToggle(option.id, !on)}
            className={cx(
              'flex h-7 items-center gap-1.5 rounded-md border px-2.5 text-xs transition-colors',
              'focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-focus-ring',
              on ? 'border-border-strong bg-surface-active text-text' : 'border-border text-text-muted hover:bg-surface-hover hover:text-text'
            )}
          >
            <span aria-hidden className={cx('size-1.5 rounded-full', on ? 'bg-accent' : 'bg-border-strong')} />
            {option.name}
          </button>
        )
      })}
    </div>
  )
}

const ago = (at: number) => {
  const minutes = Math.round((Date.now() - at) / 60_000)
  if (minutes < 1) return 'Just now'
  if (minutes < 60) return `${minutes} min ago`
  const hours = Math.round(minutes / 60)
  if (hours < 24) return `${hours} h ago`
  const days = Math.round(hours / 24)
  return days === 1 ? 'Yesterday' : days < 30 ? `${days} days ago` : new Date(at).toLocaleDateString(undefined, { day: 'numeric', month: 'short' })
}

/**
 * With Changed only on, the few settings changed most lately, newest first, each with when, a link
 * to it on its page and Reset, above the full list by page.
 */
export function ChangedLately({ values, reset }: { values: Settings; reset: (key: keyof Settings) => void }) {
  const [times, setTimes] = useState<Record<string, number>>({})
  // Rows name themselves as they appear, just after this does, so it looks again a moment later.
  const [, setNamed] = useState(0)
  useEffect(() => {
    void window.scbInternal.invoke('settings:changed-at').then(setTimes, () => undefined)
    const timer = setTimeout(() => setNamed((n) => n + 1), 0)
    return () => clearTimeout(timer)
  }, [values])
  const recent = Object.entries(times)
    .filter(([key]) => SETTING_LABELS.has(key as keyof Settings) && isChangedSetting(key as keyof Settings, values[key as keyof Settings]))
    .sort((a, b) => b[1] - a[1])
    .slice(0, 5)
  if (recent.length === 0) return null
  return (
    <section aria-label="Changed lately" className="flex flex-col gap-1.5">
      <div className="px-1 pb-0.5">
        <h3 className="text-sm font-medium">Changed lately</h3>
      </div>
      <ul className="flex flex-col divide-y divide-border rounded-lg border border-border bg-surface">
        {recent.map(([key, at]) => {
          const { label, group } = SETTING_LABELS.get(key as keyof Settings)!
          return (
            <li key={key} className="flex min-h-11 items-center gap-3 px-3 py-1.5">
              <button type="button" title="Show it on its page" className="min-w-0 flex-1 truncate text-left decoration-text-faint underline-offset-2 hover:underline" onClick={() => dispatchEvent(new CustomEvent<SettingJump>(JUMP_TO_SETTING, { detail: { group, label } }))}>
                {label}
              </button>
              <span className="shrink-0 text-xs text-text-faint tabular-nums">{ago(at)}</span>
              <IconButton size="sm" label={`Reset ${label} to default`} className="text-text-faint" onClick={() => reset(key as keyof Settings)}>
                <RotateCcw aria-hidden size={12} strokeWidth={2} />
              </IconButton>
            </li>
          )
        })}
      </ul>
    </section>
  )
}
