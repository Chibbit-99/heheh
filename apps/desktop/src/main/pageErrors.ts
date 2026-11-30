import type { WebContents } from 'electron'

/** What a page on this computer complained about lately, newest last. */
const errors = new WeakMap<WebContents, string[]>()
const MAX_ERRORS = 30

/** A page served from this computer, where a developer's own app runs. */
export const isLocalPage = (url: string) => {
  if (!URL.canParse(url)) return false
  const { protocol, hostname } = new URL(url)
  return /^https?:$/.test(protocol) && (hostname === 'localhost' || hostname === '127.0.0.1' || hostname === '[::1]' || hostname.endsWith('.localhost') || hostname.endsWith('.test'))
}

/**
 * Keeps the console errors of pages on this computer (a dev server), so they can go to Terra Code
 * from the page's menu. Websites' errors are never kept; a new page starts the list again.
 */
export function trackPageErrors(contents: WebContents): void {
  contents.on('did-navigate', () => errors.delete(contents))
  contents.on('console-message', (...args: unknown[]) => {
    if (!isLocalPage(contents.getURL())) return
    // Electron gives one details object now, and a list of arguments in older versions.
    const details = (args[0] && typeof args[0] === 'object' && 'message' in (args[0] as object) ? args[0] : { level: args[1], message: args[2], lineNumber: args[3], sourceId: args[4] }) as { level?: unknown; message?: unknown; lineNumber?: unknown; sourceId?: unknown }
    if (!(details.level === 'error' || details.level === 3)) return
    const where = typeof details.sourceId === 'string' && details.sourceId ? ` (${details.sourceId.replace(/^https?:\/\/[^/]+/, '')}${typeof details.lineNumber === 'number' ? `:${details.lineNumber}` : ''})` : ''
    const list = errors.get(contents) ?? []
    list.push(`${String(details.message ?? '').slice(0, 2000)}${where}`)
    errors.set(contents, list.slice(-MAX_ERRORS))
  })
}

export const pageErrorsOf = (contents: WebContents): string[] => errors.get(contents) ?? []

/** The task Terra Code gets for a page's errors. */
export const pageErrorsTask = (url: string, list: string[]) =>
  `My app at ${url} logged these errors in its console:\n\n${list.map((line) => `- ${line}`).join('\n')}\n\nFind what causes them in this project and fix it. Check your work, and tell me what you changed.`

/** The task Terra Code gets for code someone picked out of a web page. */
export const snippetTask = (url: string, code: string) =>
  `Here's some code from ${url}:\n\n\`\`\`\n${code.slice(0, 20_000)}\n\`\`\`\n\nShow me how it would fit this project: what it does, where it would go, and what would need to change. Ask before changing any files.`
