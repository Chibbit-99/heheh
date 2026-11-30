import { mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { expect, test, type Page } from '@playwright/test'
import { startAiMock, type AiMock } from './aiMock'
import { go, launch, setSetting, type Harness } from './app'

/**
 * A sweep for bugs and clutter on every scTerra page, light and dark, wide and narrow: console
 * errors, pages wider than the window, text cut off without an ellipsis, controls with no name, tiny
 * or overlapping click targets, duplicate ids, and how many font sizes and button heights a screen
 * uses. Only run by hand (SCB_AUDIT=1); it writes what it finds to SCB_AUDIT_OUT, or prints it.
 */
test.skip(!process.env.SCB_AUDIT, 'Run by hand with SCB_AUDIT=1')

let h: Harness
let mock: AiMock | null = null
const findings: Record<string, unknown> = {}

test.afterEach(async () => {
  await h?.close().catch(() => undefined)
  if (mock) {
    mock.server.closeAllConnections()
    mock.server.close()
    mock = null
  }
})

test.afterAll(() => {
  const out = process.env.SCB_AUDIT_OUT
  if (out) writeFileSync(join(out, `audit-${test.info().workerIndex}-${Date.now()}.json`), JSON.stringify(findings, null, 2))
  else console.log(JSON.stringify(findings, null, 2))
})

const size = (w: number, ht: number) => h.app.evaluate(({ BrowserWindow }, [a, b]) => BrowserWindow.getAllWindows()[0]!.setSize(a!, b!), [w, ht])
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms))

/** Everything the page looks wrong or busy for, measured in the page itself. */
async function inspect(page: Page) {
  return page.evaluate(() => {
    const visible = (el: Element) => {
      const r = el.getBoundingClientRect()
      const s = getComputedStyle(el)
      return r.width > 0 && r.height > 0 && s.visibility !== 'hidden' && s.display !== 'none' && Number(s.opacity) > 0.05 && r.bottom > 0 && r.right > 0 && r.top < innerHeight && r.left < innerWidth
    }
    const label = (el: Element) => (el.getAttribute('aria-label') || el.getAttribute('title') || (el as HTMLElement).innerText || '').trim().replace(/\s+/g, ' ').slice(0, 60)
    const describe = (el: Element) => `${el.tagName.toLowerCase()}${el.id ? `#${el.id}` : ''}${label(el) ? ` "${label(el)}"` : ''}`
    const interactive = [...document.querySelectorAll('button, a[href], input:not([type=hidden]), select, textarea, [role=button], [role=menuitem], [role=tab], [role=option], [role=switch], [role=checkbox], [role=radio]')].filter(visible)
    const unnamed = interactive
      .filter((el) => {
        if (el.matches('input, select, textarea')) return !(el.getAttribute('aria-label') || el.getAttribute('aria-labelledby') || (el.id && document.querySelector(`label[for="${el.id}"]`)) || el.closest('label') || el.getAttribute('placeholder') || el.getAttribute('title'))
        return !(el.getAttribute('aria-label') || el.getAttribute('aria-labelledby') || el.getAttribute('title') || (el as HTMLElement).innerText.trim())
      })
      .map(describe)
    const tiny = interactive
      .filter((el) => !el.matches('input[type=checkbox], input[type=radio]') && !el.closest('[role=tree], .sc-tab, [data-tiny-ok]'))
      .filter((el) => {
        const r = el.getBoundingClientRect()
        return r.width < 20 || r.height < 18
      })
      .map((el) => `${describe(el)} ${Math.round(el.getBoundingClientRect().width)}x${Math.round(el.getBoundingClientRect().height)}`)
    const overlaps: string[] = []
    const boxes = interactive.filter((el) => !el.closest('[role=dialog][aria-modal], [role=menu], [role=listbox]')).map((el) => ({ el, r: el.getBoundingClientRect() }))
    for (let i = 0; i < boxes.length && overlaps.length < 20; i++)
      for (let j = i + 1; j < boxes.length; j++) {
        const a = boxes[i]!
        const b = boxes[j]!
        if (a.el.contains(b.el) || b.el.contains(a.el)) continue
        const w = Math.min(a.r.right, b.r.right) - Math.max(a.r.left, b.r.left)
        const ht = Math.min(a.r.bottom, b.r.bottom) - Math.max(a.r.top, b.r.top)
        if (w > 4 && ht > 4) overlaps.push(`${describe(a.el)} × ${describe(b.el)}`)
      }
    // Text cut off with nothing to say so: overflowing a box that clips, without an ellipsis.
    const clipped = [...document.querySelectorAll('body *')]
      .filter((el) => el.children.length === 0 && (el as HTMLElement).innerText?.trim() && visible(el))
      .filter((el) => {
        const s = getComputedStyle(el)
        return (s.overflow === 'hidden' || s.overflowX === 'hidden') && el.scrollWidth > el.clientWidth + 2 && s.textOverflow !== 'ellipsis' && !s.webkitLineClamp?.match(/\d/)
      })
      .slice(0, 15)
      .map(describe)
    const ids = [...document.querySelectorAll('[id]')].map((el) => el.id)
    const duplicateIds = [...new Set(ids.filter((id, i) => ids.indexOf(id) !== i))]
    const fontSizes = new Map<string, number>()
    for (const el of document.querySelectorAll('body *')) {
      if (!visible(el) || ![...el.childNodes].some((node) => node.nodeType === 3 && node.textContent!.trim())) continue
      const px = getComputedStyle(el).fontSize
      fontSizes.set(px, (fontSizes.get(px) ?? 0) + 1)
    }
    const buttonHeights = new Map<number, number>()
    for (const el of interactive.filter((el) => el.matches('button, [role=button]') && (el as HTMLElement).innerText.trim())) {
      const height = Math.round(el.getBoundingClientRect().height)
      buttonHeights.set(height, (buttonHeights.get(height) ?? 0) + 1)
    }
    const imagesWithoutAlt = [...document.querySelectorAll('img')].filter((img) => visible(img) && !img.hasAttribute('alt')).length
    return {
      wider: document.documentElement.scrollWidth > document.documentElement.clientWidth + 1 ? `${document.documentElement.scrollWidth} > ${document.documentElement.clientWidth}` : null,
      unnamed,
      tiny: tiny.slice(0, 15),
      overlaps,
      clipped,
      duplicateIds,
      imagesWithoutAlt,
      fontSizes: Object.fromEntries([...fontSizes].sort((a, b) => b[1] - a[1])),
      buttonHeights: Object.fromEntries([...buttonHeights].sort((a, b) => b[1] - a[1]))
    }
  })
}

function watchErrors(page: Page): string[] {
  const errors: string[] = []
  page.on('console', (message) => message.type() === 'error' && errors.push(message.text().slice(0, 300)))
  page.on('pageerror', (error) => errors.push(`pageerror: ${error.message.slice(0, 300)}`))
  return errors
}

const PAGES = ['settings', 'ai', 'history', 'bookmarks', 'downloads', 'reading', 'highlights', 'watching', 'archive', 'briefs', 'focus', 'blocker', 'passwords', 'vpn', 'tasks', 'flags', 'newtab', 'assistant', 'extensions']

for (const half of [0, 1, 2]) {
  test(`sc:// pages, part ${half + 1}`, async () => {
    test.setTimeout(240_000)
    h = await launch()
    for (const name of PAGES.filter((_, i) => i % 3 === half)) {
      await go(h, `sc://${name}`)
      const page = await h.page(`sc://${name}`)
      const errors = watchErrors(page)
      for (const [width, height] of [
        [1400, 900],
        [760, 820]
      ] as const) {
        await size(width, height)
        for (const theme of ['light', 'dark'] as const) {
          await setSetting(h, { theme })
          await wait(700)
          findings[`${name} ${width} ${theme}`] = await inspect(page)
        }
      }
      findings[`${name} console`] = [...errors]
      await setSetting(h, { theme: 'light' })
    }
    // The browser's own bar and tabs.
    await size(1400, 900)
    findings['browser ui'] = await inspect(h.chrome)
    await setSetting(h, { verticalTabs: false })
    await wait(500)
    findings['browser ui, tabs across the top'] = await inspect(h.chrome)
    await size(700, 800)
    await wait(500)
    findings['browser ui, narrow'] = await inspect(h.chrome)
  })
}

test('Terra Code states', async () => {
  test.setTimeout(240_000)
  h = await launch()
  mock = await startAiMock()
  await go(h, 'sc://ai')
  const ai = await h.page('sc://ai')
  await ai.getByRole('combobox', { name: 'Provider', exact: true }).selectOption('custom')
  await ai.getByRole('textbox', { name: 'Name', exact: true }).fill('Mock AI')
  await ai.getByRole('textbox', { name: 'Base URL' }).fill(`${mock.url}/v1`)
  await ai.getByRole('combobox', { name: 'API format' }).selectOption('openai')
  await ai.getByRole('textbox', { name: 'API key' }).fill('test-key-not-real-12345')
  await ai.getByRole('button', { name: 'Add provider' }).click()
  await expect(ai.getByText('Connected, 1 model available')).toBeVisible()
  await ai.getByRole('combobox', { name: 'Chat model for Mock AI' }).selectOption('mock-model')
  const folder = mkdtempSync(join(tmpdir(), 'scb-audit-'))
  writeFileSync(join(folder, 'a.txt'), 'one\ntwo\nthree\n')
  await setSetting(h, { coderFolder: folder, coderMode: 'ask', saveChats: true, coderNotify: false })
  await go(h, 'sc://assistant/?mode=code')
  const page = await h.page('sc://assistant')
  const errors = watchErrors(page)
  const box = page.getByRole('textbox', { name: 'Describe a change' })
  const tool = (call: object) => `Working.\n\`\`\`tool\n${JSON.stringify(call)}\n\`\`\``
  for (const [width, height] of [
    [1480, 920],
    [820, 820]
  ] as const) {
    await size(width, height)
    await wait(600)
    findings[`code empty ${width}`] = await inspect(page)
  }
  await size(1480, 920)
  mock.queue.push(tool({ tool: 'read', path: 'a.txt' }), tool({ tool: 'edit', path: 'a.txt', find: 'two', replace: 'TWO' }), 'Changed two to TWO.')
  await box.fill('shout two')
  await box.press('Enter')
  await page.getByRole('group', { name: /a\.txt/ }).waitFor()
  findings['code approval'] = await inspect(page)
  await page.getByRole('group', { name: /a\.txt/ }).getByRole('button', { name: 'Apply change' }).click()
  await page.getByText('Changed two to TWO.').waitFor()
  for (const theme of ['light', 'dark'] as const) {
    await setSetting(h, { theme })
    await wait(600)
    findings[`code done ${theme}`] = await inspect(page)
  }
  await page.keyboard.press('Control+Shift+P')
  await wait(300)
  findings['code palette'] = await inspect(page)
  await page.keyboard.press('Escape')
  findings['code console'] = [...errors]
})
