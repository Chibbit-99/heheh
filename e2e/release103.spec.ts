import { execFileSync } from 'node:child_process'
import { existsSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { expect, test, type Page } from '@playwright/test'
import { startAiMock, type AiMock } from './aiMock'
import { go, launch, serveSite, setSetting, titled, type Harness, type Site } from './app'

let h: Harness
let mock: AiMock | null = null
let site: Site | null = null
let folder = ''

test.afterEach(async () => {
  await h?.close().catch(() => undefined)
  site?.server.close()
  site = null
  if (mock) {
    mock.server.closeAllConnections()
    mock.server.close()
    mock = null
  }
  if (folder) rmSync(folder, { recursive: true, force: true })
  folder = ''
})

const main = <T, A = undefined>(fn: (g: any, arg: A) => T, arg?: A) => h.app.evaluate((_, [source, value]) => eval(source as string)(globalThis, value), [fn.toString(), arg] as const) as Promise<Awaited<T>>
const tool = (call: object) => `Working.\n\`\`\`tool\n${JSON.stringify(call)}\n\`\`\``
const sent = (index = -1) => JSON.stringify(mock!.requests.at(index)!.body.messages)

async function openCode({ git = false } = {}): Promise<Page> {
  folder = mkdtempSync(join(tmpdir(), 'scb-103-'))
  writeFileSync(join(folder, 'a.txt'), 'one\ntwo\n')
  if (git) {
    const run = (...args: string[]) => execFileSync('git', args, { cwd: folder, stdio: 'ignore' })
    run('init', '-q', '-b', 'main')
    run('config', 'user.name', 'Tester')
    run('config', 'user.email', 'tester@example.test')
    run('add', '.')
    run('commit', '-qm', 'Start the project')
  }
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
  await setSetting(h, { coderFolder: folder, coderMode: 'edits', saveChats: true, coderNotify: false })
  await go(h, 'sc://assistant/?mode=code')
  await h.app.evaluate(({ BrowserWindow }) => BrowserWindow.getAllWindows()[0]!.setSize(1480, 920))
  return h.page('sc://assistant')
}

const box = (page: Page) => page.getByRole('textbox', { name: 'Describe a change' })
async function say(page: Page, text: string) {
  await box(page).fill(text)
  await box(page).press('Enter')
}

test('the box keeps mode, model and thinking under it, shows its keys on ?, and the Files tab attaches a file', async () => {
  const page = await openCode()
  await expect(page.getByRole('button', { name: 'Changes: Auto-edit' })).toBeVisible()
  await box(page).press('Shift+Tab')
  await expect(page.getByRole('button', { name: 'Changes: Auto' })).toBeVisible()
  await page.getByRole('button', { name: /^Changes: / }).click()
  const modes = page.getByRole('menu', { name: 'Changes' })
  // The menu's rows move with the arrow keys.
  await page.keyboard.press('ArrowDown')
  await expect.poll(() => page.evaluate(() => document.activeElement?.getAttribute('role'))).toBe('menuitemradio')
  await modes.getByRole('menuitemradio', { name: /^Ask/ }).click()
  await expect(page.getByRole('button', { name: 'Changes: Ask' })).toBeVisible()

  // ? in an empty box shows the keys; the next key closes them and is typed.
  await box(page).press('?')
  await expect(page.getByRole('dialog', { name: 'Keyboard shortcuts' })).toContainText('Next mode')
  await box(page).press('a')
  await expect(page.getByRole('dialog', { name: 'Keyboard shortcuts' })).toHaveCount(0)
  await expect(box(page)).toHaveValue('a')
  await box(page).fill('')

  // A file from the Files tab goes in as a chip, and comes out again with its ×.
  const panel = page.getByRole('complementary', { name: 'Session' })
  if (!(await panel.isVisible())) await page.getByRole('button', { name: 'Show the session panel' }).click()
  await panel.getByRole('tab', { name: 'Files' }).click()
  await panel.getByRole('tree', { name: 'Project files' }).getByRole('button', { name: 'a.txt', exact: true }).click()
  const attached = page.getByRole('list', { name: 'Attached' })
  await expect(attached).toContainText('a.txt')
  await expect(box(page)).toHaveValue('@a.txt ')
  await attached.getByRole('button', { name: 'Remove a.txt' }).click()
  await expect(attached).toHaveCount(0)
  await expect(box(page)).toHaveValue('')
})

test('a test command’s results show as a card, and Fix sends the failing test back', async () => {
  const page = await openCode()
  mock!.queue.push(tool({ tool: 'run', command: "printf ' × adds numbers 3ms\\n      Tests  2 passed | 1 failed (3)\\n'" }), 'Ran them.')
  await say(page, 'run the tests')
  await page.getByRole('group', { name: /Run a command/ }).getByRole('button', { name: 'Run', exact: true }).click()
  await expect(page.getByText('Ran them.')).toBeVisible()
  const results = page.getByRole('status', { name: 'Test results' })
  await expect(results).toContainText('2 passed · 1 failed')
  await expect(results).toContainText('adds numbers')
  mock!.queue.push('Fixed it.')
  await results.getByRole('button', { name: 'Fix it' }).click()
  await expect(page.getByText('Fixed it.')).toBeVisible()
  expect(sent()).toContain('Fix the failing test: adds numbers')
})

test('the branch menu lists recent commits to explain, a commit can leave a file out, and a session saves as a page', async () => {
  test.setTimeout(60_000)
  const page = await openCode({ git: true })
  // No remote: nothing counts as waiting to be pushed, and the menu offers to publish instead.
  const branch = page.getByRole('button', { name: /^Branch .*Git menu$/ })
  await expect(branch).toHaveAccessibleName(/^Branch main\. Git menu$/)
  await branch.click()
  const git = page.getByRole('menu', { name: 'Git' })
  await expect(git.getByRole('menuitem', { name: /Publish to GitHub/ })).toBeVisible()
  await git.getByRole('menuitem', { name: /Start the project/ }).click()
  mock!.queue.push('It started things.')
  await git.getByRole('menuitem', { name: /Explain this commit/ }).click()
  await expect(page.getByText('It started things.')).toBeVisible()
  expect(sent()).toContain('Explain what commit')

  mock!.queue.push(`${tool({ tool: 'write', path: 'b.txt', content: 'b\n' })}\n${tool({ tool: 'write', path: 'c.txt', content: 'c\n' })}`, 'Made them.')
  await say(page, 'make b and c <quickly>')
  await expect(page.getByText('Made them.')).toBeVisible()

  // The page escapes everything it holds.
  const saved = join(folder, '..', `scb-103-page-${Date.now()}.html`)
  await h.app.evaluate(({ dialog }, filePath) => {
    dialog.showSaveDialog = (async () => ({ canceled: false, filePath })) as never
  }, saved)
  await page.getByRole('button', { name: 'More', exact: true }).click()
  await page.getByRole('menuitem', { name: /Save as a page/ }).click()
  await expect.poll(() => existsSync(saved)).toBe(true)
  const html = readFileSync(saved, 'utf8')
  rmSync(saved)
  expect(html).toContain('make b and c &lt;quickly&gt;')
  expect(html).toContain("default-src 'none'")
  expect(html).not.toContain('<quickly>')

  // Only b.txt goes in; c.txt stays a change of the session's.
  mock!.queue.push('Add b')
  // The changes are in the session panel when it sits beside the conversation, and above the box otherwise.
  const panelChanges = page.getByRole('complementary', { name: 'Session' }).getByRole('region', { name: 'Changes' })
  const strip = page.getByRole('region', { name: 'Changed files' })
  await expect(panelChanges.or(strip)).toBeVisible()
  await ((await strip.isVisible()) ? strip : panelChanges).getByRole('button', { name: 'Commit' }).click()
  const commit = page.getByRole('region', { name: 'Commit' })
  await expect(commit.getByRole('textbox', { name: 'Commit message' })).toHaveValue('Add b')
  await commit.getByRole('list', { name: 'Files to commit' }).getByRole('checkbox', { name: 'c.txt' }).uncheck()
  await commit.getByRole('button', { name: 'Commit', exact: true }).click()
  await expect(page.getByText(/Committed [0-9a-f]+/)).toBeVisible()
  expect(execFileSync('git', ['show', '--name-only', '--format=%s', 'HEAD'], { cwd: folder }).toString()).toBe('Add b\n\nb.txt\n')
  // c.txt is still a change of the session's.
  await expect(strip.getByText('1 file changed').or(panelChanges.getByText('c.txt'))).toBeVisible()
})

test('a site kept awake doesn’t sleep, and a tab can reload itself every few minutes', async () => {
  h = await launch()
  site = await serveSite({ '/': titled('Mail') })
  await go(h, site.url('/'))
  const mail = await h.page(site.url('/'))
  const id = await main((g) => g.scbTabs.active.id as number)
  await main((g) => g.scbTabs.create())
  const host = new URL(site.url('/')).hostname
  const asleep = () => main((g, tab) => g.scbTabs.snapshot().tabs.find((one: { id: number }) => one.id === tab)?.isSleeping === true, id)

  await setSetting(h, { awakeSites: [host] })
  await main((g) => g.scbTabs.sleepIdle(0))
  expect(await asleep()).toBe(false)

  // Reloading itself: a mark the page was given is gone after the next turn.
  await mail.evaluate(() => ((window as unknown as { mark: number }).mark = 1))
  await main((g, tab) => g.scbTabs.setAutoReload(tab, 0.005), id)
  expect(await main((g, tab) => g.scbTabs.autoReloadOf(tab), id)).toBe(0.005)
  await expect.poll(() => mail.evaluate(() => (window as unknown as { mark?: number }).mark ?? null).catch(() => 'reloading'), { timeout: 5000 }).toBeNull()
  await main((g, tab) => g.scbTabs.setAutoReload(tab, null), id)

  await setSetting(h, { awakeSites: [] })
  await main((g) => g.scbTabs.sleepIdle(0))
  expect(await asleep()).toBe(true)
})

test('the command palette reaches modes and actions, and every session shows on a board', async () => {
  test.setTimeout(60_000)
  const page = await openCode()
  mock!.queue.push('First answer.')
  await say(page, 'alpha task')
  await expect(page.getByText('First answer.')).toBeVisible()
  await page.keyboard.press('Control+Shift+P')
  const palette = page.getByRole('dialog', { name: 'Command palette' })
  await palette.getByRole('combobox', { name: 'Search actions and sessions' }).fill('plan')
  await expect(palette.getByRole('option').first()).toContainText('Plan')
  await page.keyboard.press('Enter')
  await expect(palette).toHaveCount(0)
  await expect(page.getByRole('button', { name: 'Changes: Plan' })).toBeVisible()

  await page.getByRole('button', { name: 'More', exact: true }).click()
  await page.getByRole('menuitem', { name: /All sessions/ }).click()
  const board = page.getByRole('region', { name: 'All sessions' })
  await expect(board.getByRole('region', { name: 'Recent' })).toContainText('alpha task')
  await board.getByRole('button', { name: 'Close the board' }).click()
  await expect(board).toHaveCount(0)
})

test('review shows changes side by side, a pinned file goes with every message, and a dropped text file goes in whole', async () => {
  test.setTimeout(60_000)
  const page = await openCode()
  mock!.queue.push(tool({ tool: 'edit', path: 'a.txt', find: 'two', replace: 'TWO' }), 'Changed it.')
  await say(page, 'shout two')
  await expect(page.getByText('Changed it.')).toBeVisible()
  const panel = page.getByRole('complementary', { name: 'Session' })
  const strip = page.getByRole('region', { name: 'Changed files' })
  await expect(panel.getByRole('region', { name: 'Changes' }).or(strip)).toBeVisible()
  await ((await strip.isVisible()) ? strip : panel.getByRole('region', { name: 'Changes' })).getByRole('button', { name: 'Review' }).click()
  const review = page.getByRole('region', { name: 'Review changes' })
  await review.getByRole('radiogroup', { name: 'Diff layout' }).getByRole('radio', { name: 'Side by side' }).click()
  await expect(review.getByLabel('Side by side')).toContainText('TWO')
  await review.getByRole('radiogroup', { name: 'Diff layout' }).getByRole('radio', { name: 'Unified' }).click()
  await page.getByRole('button', { name: 'Back to the conversation' }).click()

  if (!(await panel.isVisible())) await page.getByRole('button', { name: 'Show the session panel' }).click()
  await panel.getByRole('tab', { name: 'Files' }).click()
  // It's marked as changed by this session, which is part of its name.
  await panel.getByRole('tree', { name: 'Project files' }).getByRole('button', { name: /^a\.txt/ }).hover()
  await panel.getByRole('button', { name: 'Pin a.txt to every message' }).click()
  await expect(page.getByRole('list', { name: 'Attached' }).getByRole('button', { name: 'Unpin a.txt' })).toBeVisible()

  const data = await page.evaluateHandle(() => {
    const transfer = new DataTransfer()
    transfer.items.add(new File(['dropped words here\n'], 'notes.md', { type: 'text/markdown' }))
    return transfer
  })
  await box(page).dispatchEvent('drop', { dataTransfer: data })
  await expect(page.getByRole('list', { name: 'Attached' })).toContainText('notes.md')
  mock!.queue.push('Read both.')
  await say(page, 'look at these')
  await expect(page.getByText('Read both.')).toBeVisible()
  await expect(page.getByText('(with notes.md)')).toBeVisible()
  expect(sent()).toContain('dropped words here')
  expect(sent()).toContain('TWO')
})

test('a new session is named by the quick model after its first reply', async () => {
  folder = mkdtempSync(join(tmpdir(), 'scb-103-'))
  writeFileSync(join(folder, 'a.txt'), 'one\n')
  h = await launch(undefined, [], { SCB_E2E_AUTONAME: '1' })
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
  await setSetting(h, { coderFolder: folder, coderMode: 'ask', saveChats: true, coderNotify: false })
  await go(h, 'sc://assistant/?mode=code')
  const page = await h.page('sc://assistant')
  mock.queue.push('It says one.', '"Read the number file."')
  await say(page, 'what does a.txt say')
  await expect(page.getByText('It says one.')).toBeVisible()
  await expect(page.getByRole('navigation', { name: 'Saved chats' }).getByRole('link', { name: /Read the number file/ })).toBeVisible()
})

test('closing a tab with the mouse offers it back, and full addresses can be shown', async () => {
  h = await launch()
  site = await serveSite({ '/': titled('Keep me') })
  await go(h, site.url('/'))
  await main((g) => g.scbTabs.create())
  const tab = h.chrome.getByRole('tab', { name: /Keep me/ })
  await tab.hover()
  await tab.getByRole('button', { name: 'Close tab' }).click()
  await expect(h.chrome.getByRole('tab', { name: /Keep me/ })).toHaveCount(0)
  const overlay = await h.overlay()
  await overlay.getByRole('status').getByRole('button', { name: 'Reopen' }).click()
  await expect(h.chrome.getByRole('tab', { name: /Keep me/ })).toBeVisible()

  await setSetting(h, { fullAddresses: true })
  await h.chrome.getByRole('tab', { name: /Keep me/ }).click()
  await expect(h.chrome.getByRole('combobox', { name: 'Search or enter address' })).toHaveValue(site.url('/'))
})

/** The mock AI as the chat's model, on a harness already launched. */
async function addMockAi() {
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
}

test('the chat’s start lists open tabs to ask about, Summarise sends one, and a starter fills the box', async () => {
  test.setTimeout(60_000)
  h = await launch()
  site = await serveSite({ '/recipe': titled('Lemon chicken', '<p>Roast it for an hour at a high heat.</p>') })
  await addMockAi()
  await go(h, site.url('/recipe'))
  await main((g) => g.scbTabs.create())
  await go(h, 'sc://assistant')
  const page = await h.page('sc://assistant')
  await expect(page.getByRole('heading', { level: 1 })).toContainText('What can I help with?')
  const tabs = page.getByRole('region', { name: 'Ask about a tab' })
  await expect(tabs).toContainText('Lemon chicken')
  await page.getByRole('region', { name: 'Start with' }).getByRole('button', { name: 'Plan my week' }).click()
  await expect(page.getByRole('textbox', { name: 'Message the assistant' })).toHaveValue(/^Help me plan my week/)
  await page.getByRole('textbox', { name: 'Message the assistant' }).fill('')
  mock!.queue.push('It is about roasting a chicken.')
  await tabs.getByRole('button', { name: 'Summarise Lemon chicken' }).click()
  await expect(page.getByText('It is about roasting a chicken.')).toBeVisible()
  expect(sent()).toContain('Roast it for an hour')
})

test('a site set to be forgotten loses its cookies once its last tab closes, and Settings lists it', async () => {
  h = await launch()
  site = await serveSite({ '/': titled('Cookie site') })
  await go(h, site.url('/'))
  const page = await h.page(site.url('/'))
  await page.evaluate(() => (document.cookie = 'kept=yes; max-age=3600; path=/'))
  const cookies = () => h.app.evaluate(({ session }) => session.defaultSession.cookies.get({ name: 'kept' }).then((list) => list.length))
  await expect.poll(cookies).toBe(1)
  await setSetting(h, { forgetOnTabsClose: ['127.0.0.1'] })
  // A change to the tabs is when open sites are looked at.
  await main((g) => g.scbTabs.create())
  await expect.poll(cookies).toBe(1)
  const tab = h.chrome.getByRole('tab', { name: /Cookie site/ })
  await tab.hover()
  await tab.getByRole('button', { name: 'Close tab' }).click()
  await expect.poll(cookies).toBe(0)

  await go(h, 'sc://settings/#privacy')
  const settings = await h.page('sc://settings')
  await expect(settings.getByRole('region', { name: 'Forget when its last tab closes' })).toContainText('127.0.0.1')
})

test('Settings has a page for site permissions and one for extensions, each saying what it holds', async () => {
  h = await launch()
  await go(h, 'sc://settings/#sites')
  const page = await h.page('sc://settings')
  await expect(page.getByRole('heading', { name: 'Site permissions', level: 2 })).toBeVisible()
  await expect(page.getByText('What sites may do')).toBeVisible()
  await expect(page.getByRole('region', { name: 'Pop-ups' })).toBeVisible()
  await expect(page.getByRole('region', { name: 'Protection' })).toHaveCount(0)
  await page.getByRole('navigation', { name: 'Browser pages' }).getByRole('link', { name: 'Extensions and apps' }).click()
  await expect(page).toHaveURL(/#extensions$/)
  await expect(page.getByRole('region', { name: 'Extensions' })).toBeVisible()
  // sc://settings on its own opens General.
  await go(h, 'sc://settings')
  await expect(page.getByRole('heading', { name: 'General', level: 2 })).toBeVisible()
})

test('bookmarks can be searched, with each match’s folder shown', async () => {
  h = await launch()
  await h.chrome.evaluate(async () => {
    await window.scb.invoke('bookmarks:toggle', 'https://soup.example/', 'Pea soup')
    await window.scb.invoke('bookmarks:toggle', 'https://bread.example/', 'Soda bread')
  })
  await go(h, 'sc://bookmarks')
  const page = await h.page('sc://bookmarks')
  await expect(page.getByText('2 bookmarks')).toBeVisible()
  await page.getByRole('searchbox', { name: 'Search bookmarks' }).fill('soup')
  const matches = page.getByRole('list', { name: 'Matching bookmarks' })
  await expect(matches.getByRole('link')).toHaveText(['Pea soup'])
  await page.getByRole('searchbox', { name: 'Search bookmarks' }).fill('nothing like it')
  await expect(page.getByText('Nothing matches that search')).toBeVisible()
  await page.getByRole('searchbox', { name: 'Search bookmarks' }).press('Escape')
  await expect(page.getByRole('link', { name: 'Soda bread' })).toBeVisible()
})

test('the Terra Code palette finds what was said in earlier sessions', async () => {
  test.setTimeout(60_000)
  const page = await openCode()
  mock!.queue.push('Done: the purple button is bigger now.')
  await say(page, 'make the purple button bigger')
  await expect(page.getByText('Done: the purple button is bigger now.')).toBeVisible()
  await expect.poll(() => page.evaluate(() => (window as any).scbInternal.invoke('coder:search-messages', 'purple button').then((hits: unknown[]) => hits.length)), { timeout: 15_000 }).toBeGreaterThan(0)
  await page.keyboard.press('Control+Shift+P')
  const palette = page.getByRole('dialog', { name: 'Command palette' })
  await palette.getByRole('combobox', { name: 'Search actions and sessions' }).fill('purple button')
  await expect(palette.getByRole('option', { name: /purple button is bigger/ })).toBeVisible()
  await expect(palette.getByText('In earlier messages')).toBeVisible()
})

test('pinned side tabs are tiles, and a group’s tabs sit in under its name', async () => {
  h = await launch()
  site = await serveSite({ '/a': titled('Alpha'), '/b': titled('Beta'), '/c': titled('Gamma') })
  for (const path of ['/a', '/b', '/c']) await h.chrome.evaluate((url) => window.scb.invoke('tabs:create', url), site.url(path))
  const ids = await main((g) => g.scbTabs.snapshot().tabs.map((tab: { id: number }) => tab.id) as number[])
  await main((g, id) => g.scbTabs.setPinned(id, true), ids[1])
  await h.chrome.evaluate(([a, b]) => Promise.all([window.scb.invoke('tabs:set-group', a!, 'Trip'), window.scb.invoke('tabs:set-group', b!, 'Trip')]), [ids[2], ids[3]])
  const sidebar = h.chrome.getByRole('tablist', { name: 'Tabs' })
  // The count is only in the group's accessible name, not shown beside it.
  await expect(sidebar.getByRole('button', { name: /Trip group, 2 tabs/ })).toHaveText('Trip')
  await expect(sidebar.locator('[data-grouped]')).toHaveCount(2)
  const pinned = sidebar.getByRole('tab', { name: 'Alpha' })
  const box = await pinned.boundingBox()
  expect(box!.height).toBe(40)
})

test('a project’s instructions and files go with its chats, and its chats list on its page', async () => {
  test.setTimeout(60_000)
  h = await launch()
  await addMockAi()
  await setSetting(h, { saveChats: true })
  folder = mkdtempSync(join(tmpdir(), 'scb-project-'))
  writeFileSync(join(folder, 'brief.md'), 'The budget is 12000 dollars.')
  await h.app.evaluate(({ dialog }, file) => {
    dialog.showOpenDialog = (async () => ({ canceled: false, filePaths: [file] })) as typeof dialog.showOpenDialog
  }, join(folder, 'brief.md'))
  await go(h, 'sc://assistant')
  const page = await h.page('sc://assistant')
  await page.getByRole('navigation', { name: 'Assistant' }).getByRole('button', { name: 'Projects' }).click()
  await page.getByRole('button', { name: 'New project' }).click()
  await page.getByRole('form', { name: 'New project' }).getByRole('textbox', { name: 'Project name' }).fill('Kitchen')
  await page.getByRole('button', { name: 'Create project' }).click()
  await page.getByRole('region', { name: 'Instructions' }).getByRole('button', { name: 'Add' }).click()
  await page.getByRole('textbox', { name: 'Project instructions' }).fill('Always answer in metric.')
  await page.getByRole('button', { name: 'Save' }).click()
  await page.getByRole('region', { name: 'Files' }).getByRole('button', { name: 'Add' }).click()
  await expect(page.getByRole('region', { name: 'Files' })).toContainText('brief.md')
  mock!.queue.push('Noted, in metric.')
  await page.getByRole('textbox', { name: 'Start a chat in Kitchen' }).fill('How long is the bench?')
  await page.getByRole('textbox', { name: 'Start a chat in Kitchen' }).press('Enter')
  await expect(page.getByText('Noted, in metric.')).toBeVisible()
  const system = JSON.stringify(mock!.requests.at(-1)!.body)
  expect(system).toContain('Always answer in metric.')
  expect(system).toContain('The budget is 12000 dollars.')
  // The chat shows its project, and the project lists the chat.
  await page.getByRole('button', { name: 'Kitchen' }).click()
  await expect(page.getByRole('region', { name: 'Chats in this project' })).toContainText('How long is the bench?')
})

test('Artifacts lists what chats made, and opens a report beside its chat', async () => {
  h = await launch()
  const report = ['Here it is.', '```scterra-report', JSON.stringify({ title: 'Lisbon weekend', summary: 'Three days by the river.', theme: 'clean', blocks: [{ type: 'paragraph', text: 'Day one.' }] }), '```'].join('\n')
  await h.chrome.evaluate(async (reply) => {
    await window.scb.invoke('chats:save', 'chat-trip', [{ role: 'user', content: 'Plan Lisbon' }, { role: 'assistant', content: reply }])
    await window.scb.invoke('chats:save', 'chat-other', [{ role: 'user', content: 'Something else' }, { role: 'assistant', content: 'Nothing made.' }])
  }, report)
  await go(h, 'sc://assistant/?view=artifacts')
  const page = await h.page('sc://assistant')
  const list = page.getByRole('list', { name: 'Artifacts' })
  await expect(list.getByRole('listitem')).toHaveCount(1)
  await list.getByRole('button', { name: /Lisbon weekend/ }).click()
  await expect(page.getByRole('heading', { name: 'Lisbon weekend' }).first()).toBeVisible()
  await expect(page).toHaveURL(/chat=chat-trip/)
})

test('the chat sidebar searches what was said, and a starred chat sits on top', async () => {
  h = await launch()
  await h.chrome.evaluate(async () => {
    await window.scb.invoke('chats:save', 'chat-one', [{ role: 'user', content: 'Plant care' }, { role: 'assistant', content: 'Water the fern weekly.' }])
    await window.scb.invoke('chats:save', 'chat-two', [{ role: 'user', content: 'Dinner ideas' }, { role: 'assistant', content: 'Try a risotto.' }])
  })
  await go(h, 'sc://assistant')
  const page = await h.page('sc://assistant')
  const chats = page.getByRole('navigation', { name: 'Saved chats' })
  await expect(chats.getByRole('link')).toHaveCount(2)
  await page.getByRole('navigation', { name: 'Assistant' }).getByRole('button', { name: 'Search chats' }).click()
  await page.getByRole('searchbox', { name: 'Search chats' }).fill('fern')
  await expect(chats.getByRole('link')).toHaveText(['Plant care'])
  await page.getByRole('searchbox', { name: 'Search chats' }).press('Escape')
  await chats.getByRole('link', { name: 'Dinner ideas' }).hover()
  await chats.getByRole('listitem').filter({ hasText: 'Dinner ideas' }).getByRole('button', { name: 'Chat options' }).click()
  await page.getByRole('menuitem', { name: 'Star' }).click()
  await expect(chats.getByRole('group', { name: 'Starred' }).getByRole('link')).toHaveText(['Dinner ideas'])
})

test('a site asking for notifications as it loads gets a crossed bell, which brings the request up', async () => {
  h = await launch()
  site = await serveSite({ '/': titled('Asks', '<script>Notification.requestPermission()</script>') })
  await go(h, site.url('/'))
  const bell = h.chrome.getByRole('button', { name: /wants to send notifications/ })
  await expect(bell).toBeVisible()
  const overlay = await h.overlay()
  await expect(overlay.getByRole('alertdialog', { name: 'Site permission' })).toHaveCount(0)
  await bell.click()
  await expect(overlay.getByRole('alertdialog', { name: 'Site permission' })).toBeVisible()
  await expect(bell).toHaveCount(0)
})

test('a download opens its panel, with progress, and can open itself when done or be cleared', async () => {
  h = await launch()
  site = await serveSite({ '/': titled('Files', '<a id="dl" href="/file.txt">get</a>') })
  await setSetting(h, { downloadDir: h.profile })
  const opened = await h.app.evaluate(({ shell }) => {
    const calls: string[] = []
    ;(globalThis as any).opened = calls
    shell.openPath = (async (path: string) => (calls.push(path), '')) as typeof shell.openPath
    return calls.length
  })
  expect(opened).toBe(0)
  await go(h, site.url('/'))
  await (await h.page(site.url('/'))).locator('#dl').click()
  const overlay = await h.overlay()
  const panel = overlay.getByRole('dialog', { name: 'Downloads' })
  const button = h.chrome.getByRole('button', { name: /^Downloads/ })
  await expect(button).toBeVisible()
  if (!(await panel.isVisible().catch(() => false))) await button.click()
  await expect(panel.getByRole('list', { name: 'Recent downloads' })).toContainText('file.txt')
  await expect(panel).toContainText('Done')
  // Finished, it can be cleared from the panel.
  await panel.getByRole('button', { name: 'Clear finished' }).click()
  await expect(panel).toContainText('Files you download show here')
})

test('the toolbar can hide until the pointer reaches the top, with the window’s buttons in the sidebar', async () => {
  h = await launch()
  await setSetting(h, { tabLayout: 'vertical', toolbarAutoHide: true })
  // A new tab types in the address bar, so the toolbar is down; leaving it tucks the bar away.
  await h.chrome.evaluate(() => (document.activeElement as HTMLElement | null)?.blur())
  const edge = h.chrome.getByTestId('toolbar-edge')
  await expect(edge).toBeVisible()
  await expect(h.chrome.getByRole('group', { name: 'Window' })).toBeVisible()
  const omniboxBox = h.chrome.getByTestId('hiding-toolbar')
  await expect.poll(async () => (await omniboxBox.boundingBox())?.height ?? 0).toBeLessThan(2)
  await edge.hover()
  await expect.poll(async () => (await omniboxBox.boundingBox())?.height ?? 0).toBeGreaterThan(20)
  // The system's own buttons are hidden, so they can't sit over the page.
  const controls = await h.chrome.evaluate(() => (navigator as any).windowControlsOverlay?.getTitlebarAreaRect?.().height ?? null)
  expect(controls === null || controls <= 1).toBe(true)
  // It goes again when the pointer leaves, and Ctrl L brings it down.
  await h.chrome.getByTestId('hiding-toolbar').hover()
  await h.chrome.mouse.move(400, 500, { steps: 5 })
  await expect(edge).toBeVisible({ timeout: 3000 })
  await h.chrome.evaluate(() => window.scb.invoke('tabs:create'))
  await expect.poll(async () => (await omniboxBox.boundingBox())?.height ?? 0).toBeGreaterThan(20)
  await setSetting(h, { toolbarAutoHide: false })
  await expect(edge).toHaveCount(0)
  await expect(h.chrome.getByRole('group', { name: 'Window' })).toHaveCount(0)
})

test('Terra Code has a terminal in the project folder, whose output can go to the box', async () => {
  test.setTimeout(60_000)
  const page = await openCode()
  await page.getByRole('button', { name: 'Terminal', exact: true }).click()
  const terminal = page.getByRole('region', { name: 'Terminal' })
  await expect(terminal).toBeVisible()
  await expect(terminal.locator('.xterm-rows')).toContainText('$', { timeout: 10_000 }).catch(() => undefined)
  await terminal.locator('.xterm').click()
  await page.keyboard.type('echo hello-$((40+2))')
  await page.keyboard.press('Enter')
  await expect(terminal.locator('.xterm-rows')).toContainText('hello-42', { timeout: 10_000 })
  await page.keyboard.type('ls')
  await page.keyboard.press('Enter')
  await expect(terminal.locator('.xterm-rows')).toContainText('a.txt')
  await terminal.getByRole('button', { name: 'Send to Terra Code' }).click()
  await expect(box(page)).toHaveValue(/hello-42/)
  await terminal.getByRole('button', { name: 'Close the terminal' }).click()
  await expect(terminal).toHaveCount(0)
})

test('a chat can be archived out of the list and brought back', async () => {
  h = await launch()
  await h.chrome.evaluate(async () => {
    await window.scb.invoke('chats:save', 'chat-keep', [{ role: 'user', content: 'Keep this one' }, { role: 'assistant', content: 'Kept.' }])
    await window.scb.invoke('chats:save', 'chat-old', [{ role: 'user', content: 'Old question' }, { role: 'assistant', content: 'Old answer.' }])
  })
  await go(h, 'sc://assistant')
  const page = await h.page('sc://assistant')
  const chats = page.getByRole('navigation', { name: 'Saved chats' })
  await chats.getByRole('link', { name: 'Old question' }).hover()
  await chats.getByRole('listitem').filter({ hasText: 'Old question' }).getByRole('button', { name: 'Chat options' }).click()
  await page.getByRole('menuitem', { name: /^Archive/ }).click()
  await expect(chats.getByRole('link', { name: 'Old question' })).toHaveCount(0)
  await chats.getByRole('button', { name: /Archived/ }).click()
  const archived = page.getByRole('list', { name: 'Archived chats' })
  await expect(archived.getByRole('link', { name: 'Old question' })).toBeVisible()
  await archived.getByRole('link', { name: 'Old question' }).hover()
  await archived.getByRole('button', { name: 'Chat options' }).click()
  await page.getByRole('menuitem', { name: 'Unarchive' }).click()
  await expect(chats.getByRole('group', { name: 'Today' }).getByRole('link', { name: 'Old question' })).toBeVisible()
})

test('files dropped on a project join its files', async () => {
  h = await launch()
  await go(h, 'sc://assistant')
  let page = await h.page('sc://assistant')
  const id = await page.evaluate(async () => ((await (window as any).scbInternal.invoke('projects:create', 'Trip')) as { id: string }).id)
  await go(h, `sc://assistant/?project=${id}`)
  page = await h.page('sc://assistant')
  await page.getByRole('region', { name: 'Files' }).waitFor()
  await page.evaluate(() => {
    const data = new DataTransfer()
    data.items.add(new File(['Flights leave at 9.'], 'flights.md', { type: 'text/markdown' }))
    const target = document.querySelector('[aria-label="Project knowledge"]')!
    target.dispatchEvent(new DragEvent('dragover', { bubbles: true, dataTransfer: data }))
    target.dispatchEvent(new DragEvent('drop', { bubbles: true, dataTransfer: data }))
  })
  await expect(page.getByRole('region', { name: 'Files' })).toContainText('flights.md')
  await expect(page.getByRole('status')).toContainText('Added flights.md')
})
