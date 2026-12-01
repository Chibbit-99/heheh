import { nativeTheme } from 'electron'
import { DEFAULT_SETTINGS, sanitizeSettings, type Settings } from '@scbrowser/shared'
import type { KeyValueRepo } from './storage/kv'

const KEY = 'settings'
const VERTICAL_DEFAULT_APPLIED = 'settings:vertical-default-applied'
const TEAL_DEFAULT_APPLIED = 'settings:teal-default-applied'
/** When each setting last changed (`changedAt`). */
const CHANGED_AT_KEY = 'settings:changed-at'

export class SettingsStore {
  private settings: Settings
  private readonly listeners = new Set<(settings: Settings) => void>()

  constructor(private readonly kv: KeyValueRepo) {
    this.settings = { ...DEFAULT_SETTINGS, ...sanitizeSettings(kv.get(KEY)) }
    // Settings are saved whole, so profiles from before vertical tabs became the default
    // hold the old default. Move them over once; a later choice of horizontal is kept.
    if (!kv.get(VERTICAL_DEFAULT_APPLIED)) {
      kv.set(VERTICAL_DEFAULT_APPLIED, true)
      this.settings.tabLayout = 'vertical'
    }
    // The same for the scSpace theme: profiles on the old default accent move to teal.
    if (!kv.get(TEAL_DEFAULT_APPLIED)) {
      kv.set(TEAL_DEFAULT_APPLIED, true)
      if (this.settings.accent === 'ember') this.settings.accent = 'teal'
    }
    nativeTheme.themeSource = this.settings.theme
  }

  get(): Settings {
    return this.settings
  }

  set(patch: unknown): void {
    const clean = sanitizeSettings(patch)
    const now = Date.now()
    const changed = Object.keys(clean).filter((key) => JSON.stringify(clean[key as keyof Settings]) !== JSON.stringify(this.settings[key as keyof Settings]))
    this.settings = { ...this.settings, ...clean }
    this.kv.set(KEY, this.settings)
    if (changed.length > 0) this.kv.set(CHANGED_AT_KEY, { ...this.changedAt(), ...Object.fromEntries(changed.map((key) => [key, now])) })
    nativeTheme.themeSource = this.settings.theme
    for (const listener of this.listeners) listener(this.settings)
  }

  /** When each setting was last changed, for Settings' Changed lately. Kept on this computer only. */
  changedAt(): Record<string, number> {
    const saved = this.kv.get(CHANGED_AT_KEY)
    return saved && typeof saved === 'object' && !Array.isArray(saved) ? Object.fromEntries(Object.entries(saved).filter(([, at]) => Number.isFinite(at))) as Record<string, number> : {}
  }

  subscribe(listener: (settings: Settings) => void): () => void {
    this.listeners.add(listener)
    return () => this.listeners.delete(listener)
  }
}
