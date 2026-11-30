import { describe, expect, it } from 'vitest'
import { DEFAULT_SETTINGS, sanitizeSettings } from './settings'
import { searchMessages, searchTerms, snippetAround } from './messageSearch'

const session = (id: string, updatedAt: number, items: unknown[]) => ({ id, title: `Session ${id}`, updatedAt, data: JSON.stringify({ items }) })

describe('searching earlier Terra Code messages', () => {
  it('ignores one-letter words, so a stray key matches nothing', () => {
    expect(searchTerms('a  Login  b form')).toEqual(['login', 'form'])
    expect(searchMessages([session('1', 1, [{ kind: 'task', text: 'a b c' }])], 'a')).toEqual([])
  })

  it('finds messages holding every word, what was asked and what came back, newest session first', () => {
    const hits = searchMessages(
      [
        session('old', 1, [{ kind: 'task', text: 'Fix the login form validation' }]),
        session('new', 2, [
          { kind: 'tool', tool: 'read', summary: 'login form', output: 'login form' },
          { kind: 'text', text: 'The login form now checks the email field.' },
          { kind: 'task', text: 'Make the signup page', shown: 'Make the signup page' }
        ])
      ],
      'login FORM'
    )
    expect(hits.map((hit) => [hit.chatId, hit.mine])).toEqual([
      ['new', false],
      ['old', true]
    ])
    expect(hits[0]!.title).toBe('Session new')
  })

  it('skips a session whose saved screen is broken, and stops at the limit', () => {
    const many = Array.from({ length: 5 }, (_, i) => session(String(i), i, [{ kind: 'task', text: 'deploy the site' }]))
    expect(searchMessages([{ id: 'x', title: 'x', updatedAt: 9, data: '{oops' }, ...many], 'deploy', 3)).toHaveLength(3)
  })

  it('shows the words around the match on one line', () => {
    const text = `${'word '.repeat(40)}the needle is here\n\nand ${'more '.repeat(40)}`
    const snippet = snippetAround(text, 'needle', 60)
    expect(snippet).toContain('needle')
    expect(snippet.startsWith('…')).toBe(true)
    expect(snippet.endsWith('…')).toBe(true)
    expect(snippet).not.toContain('\n')
    expect(snippetAround('short one', 'one')).toBe('short one')
  })
})

describe('forgetting a site when its last tab closes', () => {
  it('starts with no sites and takes only site names', () => {
    expect(DEFAULT_SETTINGS.forgetOnTabsClose).toEqual([])
    expect(sanitizeSettings({ forgetOnTabsClose: ['example.com'] })).toEqual({ forgetOnTabsClose: ['example.com'] })
    expect(sanitizeSettings({ forgetOnTabsClose: ['not a site!'] })).toEqual({})
  })
})
