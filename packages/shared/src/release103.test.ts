import { describe, expect, it } from 'vitest'
import { cleanSessionName, DEFAULT_SETTINGS, sanitizeSettings } from './index'

describe('session names from the quick model', () => {
  it('keeps one plain line, without quotes, labels or a full stop', () => {
    expect(cleanSessionName('"Fix the login redirect."')).toBe('Fix the login redirect')
    expect(cleanSessionName('Title: **Add dark mode**\nBecause…')).toBe('Add dark mode')
    expect(cleanSessionName('  ')).toBe('')
    expect(cleanSessionName('x'.repeat(200))).toHaveLength(60)
  })
})

describe('1.0.3 settings', () => {
  it('has sensible defaults that pass validation', () => {
    expect(DEFAULT_SETTINGS.coderAutoName).toBe(true)
    expect(DEFAULT_SETTINGS.undoCloseToast).toBe(true)
    expect(DEFAULT_SETTINGS.fullAddresses).toBe(false)
    expect(DEFAULT_SETTINGS.awakeSites).toEqual([])
    expect(sanitizeSettings({ awakeSites: ['mail.example.com'], fullAddresses: true, undoCloseToast: false, coderAutoName: false })).toEqual({ awakeSites: ['mail.example.com'], fullAddresses: true, undoCloseToast: false, coderAutoName: false })
    expect(sanitizeSettings({ awakeSites: ['not a host!'] })).toEqual({})
  })
})
