import { describe, expect, it } from 'vitest'
import { isLocalPage, pageErrorsTask, snippetTask } from './pageErrors'

describe('pages on this computer', () => {
  it('are dev servers, not websites', () => {
    expect(isLocalPage('http://localhost:5173/')).toBe(true)
    expect(isLocalPage('http://127.0.0.1:3000/app')).toBe(true)
    expect(isLocalPage('https://shop.test/')).toBe(true)
    expect(isLocalPage('https://example.com/')).toBe(false)
    expect(isLocalPage('sc://settings/')).toBe(false)
    expect(isLocalPage('not a url')).toBe(false)
  })
  it('send their errors and picked code to Terra Code as tasks', () => {
    expect(pageErrorsTask('http://localhost:5173/', ['TypeError: x is undefined (/src/app.ts:4)'])).toContain('- TypeError: x is undefined (/src/app.ts:4)')
    expect(snippetTask('https://docs.example.com/', 'const a = 1')).toContain('```\nconst a = 1\n```')
    expect(snippetTask('https://docs.example.com/', 'const a = 1')).toContain('Ask before changing any files')
  })
})
