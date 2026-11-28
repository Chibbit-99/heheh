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
