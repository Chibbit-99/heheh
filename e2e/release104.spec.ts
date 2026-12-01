import { createServer, type Server } from 'node:http'
import type { AddressInfo } from 'node:net'
import { expect, test } from '@playwright/test'
import { go, launch, serveSite, setSetting, titled, type Harness, type Site } from './app'

let h: Harness
let site: Site | null = null
let extra: Server | null = null

test.afterEach(async () => {
  await h?.close().catch(() => undefined)
  site?.server.close()
  site = null
  extra?.close()
  extra = null
})

const main = <T, A = undefined>(fn: (g: any, arg: A) => T, arg?: A) => h.app.evaluate((_, [source, value]) => eval(source as string)(globalThis, value), [fn.toString(), arg] as const) as Promise<Awaited<T>>
const tabIds = () => main((g) => g.scbTabs.snapshot().tabs.map((tab: { id: number }) => tab.id) as number[])
const titles = () => main((g) => g.scbTabs.snapshot().tabs.map((tab: { title: string }) => tab.title) as string[])

/** Native menus can't be clicked from a test: keep the template instead, to click its rows from here. */
const keepMenus = () =>
  h.app.evaluate(({ Menu }) => {
    Menu.buildFromTemplate = ((template: unknown) => {
      ;(globalThis as unknown as { lastMenu: unknown }).lastMenu = template
      return { popup: () => undefined, append: () => undefined }
    }) as never
  })
const clickMenu = (path: string[]) =>
  h.app.evaluate((_, labels) => {
    type Row = { label?: string; click?: () => void; submenu?: Row[] }
    let rows = (globalThis as unknown as { lastMenu: Row[] }).lastMenu
    for (const [index, label] of labels.entries()) {
      const row = rows.find((one) => one.label === label)
      if (!row) throw new Error(`No menu row ${label}`)
      if (index === labels.length - 1) row.click!()
      else rows = row.submenu!
    }
  }, path)

test('a folded group shows its tabs’ icons, takes a colour from its menu, and closing it offers it back', async () => {
  h = await launch()
  site = await serveSite({ '/a': titled('Alpha'), '/b': titled('Beta'), '/c': titled('Gamma') })
  await setSetting(h, { tabLayout: 'vertical', verticalTabsCollapsed: false })
  for (const path of ['/a', '/b', '/c']) await h.chrome.evaluate((url) => window.scb.invoke('tabs:create', url), site.url(path))
  const ids = await tabIds()
  await h.chrome.evaluate(([a, b]) => Promise.all([window.scb.invoke('tabs:set-group', a!, 'Trip'), window.scb.invoke('tabs:set-group', b!, 'Trip')]), [ids[1], ids[2]])
  const header = h.chrome.getByRole('button', { name: /Trip group, 2 tabs/ })
  await expect(header).toHaveText('Trip')
  await expect(header.getByTestId('folded-icons')).toHaveCount(0)

  // Folded, it shows what's inside as icons rather than a count.
  await setSetting(h, { collapsedTabGroups: ['Trip'] })
  await expect(header.getByTestId('folded-icons').locator('> *')).toHaveCount(2)
  await expect(header).toHaveText('Trip')

  // A colour from the group's menu: a dot by its name, kept when it's renamed.
  await setSetting(h, { collapsedTabGroups: [] })
  await keepMenus()
  await h.chrome.evaluate(() => void window.scb.invoke('tabs:group-menu', 'Trip'))
  await expect.poll(() => h.app.evaluate(() => Array.isArray((globalThis as unknown as { lastMenu: unknown }).lastMenu))).toBe(true)
  await clickMenu(['Colour', 'Blue'])
  await expect(header.locator('[data-group-colour="blue"]')).toBeVisible()
  await h.chrome.evaluate(() => window.scb.invoke('tabs:rename-group', 'Trip', 'Holiday'))
  await expect.poll(() => h.chrome.evaluate(() => window.scb.invoke('settings:get').then((s: any) => s.tabGroupColours))).toEqual({ Holiday: 'blue' })

  // Closing the group says so, with Reopen bringing its tabs back together.
  await main((g) => g.scbActions.closeGroup('Holiday', true))
  await expect.poll(titles).not.toContain('Alpha')
  const overlay = await h.overlay()
  await overlay.getByRole('status').getByRole('button', { name: 'Reopen' }).click()
  await expect.poll(() => main((g) => g.scbTabs.snapshot().tabs.filter((tab: { group: string | null }) => tab.group === 'Holiday').length)).toBe(2)
})

test('closing several tabs offers them back, and tab search finds closed tabs to reopen', async () => {
  h = await launch()
  site = await serveSite({ '/a': titled('Alpha'), '/b': titled('Beta'), '/c': titled('Gamma') })
  for (const path of ['/a', '/b', '/c']) await h.chrome.evaluate((url) => window.scb.invoke('tabs:create', url), site.url(path))
  await expect.poll(titles).toEqual(expect.arrayContaining(['Alpha', 'Beta', 'Gamma']))
  const before = (await tabIds()).length
  await main((g) => {
    const mark = g.scbTabs.rememberedCount
    g.scbActions.closedMany(g.scbTabs.closeOthers(g.scbTabs.snapshot().activeId), g.scbTabs.rememberedCount - mark)
  })
  await expect.poll(async () => (await tabIds()).length).toBe(1)
  const overlay = await h.overlay()
  const toast = overlay.getByRole('status')
  await expect(toast).toContainText(`Closed ${before - 1} tabs`)
  await toast.getByRole('button', { name: 'Reopen' }).click()
  // The empty new tab doesn't come back; the pages do, in their order.
  await expect.poll(titles).toEqual(['Gamma', 'Alpha', 'Beta'])

  // A closed tab turns up under the open ones in tab search, and Enter brings it back.
  const gamma = await main((g) => g.scbTabs.snapshot().tabs.find((tab: { title: string }) => tab.title === 'Gamma').id as number)
  await main((g, id) => g.scbTabs.close(id), gamma)
  await expect.poll(titles).not.toContain('Gamma')
  await h.chrome.evaluate(() => window.scb.invoke('tabs:search'))
  const search = overlay.getByRole('dialog', { name: 'Search tabs' })
  await search.getByRole('combobox', { name: 'Search tabs' }).fill('gamma')
  await expect(search.getByText('Closed and put away')).toBeVisible()
  await expect(search.getByRole('option', { name: 'Gamma, closed' })).toBeVisible()
  await search.getByRole('combobox', { name: 'Search tabs' }).press('Enter')
  await expect.poll(titles).toContain('Gamma')
})

test('the palette lists what’s used often first, and a setting it changes can be undone', async () => {
  h = await launch()
  const overlay = await h.overlay()
  const palette = overlay.getByRole('dialog', { name: 'Command palette' })
  const box = palette.getByRole('combobox', { name: 'Type a command' })
  for (let i = 0; i < 2; i++) {
    await main((g) => g.scbActions.togglePalette())
    await box.fill('show or hide bookmarks bar')
    await box.press('Enter')
    await expect(palette).toHaveCount(0)
  }
  await main((g) => g.scbActions.togglePalette())
  await expect(palette.getByText('Used often')).toBeVisible()
  await expect(palette.getByRole('option').first()).toHaveText(/Show or hide bookmarks bar/)
  await expect(palette.getByText('All commands')).toBeVisible()

  // A setting from the palette: the note under it puts it back.
  await box.fill('theme: dark')
  await box.press('Enter')
  await expect.poll(() => h.chrome.evaluate(() => window.scb.invoke('settings:get').then((s: any) => s.theme))).toBe('dark')
  await overlay.getByRole('status').getByRole('button', { name: 'Undo' }).click()
  await expect.poll(() => h.chrome.evaluate(() => window.scb.invoke('settings:get').then((s: any) => s.theme))).toBe('system')
})

test('a chat found by what was said opens on that message, with the words marked', async () => {
  h = await launch()
  await h.chrome.evaluate(async () => {
    const turns = [{ role: 'user', content: 'Plant care' }, { role: 'assistant', content: 'Water the fern weekly.' }]
    for (let i = 0; i < 12; i++) turns.push({ role: 'user', content: `More question ${i}` }, { role: 'assistant', content: `A long answer ${i}. `.repeat(40) })
    await window.scb.invoke('chats:save', 'chat-one', turns)
  })
  await go(h, 'sc://assistant')
  const page = await h.page('sc://assistant')
  await page.getByRole('navigation', { name: 'Assistant' }).getByRole('button', { name: 'Search chats' }).click()
  await page.getByRole('searchbox', { name: 'Search chats' }).fill('fern')
  const result = page.getByRole('navigation', { name: 'Saved chats' }).getByRole('link', { name: 'Plant care' })
  await expect(result).toHaveAttribute('href', /find=fern/)
  await result.click()
  const chat = await h.page('chat=chat-one')
  await expect.poll(() => chat.evaluate(() => CSS.highlights.has('sc-found'))).toBe(true)
  // Scrolled up to it, rather than left at the end.
  await expect(chat.locator('[data-turn="1"]')).toBeInViewport()
  await expect.poll(() => chat.evaluate(() => location.search)).not.toContain('find=')
})

test('a tab’s page goes into a project, and a page’s highlights go out as Markdown or into one', async () => {
  h = await launch()
  site = await serveSite({ '/a': titled('Alpha', '<p>Budget notes: twelve thousand.</p>') })
  await go(h, 'sc://assistant')
  const assistant = await h.page('sc://assistant')
  const project = await assistant.evaluate(async () => ((await (window as any).scbInternal.invoke('projects:create', 'Trip')) as { id: string }).id)
  await go(h, site.url('/a'))
  await expect.poll(titles).toContain('Alpha')
  const id = await main((g) => g.scbTabs.snapshot().activeId as number)
  await keepMenus()
  await h.chrome.evaluate((tab) => void window.scb.invoke('tabs:context-menu', tab), id)
  await expect.poll(() => h.app.evaluate(() => Array.isArray((globalThis as unknown as { lastMenu: unknown }).lastMenu))).toBe(true)
  await clickMenu(['Add to project', 'Trip'])
  await expect.poll(() => main((g, wanted) => g.scbCore.projects.get(wanted).files.map((file: { name: string }) => file.name), project)).toEqual(['Alpha.md'])
  expect(await main((g, wanted) => g.scbCore.projects.get(wanted).files[0].content as string, project)).toContain('Budget notes: twelve thousand.')

  await main((g, url) => g.scbCore.highlights.add(url, 'Alpha', 'An important line'), site.url('/a'))
  await go(h, 'sc://highlights')
  const highlights = await h.page('sc://highlights')
  await highlights.getByRole('button', { name: 'More for this page' }).click()
  await highlights.getByRole('menuitem', { name: 'Copy as Markdown' }).click()
  await expect(highlights.getByRole('status')).toHaveText('Copied as Markdown')
  expect(await h.app.evaluate(({ clipboard }) => clipboard.readText())).toContain('> An important line')
  await highlights.getByRole('button', { name: 'More for this page' }).click()
  await highlights.getByRole('menuitem', { name: 'Trip' }).click()
  await expect(highlights.getByRole('status')).toHaveText('Added to Trip')
  await expect.poll(() => main((g, wanted) => g.scbCore.projects.get(wanted).files.map((file: { name: string }) => file.name), project)).toContain('Alpha highlights.md')
})

test('a watched page shows what changed inside a line, and opens on it from its notification', async () => {
  h = await launch()
  site = await serveSite({ '/price': titled('Shop', '<p>Price now 15 dollars</p>') })
  const watch = await main(async (g, url: string) => ((await g.scbCore.watcher.add(url, 'Shop', null)) as { id: string }).id, site.url('/price'))
  await main((g, id) => g.scbCore.watcher.patch(id, { added: ['Price now 12 dollars', 'Free delivery'], removed: ['Price now 15 dollars'], changedAt: Date.now(), unseen: true }), watch)
  await go(h, `sc://watching/?watch=${watch}`)
  const page = await h.page('sc://watching')
  const card = page.locator('[data-focused]')
  await expect(card).toBeVisible()
  const changed = card.getByLabel('What changed')
  await expect(changed.locator('ins')).toHaveText(['12 '])
  await expect(changed.locator('del')).toHaveText(['15 '])
  await expect(changed).toContainText('Free delivery')
  await expect.poll(() => main((g, id) => g.scbCore.watcher.list().find((one: { id: string }) => one.id === id).unseen, watch)).toBe(false)
})

test('a site is darkened from the padlock at once, and left alone again', async () => {
  h = await launch()
  site = await serveSite({ '/': titled('Bright', '<style>html{background:#fff;color:#111}</style><p>White page</p>') })
  await setSetting(h, { httpsOnly: false })
  await go(h, site.url('/'))
  const page = await h.page(site.url('/'))
  const filter = () => page.evaluate(() => getComputedStyle(document.documentElement).filter)
  expect(await filter()).toBe('none')
  await h.chrome.getByRole('button', { name: 'Site controls' }).click()
  const overlay = await h.overlay()
  const panel = overlay.getByRole('dialog', { name: 'Controls for 127.0.0.1' })
  await panel.getByRole('button', { name: /^Site settings/ }).click()
  const dark = panel.getByRole('switch', { name: 'Dark page on 127.0.0.1' })
  await expect(dark).toHaveAttribute('aria-checked', 'false')
  await dark.click()
  await expect.poll(filter).toContain('invert')
  await expect.poll(() => h.chrome.evaluate(() => window.scb.invoke('settings:get').then((s: any) => s.siteDark))).toEqual({ '127.0.0.1': 'darken' })
  await dark.click()
  await expect.poll(filter).toBe('none')
})

test('a finished picture shows small in the downloads panel and can be copied', async () => {
  h = await launch()
  const png = Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAgAAAAICAIAAABLbSncAAAAEklEQVR4nGP4z8CAFWEXHbQSACj/P8Fu7N9hAAAAAElFTkSuQmCC', 'base64')
  extra = createServer((req, res) => {
    if (req.url === '/pic.png') {
      res.writeHead(200, { 'content-type': 'image/png', 'content-disposition': 'attachment; filename="pic.png"' })
      return res.end(png)
    }
    res.writeHead(200, { 'content-type': 'text/html' })
    res.end('<title>Pics</title><a id="dl" href="/pic.png">get</a>')
  })
  await new Promise<void>((resolve) => extra!.listen(0, '127.0.0.1', resolve))
  const url = `http://127.0.0.1:${(extra.address() as AddressInfo).port}/`
  await setSetting(h, { downloadDir: h.profile, httpsOnly: false })
  await go(h, url)
  await (await h.page(url)).locator('#dl').click()
  const overlay = await h.overlay()
  const panel = overlay.getByRole('dialog', { name: 'Downloads' })
  const button = h.chrome.getByRole('button', { name: /^Downloads/ })
  await expect(button).toBeVisible()
  if (!(await panel.isVisible().catch(() => false))) await button.click()
  await expect(panel).toContainText('Done')
  await expect(panel.getByTestId('download-preview')).toHaveAttribute('src', /^data:image\/png/)
  await panel.getByRole('button', { name: 'Copy pic.png' }).click()
  await expect(overlay.getByRole('status')).toContainText('Picture copied')
})

test('split view puts the divider back where it was for the same two sites', async () => {
  h = await launch()
  site = await serveSite({ '/a': titled('Docs'), '/b': titled('App') })
  const other = site.url('/b').replace('127.0.0.1', 'localhost')
  await h.chrome.evaluate((url) => window.scb.invoke('tabs:create', url), site.url('/a'))
  await h.chrome.evaluate((url) => window.scb.invoke('tabs:create', url), other)
  await expect.poll(titles).toEqual(expect.arrayContaining(['Docs', 'App']))
  const [docs, app] = await main((g) => {
    const tabs = g.scbTabs.snapshot().tabs as { id: number; title: string }[]
    return [tabs.find((tab) => tab.title === 'Docs')!.id, tabs.find((tab) => tab.title === 'App')!.id]
  })
  await expect.poll(titles).toEqual(expect.arrayContaining(['Docs', 'App']))
  await main((g, [left, right]) => {
    g.scbTabs.activate(left)
    g.scbTabs.startSplit(right)
    g.scbTabs.setSplitRatio(0.3)
    g.scbTabs.endSplit()
    g.scbTabs.setSplitRatio(0.5)
  }, [docs, app])
  expect(await main((g, [left, right]) => (g.scbTabs.activate(left), g.scbTabs.startSplit(right), g.scbTabs.splitRatio as number), [docs, app])).toBeCloseTo(0.3)
  // The other way round, it's mirrored.
  expect(await main((g, [left, right]) => (g.scbTabs.endSplit(), g.scbTabs.activate(right), g.scbTabs.startSplit(left), g.scbTabs.splitRatio as number), [docs, app])).toBeCloseTo(0.7)
})

test('Settings lists what was changed lately, newest first, each with Reset', async () => {
  h = await launch()
  await h.chrome.evaluate(() => window.scb.invoke('settings:set', { fullAddresses: true }))
  await new Promise((resolve) => setTimeout(resolve, 20))
  await h.chrome.evaluate(() => window.scb.invoke('settings:set', { undoCloseToast: false }))
  await go(h, 'sc://settings')
  const page = await h.page('sc://settings')
  await page.getByRole('button', { name: 'Changed only' }).click()
  const lately = page.getByRole('region', { name: 'Changed lately' })
  await expect(lately.getByRole('listitem')).toHaveCount(2)
  await expect(lately.getByRole('listitem').first()).toContainText('Offer to reopen closed tabs')
  await expect(lately.getByRole('listitem').nth(1)).toContainText('Always show full addresses')
  await lately.getByRole('button', { name: 'Reset Always show full addresses to default' }).click()
  await expect(lately.getByRole('listitem')).toHaveCount(1)
  await expect.poll(() => h.chrome.evaluate(() => window.scb.invoke('settings:get').then((s: any) => s.fullAddresses))).toBe(false)
})

test('a sign-in form in a frame from another site fills from the key menu with that site’s login', async () => {
  h = await launch()
  site = await serveSite({
    '/login': titled('Bank sign-in', '<form><input name="user" autocomplete="username"><input type="password" name="pass"><button>Sign in</button></form>')
  })
  const frameSite = site.url('/login').replace('127.0.0.1', 'localhost')
  const top = await serveSite({ '/': titled('Bank', `<iframe src="${frameSite}" width="400" height="200"></iframe>`) })
  try {
    await setSetting(h, { httpsOnly: false, passwordAutoFill: false })
    await go(h, 'sc://passwords')
    const vault = await h.page('sc://passwords')
    await vault.getByRole('radio', { name: /No master password/ }).check()
    await vault.getByRole('button', { name: 'Create vault' }).click()
    await expect(vault.getByRole('region', { name: 'Logins' })).toBeVisible()
    await vault.evaluate((entry) => (window as any).scbInternal.invoke('passwords:save', entry), { url: frameSite, username: 'sam', password: 'frame-secret-1', note: '' })

    await go(h, top.url('/'))
    const page = await h.page(top.url('/'))
    const frame = () => page.frames().find((one) => one.url().startsWith(frameSite))
    await expect.poll(() => !!frame()).toBe(true)
    await frame()!.locator('input[name=user]').waitFor()
    await keepMenus()
    await main((g) => g.scbActions.passwordMenu())
    const rows = await h.app.evaluate(() => ((globalThis as unknown as { lastMenu: { label?: string }[] }).lastMenu ?? []).map((row) => row.label).filter(Boolean))
    const label = `sam · in a frame from ${new URL(frameSite).host}`
    expect(rows).toContain(label)
    // Nothing is saved for the page's own site, so it doesn't offer that as well.
    expect(rows).not.toContain('No saved logins for this site')
    await clickMenu([label])
    await expect.poll(() => frame()!.locator('input[name=user]').inputValue()).toBe('sam')
    expect(await frame()!.locator('input[name=pass]').inputValue()).toBe('frame-secret-1')
  } finally {
    top.server.close()
  }
})
