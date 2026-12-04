// Reference screenshots of the original Electron app, for comparison with the Rust port.
import { execFileSync } from 'node:child_process'
import { mkdirSync, writeFileSync } from 'node:fs'
import { join } from 'node:path'
import { test, type Page } from '@playwright/test'
import { go, launch, serveSite, setSetting, shortcut, titled, type Harness, type Site } from './app'

const OUT = process.env.SCB_SHOTS_OUT ?? '/tmp/scb-shots'
mkdirSync(OUT, { recursive: true })
let h: Harness
let site: Site | null = null
test.afterEach(async () => {
  await h?.close().catch(() => undefined)
  site?.server.close()
})
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms))
const size = (w: number, ht: number) => h.app.evaluate(({ BrowserWindow }, [a, b]) => BrowserWindow.getAllWindows()[0]!.setSize(a!, b!), [w, ht])
const root = (name: string) => {
  try {
    execFileSync('import', ['-window', 'root', join(OUT, `${name}.png`)])
  } catch (e) {
    writeFileSync(join(OUT, `${name}.error.txt`), String(e))
  }
}
const shot = async (page: Page, name: string) => {
  await wait(500)
  await page.screenshot({ path: join(OUT, `${name}.png`) }).catch((e: Error) => writeFileSync(join(OUT, `${name}.error.txt`), e.message))
}
const dump = async (page: Page, name: string) => {
  const html = await page.evaluate(() => document.documentElement.outerHTML).catch((e: Error) => e.message)
  writeFileSync(join(OUT, `${name}.html`), html)
}

test('reference captures', async () => {
  test.setTimeout(600_000)
  h = await launch()
  site = await serveSite({
    '/': titled('Example page', '<p><a href="/b">A link to the second page</a></p><p>Some words to pick.</p>'),
    '/b': titled('Second page'),
    '/c': titled('Third page'),
    '/file.txt': ''
  })
  await h.app.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0]!.setPosition(0, 0))
  await size(1280, 860)
  await go(h, site.url('/'))
  await wait(800)
  await h.app.evaluate(() => (globalThis as any).scbTabs.create())
  await go(h, site.url('/b'))
  await wait(800)
  await h.app.evaluate(() => (globalThis as any).scbTabs.create())
  await go(h, site.url('/c'))
  await wait(800)
  await shortcut(h, 'D')
  await wait(600)
  await h.chrome.keyboard.press('Escape').catch(() => undefined)
  await wait(300)
  for (const theme of ['light', 'dark'] as const) {
    await setSetting(h, { theme, verticalTabs: true })
    await wait(800)
    await dump(h.chrome, `chrome-vertical-${theme}`)
    root(`window-vertical-${theme}`)
    await setSetting(h, { verticalTabs: false })
    await wait(800)
    await dump(h.chrome, `chrome-horizontal-${theme}`)
    root(`window-horizontal-${theme}`)
    const omnibox = h.chrome.getByRole('combobox', { name: 'Search or enter address' })
    await omnibox.click()
    await omnibox.fill('exam')
    await wait(800)
    root(`omnibox-${theme}`)
    await omnibox.press('Escape')
    await omnibox.press('Escape')
    await wait(300)
  }
  await setSetting(h, { theme: 'light', verticalTabs: true })
  await wait(500)
  // A finished download for the downloads page.
  await go(h, site.url('/file.txt'))
  await wait(1500)
  await h.chrome.keyboard.press('Escape').catch(() => undefined)
  const pages = ['newtab', 'history', 'bookmarks', 'downloads', 'reading', 'archive', 'settings/#browsing', 'settings/#appearance', 'settings/#tabs', 'settings/#search', 'settings/#privacy', 'settings/#sites', 'settings/#performance', 'settings/#data', 'settings/#keyboard', 'settings/#about']
  for (const theme of ['light', 'dark'] as const) {
    await setSetting(h, { theme })
    for (const name of pages) {
      await go(h, `sc://${name}`)
      await wait(1200)
      const slug = name.replace(/[^a-z]+/g, '-').replace(/-$/, '')
      const page = await h.page(`sc://${name.split('/')[0]}`).catch(() => null)
      if (page) {
        await shot(page, `page-${slug}-${theme}`)
        if (theme === 'light') await dump(page, `page-${slug}`)
      }
      root(`window-${slug}-${theme}`)
      if (theme === 'dark' && !name.startsWith('newtab') && !name.startsWith('history')) continue
    }
  }
  await setSetting(h, { theme: 'light' })
  await size(700, 760)
  await go(h, 'sc://history')
  await wait(1200)
  root('window-history-narrow')
  await size(1280, 860)
  await go(h, site.url('/'))
  await wait(800)
  await shortcut(h, 'P')
  await wait(2500)
  root('print-dialog')
})
