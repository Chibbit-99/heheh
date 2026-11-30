/** A message in a saved Terra Code session that holds every word searched for. */
export interface MessageHit {
  chatId: string
  /** The session's title or name. */
  title: string
  /** Whether the person wrote it, or Terra Code did. */
  mine: boolean
  /** The words around the first match, on one line. */
  snippet: string
  updatedAt: number
}

/** The words of a search, lower case. Only ones of two letters or more count, so a stray key doesn't match everything. */
export const searchTerms = (query: string): string[] => query.toLowerCase().split(/\s+/).filter((word) => word.length >= 2).slice(0, 8)

/** Up to `width` characters around the first word, cut at word ends where it can be. */
export function snippetAround(text: string, word: string, width = 90): string {
  const flat = text.replace(/\s+/g, ' ').trim()
  const at = flat.toLowerCase().indexOf(word)
  if (at === -1 || flat.length <= width) return flat.slice(0, width)
  let start = Math.max(0, at - Math.round(width / 3))
  let end = Math.min(flat.length, start + width)
  start = Math.max(0, end - width)
  if (start > 0) start = flat.indexOf(' ', start) + 1 || start
  if (end < flat.length) end = flat.lastIndexOf(' ', end) > start ? flat.lastIndexOf(' ', end) : end
  return `${start > 0 ? '…' : ''}${flat.slice(start, end)}${end < flat.length ? '…' : ''}`
}

interface SavedItem {
  kind?: unknown
  text?: unknown
  shown?: unknown
}

/**
 * Searches what was said in saved Terra Code sessions: what the person asked and what came back,
 * not tool output. One hit per message, newest session first, at most `limit`.
 */
export function searchMessages(sessions: { id: string; title: string; updatedAt: number; data: string }[], query: string, limit = 20): MessageHit[] {
  const words = searchTerms(query)
  if (words.length === 0) return []
  const hits: MessageHit[] = []
  for (const session of [...sessions].sort((a, b) => b.updatedAt - a.updatedAt)) {
    let items: SavedItem[]
    try {
      const parsed = JSON.parse(session.data) as { items?: unknown }
      items = Array.isArray(parsed.items) ? (parsed.items as SavedItem[]) : []
    } catch {
      continue
    }
    for (const item of items) {
      if (item.kind !== 'task' && item.kind !== 'text') continue
      const text = typeof item.shown === 'string' ? item.shown : typeof item.text === 'string' ? item.text : ''
      const lower = text.toLowerCase()
      if (!words.every((word) => lower.includes(word))) continue
      hits.push({ chatId: session.id, title: session.title, mine: item.kind === 'task', snippet: snippetAround(text, words[0]!), updatedAt: session.updatedAt })
      if (hits.length >= limit) return hits
    }
  }
  return hits
}
