import { mkdirSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { expect, test, type Page } from '@playwright/test'
import { startAiMock, type AiMock } from './aiMock'
import { go, launch, serveSite, setSetting, shortcut, titled, type Harness, type Site } from './app'

/**
 * Pictures of every screen, light and dark, with a few tabs, a group, bookmarks and history so
 * nothing is shown empty: the browser's bar and tabs (down the side and across the top), and each
 * sc:// page. Each is written as the browser UI, the page and where the page sits, to be put
 * together afterwards. Only run by hand:
 * SCB_SCREENS_OUT=<folder> e2e/hidden.sh e2e/screens-capture.spec.ts
 */
test.skip(!process.env.SCB_SCREENS_OUT, 'Run by hand with SCB_SCREENS_OUT=<folder>')
const OUT = process.env.SCB_SCREENS_OUT ?? join(tmpdir(), 'scb-screens')
if (process.env.SCB_SCREENS_OUT) mkdirSync(OUT, { recursive: true })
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
const pageRect = () => h.app.evaluate(() => (globalThis as unknown as { scbTabs: { page: { x: number; y: number; width: number; height: number } } }).scbTabs.page)

/** The browser UI, the page in the active tab, and where that page sits in the window. */
async function shoot(name: string, page: Page | null) {
  await wait(600)
  await h.chrome.screenshot({ path: join(OUT, `${name}.chrome.png`) })
  if (page) await page.screenshot({ path: join(OUT, `${name}.page.png`) }).catch(() => undefined)
  writeFileSync(join(OUT, `${name}.json`), JSON.stringify(await pageRect()))
}

const SITES: [string, string][] = [
  ['/news', 'Morning news: what happened overnight'],
  ['/docs', 'Getting started with the API'],
  ['/shop', 'Running shoes, size 10'],
  ['/recipe', 'Lemon and herb roast chicken'],
  ['/maps', 'Directions to the station'],
  ['/video', 'How bridges are built']
]

test('every screen', async () => {
  test.setTimeout(600_000)
  h = await launch()
  mock = await startAiMock()
  site = await serveSite(Object.fromEntries(SITES.map(([path, title]) => [path, titled(title, '<p>Some words on the page, to read and pick.</p>'.repeat(20))])))
  await size(1440, 900)

  // AI set up, so the assistant shows what it does rather than its set-up screen.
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
  await setSetting(h, { saveChats: true })

  // Tabs, history and bookmarks to show.
  for (const [path, title] of SITES) {
    await h.chrome.evaluate((url) => window.scb.invoke('tabs:create', url), site.url(path))
    await wait(250)
    await h.chrome.evaluate(([url, t]) => window.scb.invoke('bookmarks:toggle', url!, t!), [site.url(path), title])
  }
  await wait(800)
  const ids = await h.app.evaluate(() => (globalThis as unknown as { scbTabs: { snapshot(): { tabs: { id: number; url: string }[] } } }).scbTabs.snapshot().tabs.map((tab) => tab.id))
  await h.chrome.evaluate(([a, b]) => Promise.all([window.scb.invoke('tabs:set-group', a!, 'Research'), window.scb.invoke('tabs:set-group', b!, 'Research')]), [ids[2], ids[3]])
  await h.app.evaluate((_, id) => (globalThis as unknown as { scbTabs: { setPinned(id: number, pinned: boolean): void } }).scbTabs.setPinned(id, true), ids[1]!)

  const pages = ['newtab', 'assistant', 'settings', 'settings/#appearance', 'settings/#tabs', 'settings/#privacy', 'settings/#sites', 'settings/#ai', 'settings/#extensions', 'settings/#about', 'watching', 'flags', 'bookmarks', 'history', 'downloads', 'ai', 'reading', 'passwords', 'vpn', 'briefs', 'blocker', 'tasks', 'highlights', 'archive', 'focus']
  for (const theme of ['light', 'dark'] as const) {
    await setSetting(h, { theme })
    for (const vertical of [true, false]) {
      await setSetting(h, { tabLayout: vertical ? 'vertical' : 'horizontal' })
      await h.chrome.evaluate((id) => window.scb.invoke('tabs:activate', id), ids[4]!)
      await shoot(`browser-${vertical ? 'side' : 'top'}-${theme}`, null)
    }
    await setSetting(h, { tabLayout: 'vertical' })
    for (const name of pages) {
      await go(h, `sc://${name}`)
      const page = await h.page(`sc://${name.split('/')[0]}`)
      await page.waitForLoadState()
      await shoot(`${name.replace(/[/#]+/g, '-')}-${theme}`, page)
    }
    // A conversation, so the chat isn't only its start.
    if (theme === 'light') {
      mock.queue.push('Here is a short answer.\n\n- One point\n- Another point\n\nAnd a closing line.')
      await go(h, 'sc://assistant')
      const chat = await h.page('sc://assistant')
      const box = chat.getByRole('textbox', { name: 'Message the assistant' })
      await box.fill('Tell me something short')
      await box.press('Enter')
      await chat.getByText('And a closing line.').waitFor()
      await shoot(`assistant-reply-${theme}`, chat)
    }
  }
  await setSetting(h, { theme: 'light' })
  // Narrow, as on a small laptop.
  await size(900, 760)
  for (const name of ['assistant', 'settings', 'bookmarks']) {
    await go(h, `sc://${name}`)
    await shoot(`${name}-narrow`, await h.page(`sc://${name}`))
  }
})

const reportReply = (title: string) => ['Here it is.', '```scterra-report', JSON.stringify({ title, summary: `A short overview of ${title.toLowerCase()}, with the main points first.`, theme: 'clean', blocks: [{ type: 'paragraph', text: 'Body text.' }] }), '```'].join('\n')

test('the assistant: sidebar, projects, artifacts and the side panel', async () => {
  test.setTimeout(300_000)
  h = await launch()
  mock = await startAiMock()
  site = await serveSite({ '/recipe': titled('Lemon and herb roast chicken', '<p>Roast it for an hour.</p>'.repeat(30)), '/asks': titled('News site', '<script>Notification.requestPermission()</script><p>Breaking news.</p>') })
  await size(1440, 900)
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
  await setSetting(h, { saveChats: true })

  // The empty assistant first, as someone new sees it.
  await go(h, 'sc://assistant')
  let page = await h.page('sc://assistant')
  await shoot('assistant-new-light', page)

  await h.chrome.evaluate(async (reply) => {
    const chats: [string, string, string][] = [
      ['chat-a', 'Plan a long weekend in Lisbon', reply],
      ['chat-b', 'Explain how compound interest works', 'It grows on itself.'],
      ['chat-c', 'Write a polite reply to my landlord', 'Here is a draft.'],
      ['chat-d', 'Make a page for my bake sale', 'Here is a page.\n````scterra-file name="index.html"\n<!doctype html><title>Bake sale</title><h1>Bake sale on Saturday</h1>\n````'],
      ['chat-e', 'Compare two laptops for university', 'The first is lighter.']
    ]
    for (const [id, ask, answer] of chats) await window.scb.invoke('chats:save', id, [{ role: 'user', content: ask }, { role: 'assistant', content: answer }])
  }, reportReply('Lisbon weekend plan'))
  await go(h, 'sc://assistant')
  page = await h.page('sc://assistant')
  await page.getByRole('navigation', { name: 'Saved chats' }).getByRole('link').first().waitFor()
  const project = await page.evaluate(async () => {
    const api = (window as any).scbInternal
    const made = await api.invoke('projects:create', 'Kitchen renovation')
    await api.invoke('projects:update', made.id, { description: 'Quotes, measurements and ideas for the new kitchen.', instructions: 'Use metric. Keep answers short, with prices in AUD.' })
    await api.invoke('projects:create', 'Biology exam')
    await api.invoke('chats:flag', 'chat-b', { pinned: true })
    await api.invoke('chats:flag', 'chat-e', { project: made.id })
    return made.id as string
  })
  for (const theme of ['light', 'dark'] as const) {
    await setSetting(h, { theme })
    await go(h, 'sc://assistant')
    page = await h.page('sc://assistant')
    await page.getByRole('navigation', { name: 'Saved chats' }).waitFor()
    await shoot(`assistant-sidebar-${theme}`, page)
    await go(h, 'sc://assistant/?view=projects')
    await shoot(`projects-${theme}`, await h.page('sc://assistant'))
    await go(h, `sc://assistant/?project=${project}`)
    await shoot(`project-${theme}`, await h.page('sc://assistant'))
    await go(h, 'sc://assistant/?view=artifacts')
    await shoot(`artifacts-${theme}`, await h.page('sc://assistant'))
    await go(h, 'sc://assistant/?chat=chat-e')
    await shoot(`chat-in-project-${theme}`, await h.page('sc://assistant'))
  }
  await setSetting(h, { theme: 'light' })

  // The side panel beside a page: empty, then with a reply.
  await go(h, site.url('/recipe'))
  await shortcut(h, 'A', ['control', 'shift'])
  await h.chrome.getByRole('complementary', { name: 'Assistant' }).waitFor()
  await shoot('panel-empty-light', await h.page('/recipe'))
  await setSetting(h, { theme: 'dark' })
  await shoot('panel-empty-dark', await h.page('/recipe'))
  await setSetting(h, { theme: 'light' })
  mock.queue.push('It roasts a chicken with lemon and herbs.\n\n- An hour in the oven\n- Rest it before carving')
  const box = h.chrome.getByRole('textbox', { name: 'Message the assistant' })
  await box.fill('What is this about?')
  await box.press('Enter')
  await h.chrome.getByText('Rest it before carving').waitFor()
  await shoot('panel-reply-light', await h.page('/recipe'))
  await h.chrome.getByRole('button', { name: 'Saved chats' }).click()
  await shoot('panel-chats-light', await h.page('/recipe'))
  await h.chrome.getByRole('button', { name: 'Close assistant' }).click()

  // A site asking for notifications as it loads: a crossed bell, not a popup.
  await go(h, site.url('/asks'))
  await wait(800)
  await shoot('quiet-bell-light', await h.page('/asks'))
})

test('downloads, the hiding toolbar and the terminal', async () => {
  test.setTimeout(240_000)
  const { createServer } = await import('node:http')
  // A file that comes slowly, so its progress can be seen.
  const slow = createServer((req, res) => {
    if (req.url === '/slow.zip') {
      res.writeHead(200, { 'content-type': 'application/zip', 'content-length': String(4_000_000), 'content-disposition': 'attachment; filename="photos-2026.zip"' })
      let sent = 0
      const timer = setInterval(() => {
        if (sent >= 4_000_000 || res.destroyed) return clearInterval(timer), res.end()
        res.write(Buffer.alloc(40_000))
        sent += 40_000
      }, 100)
      return
    }
    if (req.url === '/done.pdf') {
      res.writeHead(200, { 'content-type': 'application/octet-stream', 'content-disposition': 'attachment; filename="report.pdf"' })
      return res.end(Buffer.alloc(240_000))
    }
    res.writeHead(200, { 'content-type': 'text/html' })
    res.end('<!doctype html><title>Downloads</title><h1>Downloads</h1><a id="a" href="/done.pdf">PDF</a> <a id="b" href="/slow.zip">Zip</a>')
  })
  await new Promise<void>((r) => slow.listen(0, '127.0.0.1', r))
  const port = (slow.address() as { port: number }).port
  h = await launch()
  await size(1440, 900)
  await setSetting(h, { downloadDir: h.profile })
  await go(h, `http://127.0.0.1:${port}/`)
  const page = await h.page(`127.0.0.1:${port}`)
  await page.locator('#a').click()
  await wait(1200)
  await page.locator('#b').click()
  await wait(2500)
  const overlay = await h.overlay()
  if (!(await overlay.getByRole('dialog', { name: 'Downloads' }).isVisible().catch(() => false))) await h.chrome.getByRole('button', { name: /^Downloads/ }).click()
  await shoot('downloads-panel-light', page)
  await overlay.screenshot({ path: join(OUT, 'downloads-panel-overlay-light.png') })
  await setSetting(h, { theme: 'dark' })
  await wait(400)
  await overlay.screenshot({ path: join(OUT, 'downloads-panel-overlay-dark.png') })
  await shoot('downloads-panel-dark', page)
  await setSetting(h, { theme: 'light' })
  await h.chrome.evaluate(() => (document.activeElement as HTMLElement | null)?.blur())

  // The toolbar hidden, then shown.
  await setSetting(h, { toolbarAutoHide: true })
  await h.chrome.evaluate(() => (document.activeElement as HTMLElement | null)?.blur())
  await wait(800)
  await shoot('toolbar-hidden-light', page)
  await h.chrome.getByTestId('toolbar-edge').hover()
  await shoot('toolbar-shown-light', page)
  await setSetting(h, { toolbarAutoHide: false })
  slow.close()
})

test('the terminal in Terra Code', async () => {
  test.setTimeout(120_000)
  h = await launch()
  mock = await startAiMock()
  await size(1440, 900)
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
  const { mkdtempSync } = await import('node:fs')
  const folder = mkdtempSync(join(tmpdir(), 'scb-term-'))
  writeFileSync(join(folder, 'package.json'), '{"name":"demo","scripts":{"dev":"vite"}}')
  await setSetting(h, { coderFolder: folder, coderMode: 'edits', saveChats: true, coderNotify: false })
  await go(h, 'sc://assistant/?mode=code')
  const page = await h.page('sc://assistant')
  await page.getByRole('button', { name: 'Terminal', exact: true }).click()
  const terminal = page.getByRole('region', { name: 'Terminal' })
  await terminal.locator('.xterm').click()
  await page.keyboard.type('ls -la && echo "ready on http://localhost:5173"')
  await page.keyboard.press('Enter')
  await wait(1200)
  for (const theme of ['light', 'dark'] as const) {
    await setSetting(h, { theme })
    await wait(600)
    await shoot(`terminal-${theme}`, page)
  }
})
