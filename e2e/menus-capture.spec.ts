import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { expect, test, type Page } from '@playwright/test'
import { startAiMock, type AiMock } from './aiMock'
import { go, launch, serveSite, setSetting, shortcut, titled, type Harness, type Site } from './app'

/**
 * Pictures of every popup and menu scTerra draws, light and dark, and the native menus written out
 * as text (the system draws those, so they can't be pictured). Only run by hand:
 * SCB_MENUS_OUT=<folder> e2e/hidden.sh e2e/menus-capture.spec.ts
 */
test.skip(!process.env.SCB_MENUS_OUT, 'Run by hand with SCB_MENUS_OUT=<folder>')
const OUT = process.env.SCB_MENUS_OUT ?? join(tmpdir(), 'scb-menus')
if (process.env.SCB_MENUS_OUT) mkdirSync(OUT, { recursive: true })
let h: Harness
let site: Site | null = null
let mock: AiMock | null = null
test.afterEach(async () => {
  await h?.close().catch(() => undefined)
  site?.server.close()
  site = null
  if (mock) {
    mock.server.closeAllConnections()
    mock.server.close()
    mock = null
  }
})
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms))
const size = (w: number, ht: number) => h.app.evaluate(({ BrowserWindow }, [a, b]) => BrowserWindow.getAllWindows()[0]!.setSize(a!, b!), [w, ht])
const escape = async () => {
  const overlay = await h.overlay()
  await overlay.keyboard.press('Escape').catch(() => undefined)
  await h.chrome.keyboard.press('Escape').catch(() => undefined)
  await wait(300)
}
async function shotOverlay(name: string) {
  await wait(500)
  const overlay = await h.overlay()
  await overlay.screenshot({ path: join(OUT, `${name}.png`) }).catch((e: Error) => writeFileSync(join(OUT, `${name}.error.txt`), e.message))
}
const shot = async (page: Page, name: string) => (await wait(400), page.screenshot({ path: join(OUT, `${name}.png`) }))

test('popups the browser draws', async () => {
  test.setTimeout(180_000)
  h = await launch()
  site = await serveSite({ '/': titled('Example page', '<p><a href="/b">A link to the second page</a></p><p>Some words to pick.</p>'), '/b': titled('Second page'), '/c': titled('Third page') })
  await size(1320, 860)
  await go(h, site.url('/'))
  await h.app.evaluate(() => (globalThis as any).scbTabs.create())
  await go(h, site.url('/b'))
  await h.app.evaluate(() => (globalThis as any).scbTabs.create())
  await go(h, site.url('/c'))
  for (const theme of ['light', 'dark'] as const) {
    await setSetting(h, { theme })
    await wait(600)
    await h.chrome.screenshot({ path: join(OUT, `chrome-${theme}.png`) })
    await shortcut(h, 'K')
    await shotOverlay(`palette-${theme}`)
    await escape()
    await shortcut(h, 'E', ['control', 'shift'])
    await shotOverlay(`tabsearch-${theme}`)
    await escape()
    const omnibox = h.chrome.getByRole('combobox', { name: 'Search or enter address' })
    await omnibox.click()
    await omnibox.fill('exam')
    await shotOverlay(`omnibox-${theme}`)
    await omnibox.press('Escape')
    await omnibox.press('Escape')
    await wait(300)
    await h.chrome.getByRole('button', { name: 'Site controls' }).click()
    await shotOverlay(`padlock-${theme}`)
    await escape()
    await shortcut(h, 'D')
    await shotOverlay(`bookmark-${theme}`)
    await escape()
    await h.chrome.getByRole('button', { name: 'Clean up tabs' }).click().catch(() => undefined)
    await shotOverlay(`cleanup-${theme}`)
    await escape()
    await h.chrome.getByRole('button', { name: 'New workspace' }).click().catch(() => undefined)
    await shotOverlay(`workspace-${theme}`)
    await escape()
    await h.chrome.getByRole('button', { name: 'Extensions' }).click().catch(() => undefined)
    await shotOverlay(`extensions-${theme}`)
    await escape()
  }
  await setSetting(h, { theme: 'light' })
  const tab = h.chrome.getByRole('tab', { name: /Second page/ })
  await tab.hover()
  await tab.getByRole('button', { name: 'Close tab' }).click()
  await shotOverlay('toast-light')
  await h.chrome.getByRole('button', { name: 'Assistant' }).click()
  await wait(800)
  await h.chrome.screenshot({ path: join(OUT, 'side-assistant-light.png') })
  await setSetting(h, { verticalTabs: false })
  await wait(600)
  await h.chrome.screenshot({ path: join(OUT, 'chrome-toptabs-light.png') })
})

test('native menus, as text', async () => {
  test.setTimeout(120_000)
  h = await launch()
  site = await serveSite({ '/': titled('Example page', '<p><a href="/b">A link</a></p><p id="w">Some words</p><input aria-label="Field">'), '/b': titled('Second page') })
  await go(h, site.url('/'))
  await h.app.evaluate(({ Menu }) => {
    const g = globalThis as any
    g.menus = []
    const original = Menu.buildFromTemplate
    const plain = (items: any[]): any[] => items.map((item) => ({ label: item.label, role: item.role, type: item.type, checked: item.checked, enabled: item.enabled, accelerator: item.accelerator, submenu: Array.isArray(item.submenu) ? plain(item.submenu) : undefined }))
    Menu.buildFromTemplate = (template: any[]) => {
      g.menus.push(plain(template))
      const menu = original.call(Menu, template)
      menu.popup = () => undefined
      return menu
    }
  })
  const take = async (name: string) => {
    const menus = await h.app.evaluate(() => {
      const g = globalThis as any
      const taken = g.menus
      g.menus = []
      return taken
    })
    const outline = (items: any[], depth = 0): string =>
      items.map((item) => (item.type === 'separator' ? `${'  '.repeat(depth)}────` : `${'  '.repeat(depth)}${item.type === 'checkbox' || item.type === 'radio' ? (item.checked ? '[x] ' : '[ ] ') : ''}${item.label ?? item.role}${item.accelerator ? `    ${item.accelerator}` : ''}${item.enabled === false ? '   (off)' : ''}${item.submenu ? `\n${outline(item.submenu, depth + 1)}` : ''}`)).join('\n')
    writeFileSync(join(OUT, `menu-${name}.txt`), menus.map((menu: any[]) => outline(menu)).join('\n\n======\n\n'))
  }
  await h.chrome.getByRole('button', { name: 'Menu' }).click()
  await wait(400)
  await take('more')
  await h.chrome.getByRole('tab').first().click({ button: 'right' })
  await wait(400)
  await take('tab')
  const params = (extra: object) => ({ x: 20, y: 20, frame: null, linkURL: '', linkText: '', pageURL: site!.url('/'), frameURL: '', srcURL: '', mediaType: 'none', hasImageContents: false, isEditable: false, selectionText: '', titleText: '', altText: '', suggestedFilename: '', selectionRect: { x: 0, y: 0, width: 0, height: 0 }, selectionStartOffset: 0, referrerPolicy: {}, misspelledWord: '', dictionarySuggestions: [], frameCharset: '', inputFieldType: 'none', menuSourceType: 'mouse', mediaFlags: {}, editFlags: { canUndo: false, canRedo: false, canCut: false, canCopy: true, canPaste: true, canDelete: false, canSelectAll: true, canEditRichly: false }, ...extra })
  for (const [name, extra] of [
    ['page', {}],
    ['link', { linkURL: site.url('/b'), linkText: 'A link' }],
    ['selection', { selectionText: 'Some words' }],
    ['field', { isEditable: true, inputFieldType: 'plainText' }],
    ['image', { mediaType: 'image', srcURL: site.url('/i.png'), hasImageContents: true }]
  ] as const) {
    await h.app.evaluate(({ webContents }, p) => {
      const contents = webContents.getAllWebContents().find((c) => c.getURL().startsWith(p.pageURL))!
      contents.emit('context-menu', { preventDefault: () => undefined }, p)
    }, params(extra))
    await wait(300)
    await take(`context-${name}`)
  }
  await h.chrome.getByRole('button', { name: 'Profiles' }).click().catch(() => undefined)
  await wait(300)
  await take('profiles')
})

test('menus inside scTerra’s pages', async () => {
  test.setTimeout(180_000)
  h = await launch()
  mock = await startAiMock()
  await size(1400, 900)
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
  await shot(ai, 'page-ai-light')

  await go(h, 'sc://newtab')
  const newtab = await h.page('sc://newtab')
  await wait(800)
  await shot(newtab, 'newtab-light')
  await newtab.getByRole('button', { name: /Customise/ }).click().catch(() => undefined)
  await shot(newtab, 'newtab-customise-light')
  await newtab.keyboard.press('Escape')
  await newtab.getByRole('button', { name: /^Briefs/ }).click().catch(() => undefined)
  await shot(newtab, 'newtab-briefs-light')
  await newtab.keyboard.press('Escape')

  await go(h, 'sc://assistant')
  const chat = await h.page('sc://assistant')
  await wait(800)
  await chat.getByRole('button', { name: 'Report', exact: true }).click().catch(() => undefined)
  await shot(chat, 'chat-report-gallery-light')
  await chat.getByRole('button', { name: 'Report', exact: true }).click().catch(() => undefined)
  await chat.getByRole('button', { name: /^Tabs/ }).click().catch(() => undefined)
  await shot(chat, 'chat-tabs-picker-light')
  await chat.keyboard.press('Escape')

  const folder = mkdtempSync(join(tmpdir(), 'scb-menus-'))
  writeFileSync(join(folder, 'a.txt'), 'one\n')
  await setSetting(h, { coderFolder: folder, coderMode: 'ask', coderNotify: false })
  await go(h, 'sc://assistant/?mode=code')
  const code = await h.page('sc://assistant')
  await code.getByText(/What should we do in/).waitFor()
  for (const theme of ['light', 'dark'] as const) {
    await setSetting(h, { theme })
    await wait(600)
    await code.getByRole('button', { name: 'More', exact: true }).click()
    await shot(code, `code-more-${theme}`)
    await code.keyboard.press('Escape')
    await code.getByRole('button', { name: 'Add to the message' }).click()
    await shot(code, `code-plus-${theme}`)
    await code.keyboard.press('Escape')
    await code.getByRole('button', { name: /^Changes: / }).click()
    await shot(code, `code-mode-${theme}`)
    await code.keyboard.press('Escape')
    await code.getByRole('button', { name: 'mock-model', exact: true }).click()
    await shot(code, `code-model-${theme}`)
    await code.keyboard.press('Escape')
    await code.getByRole('button', { name: /^Thinking: / }).click()
    await shot(code, `code-thinking-${theme}`)
    await code.keyboard.press('Escape')
    await code.getByRole('textbox', { name: 'Describe a change' }).fill('/')
    await shot(code, `code-slash-${theme}`)
    await code.getByRole('textbox', { name: 'Describe a change' }).fill('')
    await code.keyboard.press('Control+Shift+P')
    await shot(code, `code-palette-${theme}`)
    await code.keyboard.press('Escape')
    await code.getByRole('button', { name: 'More', exact: true }).click()
    await code.getByRole('menuitem', { name: /All sessions/ }).click()
    await shot(code, `code-board-${theme}`)
    await code.getByRole('button', { name: 'Close the board' }).click()
  }
  await setSetting(h, { theme: 'light' })
  await go(h, 'sc://briefs')
  const briefs = await h.page('sc://briefs')
  await briefs.getByRole('button', { name: 'New brief' }).click().catch(() => undefined)
  await shot(briefs, 'briefs-new-light')
})
