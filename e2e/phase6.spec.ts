import { existsSync, mkdtempSync, readdirSync, readFileSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createServer, type Server } from 'node:http'
import type { AddressInfo } from 'node:net'
import { expect, test } from '@playwright/test'
import { startAiMock, type AiMock } from './aiMock'
import { activeTab, go, launch, omnibox, serveSite, setSetting, titled, type Harness, type Site } from './app'

let h: Harness
let site: Site
let mock: AiMock

test.beforeEach(async () => {
  mock = await startAiMock()
  site = await serveSite({ '/alpha': titled('Alpha page'), '/beta': titled('Beta page') })
  h = await launch()
})

test.afterEach(async () => {
  await h.close().catch(() => undefined)
  mock.server.closeAllConnections()
  mock.server.close()
  site.server.close()
})

const rule = (domain: string, when = 'always') => ({ id: domain, domain, when, days: [0, 1, 2, 3, 4, 5, 6], start: '00:00', end: '23:59' })
const blocker = (patch: Record<string, unknown>) => ({ enabled: true, rules: [], messages: [], categories: [], categoryMode: 'off', allowlist: [], ...patch })

test('the star edits the name, and bookmarks can be grouped and edited from the bar', async () => {
  await go(h, site.url('/alpha'))
  await expect(activeTab(h)).toContainText('Alpha page')
  await h.chrome.getByRole('button', { name: 'Bookmark this page' }).click()
  const overlay = await h.overlay()
  const dialog = overlay.getByRole('dialog', { name: 'Edit bookmark' })
  await expect(dialog).toBeVisible()
  await expect(dialog.getByRole('textbox', { name: 'Bookmark address' })).toHaveCount(0)
  await dialog.getByRole('textbox', { name: 'Bookmark name' }).fill('Renamed')
  await dialog.getByRole('button', { name: 'Save' }).click()
  const bar = h.chrome.getByRole('toolbar', { name: 'Bookmarks' })
  await expect(bar.getByRole('button', { name: 'Renamed' })).toBeVisible()

  await go(h, 'sc://bookmarks')
  const page = await h.page('sc://bookmarks')
  await page.getByRole('button', { name: 'New folder' }).click()
  await page.getByRole('textbox', { name: 'New folder name' }).fill('Work')
  await page.getByRole('button', { name: 'Add folder' }).click()
  await page.getByRole('button', { name: 'Folder for Renamed' }).click()
  await page.getByRole('menuitemradio', { name: 'Work' }).click()
  await expect(page.getByRole('region', { name: 'Work' }).getByText('Renamed')).toBeVisible()
  await expect(bar.getByRole('button', { name: 'Work' })).toBeVisible()
  await expect(bar.getByRole('button', { name: 'Renamed' })).toHaveCount(0)

  await page.getByRole('button', { name: 'Edit', exact: true }).click()
  await page.getByRole('textbox', { name: 'Bookmark address' }).fill(site.url('/beta'))
  await page.getByRole('button', { name: 'Save' }).click()
  await expect(page.getByTitle(site.url('/beta'))).toHaveText(site.url('/beta').replace('http://', ''))
})

test('bookmarks drag along the bar and into a group', async () => {
  await go(h, 'sc://bookmarks')
  await h.chrome.evaluate(
    async (urls) => {
      for (const url of urls) await window.scb.invoke('bookmarks:toggle', url, url.slice(-4))
    },
    [site.url('/one'), site.url('/two')]
  )
  const bar = h.chrome.getByRole('toolbar', { name: 'Bookmarks' })
  await bar.getByRole('button', { name: '/two' }).dragTo(bar.getByRole('button', { name: '/one' }), { targetPosition: { x: 2, y: 8 } })
  await expect(bar.getByRole('button')).toHaveText(['/two', '/one'])

  const page = await h.page('sc://bookmarks')
  await page.getByRole('button', { name: 'New folder' }).click()
  await page.getByRole('textbox', { name: 'New folder name' }).fill('Work')
  await page.getByRole('button', { name: 'Add folder' }).click()
  await bar.getByRole('button', { name: '/one' }).dragTo(bar.getByRole('button', { name: 'Work' }))
  await expect(bar.getByRole('button', { name: '/one' })).toHaveCount(0)
})

test('a blocked site shows a message, and both ways out work', async () => {
  await setSetting(h, { blocker: blocker({ rules: [rule('127.0.0.1')], messages: ['Back to work'] }) })
  await go(h, site.url('/alpha'))
  const page = await h.page('sc://blocked')
  await expect(page.getByRole('heading', { name: 'Back to work' })).toBeVisible()
  await expect(omnibox(h)).toHaveValue(site.url('/alpha'))

  await page.getByRole('button', { name: 'Go to a new tab' }).click()
  await expect(activeTab(h)).toContainText('New tab')

  await go(h, site.url('/alpha'))
  const again = await h.page('sc://blocked')
  await again.getByRole('button', { name: 'Continue for 15 minutes' }).click()
  await expect(activeTab(h)).toContainText('Alpha page')
})

test('the allowlist beats a rule, and Focus Mode rules wait for Focus Mode', async () => {
  await setSetting(h, { blocker: blocker({ rules: [rule('127.0.0.1')], allowlist: ['127.0.0.1'] }) })
  await go(h, site.url('/alpha'))
  await expect(activeTab(h)).toContainText('Alpha page')

  await setSetting(h, { blocker: blocker({ rules: [rule('127.0.0.1', 'focus')] }) })
  await go(h, site.url('/beta'))
  await expect(activeTab(h)).toContainText('Beta page')
  await setSetting(h, { focusMode: true })
  await go(h, site.url('/alpha'))
  await expect((await h.page('sc://blocked')).getByText('Focus Mode')).toBeVisible()
})

test('a category check sends only the site name, once per site', async () => {
  await go(h, 'sc://ai')
  const ai = await h.page('sc://ai')
  await ai.getByRole('combobox', { name: 'Provider', exact: true }).selectOption('custom')
  await ai.getByRole('textbox', { name: 'Name', exact: true }).fill('Mock AI')
  await ai.getByRole('textbox', { name: 'Base URL' }).fill(`${mock.url}/v1`)
  await ai.getByRole('button', { name: 'Add provider' }).click()
  const picker = ai.getByRole('combobox', { name: 'Chat model for Mock AI' })
  await expect(ai.getByText('Connected, 1 model available')).toBeVisible()
  await picker.selectOption('mock-model')
  await expect(picker).toHaveValue('mock-model')

  // Local addresses are never sent, so this goes to a made-up site that fails to load.
  const before = mock.requests.length
  await setSetting(h, { httpsOnly: false, blocker: blocker({ categories: ['Games'], categoryMode: 'always' }) })
  mock.queue = ['{"category":"Games"}']
  await go(h, 'http://games.invalid/some/page?x=1')
  const page = await h.page('sc://blocked')
  await expect(page.getByText('looks like Games')).toBeVisible()
  expect(mock.requests.length).toBe(before + 1)
  expect(mock.requests.at(-1)?.body.messages?.at(-1)?.content).toBe('games.invalid')

  await page.getByRole('button', { name: 'Go to a new tab' }).click()
  await go(h, 'http://games.invalid/another')
  await expect(await h.page('sc://blocked')).toBeTruthy()
  expect(mock.requests.length).toBe(before + 1)
})

test('the VPN covers just the browser unless the person chooses the whole computer', async () => {
  await go(h, 'sc://vpn')
  const page = await h.page('sc://vpn')
  const section = page.getByRole('region', { name: 'What the VPN covers' })
  await expect(section.getByRole('radio', { name: /Just scTerra/ })).toBeChecked()
  await expect(section.getByRole('radio', { name: /System proxy/ })).toHaveCount(0)
  await section.getByRole('radio', { name: /This whole computer/ }).check()
  await expect(section.getByRole('radio', { name: /System proxy/ })).toBeChecked()
  await expect(section.getByRole('radio', { name: /TUN/ })).not.toBeChecked()
  await expect(page.getByRole('region', { name: 'Status' })).toContainText('follow the system proxy')
  await section.getByRole('radio', { name: /Just scTerra/ }).check()
  await expect(page.getByRole('region', { name: 'Status' })).toContainText('Only scTerra uses this')
})

test('with a connection added, the VPN carries pages through it and turns off cleanly', async () => {
  const seen: string[] = []
  const proxy: Server = createServer((req, res) => {
    seen.push(req.url ?? '')
    if (req.url?.endsWith('/generate_204')) return void res.writeHead(204).end()
    res.writeHead(200, { 'content-type': 'text/html' })
    res.end('<!doctype html><title>Through the proxy</title>')
  })
  await new Promise<void>((r) => proxy.listen(0, '127.0.0.1', r))
  const { port } = proxy.address() as AddressInfo

  await expect(h.chrome.getByRole('button', { name: /^VPN/ })).toHaveCount(0)
  await go(h, 'sc://vpn')
  const page = await h.page('sc://vpn')
  await page.getByRole('textbox', { name: 'Connection links' }).fill(`http://127.0.0.1:${port}#Local\nhysteria2://x@y:1`)
  await page.getByRole('button', { name: 'Add links' }).click()
  await expect(page.getByRole('status')).toContainText('Added 1, skipped 1')
  await expect(h.chrome.getByRole('button', { name: /^VPN/ })).toBeVisible()

  await page.getByRole('button', { name: 'Ping', exact: true }).click()
  await expect(page.locator('li').getByText(/\d+ ms/)).toBeVisible()

  await page.getByRole('switch', { name: 'VPN' }).click()
  await expect(h.chrome.getByRole('button', { name: 'VPN: on, Local' })).toBeVisible()
  await setSetting(h, { httpsOnly: false })
  await h.chrome.evaluate(() => window.scb.invoke('tabs:create'))
  await go(h, 'http://vpn-check.example/')
  await expect(activeTab(h)).toContainText('Through the proxy')
  expect(seen.some((url) => url.includes('vpn-check.example'))).toBe(true)

  await page.getByRole('switch', { name: 'VPN' }).click()
  await expect(h.chrome.getByRole('button', { name: 'VPN: off' })).toBeVisible()
  const count = seen.length
  await go(h, site.url('/alpha'))
  await expect(activeTab(h)).toContainText('Alpha page')
  expect(seen.length).toBe(count)
  proxy.closeAllConnections()
  proxy.close()
})

test('bookmarks show the site icon, saved so nothing is contacted to draw it', async () => {
  const png = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==', 'base64')
  const server = createServer((req, res) => {
    if (req.url === '/favicon.ico') {
      res.writeHead(200, { 'content-type': 'image/png' })
      res.end(png)
    } else {
      res.writeHead(200, { 'content-type': 'text/html' })
      res.end('<!doctype html><title>Icon site</title>')
    }
  })
  await new Promise<void>((r) => server.listen(0, '127.0.0.1', r))
  const { port } = server.address() as AddressInfo
  await h.chrome.evaluate((url) => window.scb.invoke('bookmarks:toggle', url, 'Icon site'), `http://127.0.0.1:${port}/never-visited`)
  const icon = h.chrome.getByRole('toolbar', { name: 'Bookmarks' }).locator('img')
  await expect(icon).toHaveAttribute('src', /^data:image\/png;base64,/)
  server.close()
})

test('a private window keeps no history, shows it is private, and clears up after itself', async () => {
  await h.close()
  const dir = mkdtempSync(join(tmpdir(), 'scterra-private-'))
  writeFileSync(join(dir, 'seed.json'), JSON.stringify({ settings: { accent: 'iris', newTab: { widgets: [{ id: 'ai', size: 'full' }, { id: 'search', size: 'full' }] } }, bookmarks: [{ url: 'https://kept.example/', title: 'Kept' }] }))
  h = await launch(undefined, [`--private=${dir}`])
  await expect(h.chrome.getByText('Private', { exact: true })).toBeVisible()
  await expect(h.chrome.getByRole('toolbar', { name: 'Bookmarks' }).getByRole('button', { name: 'Kept' })).toBeVisible()
  await expect(h.chrome.locator('html')).toHaveAttribute('data-accent', 'iris')
  expect(await h.app.evaluate(({ app }) => app.getPath('userData'))).toBe(dir)
  const page = await h.page('sc://newtab')
  await expect(page.getByText('This window is private')).toBeVisible()
  await expect(page.getByRole('region', { name: 'Quick AI' })).toHaveCount(0)

  await go(h, site.url('/alpha'))
  await expect(activeTab(h)).toContainText('Alpha page')
  await go(h, 'sc://history')
  const history = await h.page('sc://history')
  await expect(history.getByText('Alpha page')).toHaveCount(0)
  await h.close()
  await expect.poll(() => existsSync(dir), { timeout: 15000 }).toBe(false)
})

test('the private window command starts a separate copy of the app', async () => {
  const before = new Set(readdirSync(tmpdir()).filter((name) => name.startsWith('scterra-private-')))
  await h.app.evaluate(() => (globalThis as unknown as { scbActions: { openPrivateWindow(): void } }).scbActions.openPrivateWindow())
  const created = () => readdirSync(tmpdir()).find((name) => name.startsWith('scterra-private-') && !before.has(name))
  await expect.poll(created).toBeTruthy()
  const pidFile = join(tmpdir(), created()!, 'owner.pid')
  await expect.poll(() => existsSync(pidFile), { timeout: 10000 }).toBe(true)
  const pid = Number(readFileSync(pidFile, 'utf8'))
  expect(pid).not.toBe(await h.app.evaluate(() => process.pid))
  const folder = join(tmpdir(), created()!)
  process.kill(pid)
  // The watcher clears up after a crash too.
  await expect.poll(() => existsSync(folder), { timeout: 15000 }).toBe(false)
})

test('PDFs open in the scTerra viewer, with text, paging and zoom', async () => {
  await go(h, site.url('/report.pdf'))
  const page = await h.page('sc://pdf')
  await expect(omnibox(h)).toHaveValue(site.url('/report.pdf'))
  await expect(activeTab(h)).toContainText('report.pdf')
  const bar = page.getByRole('toolbar', { name: 'PDF' })
  await expect(bar).toContainText('of 1')
  await expect(page.locator('.textLayer')).toContainText('marigold')
  await expect.poll(() => page.locator('canvas[aria-label="Page 1"]').evaluate((c: HTMLCanvasElement) => c.width)).toBeGreaterThan(300)
  const zoom = bar.getByLabel('Zoom', { exact: true })
  const before = await zoom.textContent()
  await bar.getByRole('button', { name: 'Zoom in' }).click()
  await expect(zoom).not.toHaveText(before!)
})
