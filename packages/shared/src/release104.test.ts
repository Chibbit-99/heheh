import { describe, expect, it } from 'vitest'
import {
  DEFAULT_SETTINGS,
  matchPutAway,
  pairSplitRatio,
  paletteFavourites,
  paletteUsage,
  recordPaletteUse,
  sanitizeSettings,
  siteDarkened,
  terminalFileRefs,
  withPairSplitRatio,
  withSiteDark,
  wordChanges,
  type PutAwayTab,
  WHATS_NEW
} from './index'

describe('tab search’s closed and put-away tabs', () => {
  const rows: PutAwayTab[] = [
    { key: 'closed:0', kind: 'closed', title: 'Gamma notes', url: 'https://g.example/' },
    { key: 'archived:a1', kind: 'archived', title: 'Recipes', url: 'https://food.example/gamma' },
    { key: 'snoozed:s1', kind: 'snoozed', title: 'Taxes', url: 'https://tax.example/' }
  ]
  it('lists none until something is typed, then those holding every word in title or address', () => {
    expect(matchPutAway('', rows)).toEqual([])
    expect(matchPutAway('gamma', rows).map((row) => row.key)).toEqual(['closed:0', 'archived:a1'])
    expect(matchPutAway('gamma food', rows).map((row) => row.key)).toEqual(['archived:a1'])
  })
})

describe('the palette’s commands used often', () => {
  it('ranks by uses, with older ones counting for less', () => {
    const now = Date.UTC(2026, 11, 1)
    let usage = {}
    usage = recordPaletteUse(usage, 'reader', now - 60 * 86_400_000)
    usage = recordPaletteUse(usage, 'reader', now - 60 * 86_400_000)
    usage = recordPaletteUse(usage, 'reader', now - 60 * 86_400_000)
    usage = recordPaletteUse(usage, 'new-tab', now - 1000)
    expect(paletteFavourites(usage, now)).toEqual(['new-tab', 'reader'])
    usage = recordPaletteUse(usage, 'find', now)
    usage = recordPaletteUse(usage, 'find', now)
    expect(paletteFavourites(usage, now)[0]).toBe('find')
  })
  it('drops anything malformed it reads back', () => {
    expect(paletteUsage({ ok: { count: 2, last: 5 }, bad: { count: 'x' }, worse: null })).toEqual({ ok: { count: 2, last: 5 } })
    expect(paletteUsage([1, 2])).toEqual({})
  })
})

describe('what changed inside a watched line', () => {
  it('marks the words that changed when the lines have most in common', () => {
    expect(wordChanges('Price now 15 dollars', 'Price now 12 dollars')).toEqual([
      { text: 'Price now ', kind: 'same' },
      { text: '15 ', kind: 'removed' },
      { text: '12 ', kind: 'added' },
      { text: 'dollars', kind: 'same' }
    ])
  })
  it('leaves lines with little in common as whole lines', () => {
    expect(wordChanges('Free delivery today', 'Sold out everywhere now')).toBeNull()
    expect(wordChanges('', 'Something')).toBeNull()
  })
})

describe('file and line references in terminal output', () => {
  it('finds compiler, stack trace and test runner forms, relative to the project', () => {
    expect(terminalFileRefs('src/app.ts:12:5 - error TS2322', '/home/x/proj')).toEqual([{ start: 0, end: 15, path: 'src/app.ts', line: 12 }])
    expect(terminalFileRefs('    at foo (/home/x/proj/lib/util.js:40:3)', '/home/x/proj')[0]).toMatchObject({ path: 'lib/util.js', line: 40 })
    expect(terminalFileRefs('./tests/a.test.ts(7,3): error', '/home/x/proj')[0]).toMatchObject({ path: 'tests/a.test.ts', line: 7 })
  })
  it('leaves out paths outside the project and web addresses', () => {
    expect(terminalFileRefs('/etc/hosts:1 and ../up.ts:3 and http://localhost:8080/a.js:2', '/home/x/proj')).toEqual([])
    expect(terminalFileRefs('Listening on 127.0.0.1:3000', '/home/x/proj')).toEqual([])
  })
})

describe('split view’s divider per pair of sites', () => {
  it('comes back for the same pair, mirrored the other way round, and keeps a limited number', () => {
    let saved = withPairSplitRatio({}, 'docs.example', 'app.example', 0.3)
    expect(pairSplitRatio(saved, 'docs.example', 'app.example')).toBeCloseTo(0.3)
    expect(pairSplitRatio(saved, 'app.example', 'docs.example')).toBeCloseTo(0.7)
    expect(pairSplitRatio(saved, 'docs.example', 'other.example')).toBeUndefined()
    saved = withPairSplitRatio(saved, 'app.example', 'docs.example', 0.6)
    expect(Object.keys(saved)).toEqual(['app.example docs.example'])
    for (let i = 0; i < 80; i++) saved = withPairSplitRatio(saved, `s${i}.example`, 'x.example', 0.4)
    expect(Object.keys(saved)).toHaveLength(60)
  })
})

describe('dark pages per site', () => {
  it('follows the site’s own choice, the closest site first, else the default', () => {
    const rules = withSiteDark({}, 'example.com', true, false)
    expect(rules).toEqual({ 'example.com': 'darken' })
    expect(siteDarkened(rules, 'https://news.example.com/a', false)).toBe(true)
    expect(siteDarkened({ ...rules, 'news.example.com': 'own' }, 'https://news.example.com/a', false)).toBe(false)
    expect(siteDarkened(rules, 'https://other.org/', true)).toBe(true)
    expect(withSiteDark(rules, 'example.com', false, false)).toEqual({})
  })
})

describe('1.0.4 settings', () => {
  it('keeps group colours and dark choices that are well formed only', () => {
    expect(DEFAULT_SETTINGS.tabGroupColours).toEqual({})
    expect(DEFAULT_SETTINGS.siteDark).toEqual({})
    expect(sanitizeSettings({ tabGroupColours: { Trip: 'blue' }, siteDark: { 'example.com': 'own' } })).toEqual({ tabGroupColours: { Trip: 'blue' }, siteDark: { 'example.com': 'own' } })
    expect(sanitizeSettings({ tabGroupColours: { Trip: 'teal' } })).toEqual({})
    expect(sanitizeSettings({ siteDark: { 'example.com': 'always' } })).toEqual({})
  })
})

describe('What’s New for 1.0.4', () => {
  it('comes first, with this round’s changes', () => {
    expect(WHATS_NEW[0]!.version).toBe('1.0.4')
    expect(WHATS_NEW[0]!.items.length).toBeGreaterThan(10)
  })
})
