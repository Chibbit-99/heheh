import type { DatabaseSync, StatementSync } from 'node:sqlite'
import { CODE_CHAT_PREFIX, shownMessage, type ChatSummary, type SavedChat, type SavedTurn } from '@scbrowser/shared'

const TITLE_LENGTH = 80

interface Row {
  id: string
  title: string
  updated_at: number
}

/** Assistant chats. Only what was shown in the conversation is kept, never the page text sent with it. */
export class ChatsRepo {
  private readonly upsert: StatementSync
  private readonly listQuery: StatementSync
  private readonly getQuery: StatementSync
  private readonly deleteOne: StatementSync
  private readonly deleteAll: StatementSync
  private readonly codeMatching: StatementSync
  private readonly chatsMatching: StatementSync

  constructor(db: DatabaseSync) {
    this.upsert = db.prepare(`INSERT OR REPLACE INTO chats (id, title, turns, updated_at) VALUES (?, ?, ?, ?)`)
    // A Terra Code session's folder lives inside its saved screen, which SQLite can read out.
    this.listQuery = db.prepare(`SELECT id, title, updated_at, CASE WHEN id LIKE '${CODE_CHAT_PREFIX}%' AND json_valid(turns) THEN json_extract(turns, '$.folder') END AS folder FROM chats ORDER BY updated_at DESC LIMIT 200`)
    this.getQuery = db.prepare(`SELECT id, title, turns, updated_at FROM chats WHERE id = ?`)
    this.deleteOne = db.prepare(`DELETE FROM chats WHERE id = ?`)
    this.deleteAll = db.prepare(`DELETE FROM chats`)
    // Narrowed by one word in SQL first, so only sessions that might match are read in full.
    this.chatsMatching = db.prepare(`SELECT id, turns FROM chats WHERE id NOT LIKE '${CODE_CHAT_PREFIX}%' AND instr(lower(turns), ?) > 0 ORDER BY updated_at DESC LIMIT 200`)
    this.codeMatching = db.prepare(`SELECT id, title, turns, updated_at FROM chats WHERE id LIKE '${CODE_CHAT_PREFIX}%' AND instr(lower(turns), ?) > 0 ORDER BY updated_at DESC LIMIT 60`)
  }

  save(id: string, turns: SavedTurn[], now = Date.now()): void {
    // A preset or change request is titled by what the person asked, not its instructions.
    const asked = turns.find((t) => t.role === 'user')?.content
    const first = asked ? shownMessage(asked).replace(/\s+/g, ' ').trim() : 'Chat'
    this.upsert.run(id, first.slice(0, TITLE_LENGTH), JSON.stringify(turns), now)
  }

  /** A Terra Code chat: what its screen showed, and the folder it was working in. */
  saveCode(id: string, title: string, folder: string, data: string, now = Date.now()): void {
    if (!id.startsWith(CODE_CHAT_PREFIX)) throw new Error('Invalid chat')
    this.upsert.run(id, title.replace(/\s+/g, ' ').trim().slice(0, TITLE_LENGTH) || 'Code', JSON.stringify({ folder, data }), now)
  }

  getCode(id: string): { folder: string; data: string } | null {
    if (!id.startsWith(CODE_CHAT_PREFIX)) return null
    const row = this.getQuery.get(id) as (Row & { turns: string }) | undefined
    return row ? (JSON.parse(row.turns) as { folder: string; data: string }) : null
  }

  /** Chats (not Terra Code's) whose messages hold every word of the search, by id, newest first. */
  search(query: string): string[] {
    const words = query.toLowerCase().split(/\s+/).filter((word) => word.length >= 2).slice(0, 8)
    if (words.length === 0) return []
    const longest = [...words].sort((a, b) => b.length - a.length)[0]!
    return (this.chatsMatching.all(longest) as unknown as { id: string; turns: string }[]).flatMap((row) => {
      try {
        const said = (JSON.parse(row.turns) as SavedTurn[]).map((turn) => turn.content).join('\n').toLowerCase()
        return words.every((word) => said.includes(word)) ? [row.id] : []
      } catch {
        return []
      }
    })
  }

  /** Terra Code sessions whose saved screen holds `word`, in one folder or all, with that screen. */
  codeContaining(word: string, folder: string | null): { id: string; title: string; updatedAt: number; data: string }[] {
    return (this.codeMatching.all(word.toLowerCase()) as unknown as (Row & { turns: string })[]).flatMap((row) => {
      try {
        const saved = JSON.parse(row.turns) as { folder: string; data: string }
        return folder && saved.folder !== folder ? [] : [{ id: row.id, title: row.title, updatedAt: row.updated_at, data: saved.data }]
      } catch {
        return []
      }
    })
  }

  list(): ChatSummary[] {
    return (this.listQuery.all() as unknown as (Row & { folder: string | null })[]).map((row) => ({ id: row.id, title: row.title, updatedAt: row.updated_at, ...(row.folder ? { folder: row.folder } : {}) }))
  }

  get(id: string): SavedChat | null {
    if (id.startsWith(CODE_CHAT_PREFIX)) return null
    const row = this.getQuery.get(id) as (Row & { turns: string }) | undefined
    if (!row) return null
    return { id: row.id, title: row.title, updatedAt: row.updated_at, turns: JSON.parse(row.turns) as SavedTurn[] }
  }

  delete(id: string): void {
    this.deleteOne.run(id)
  }

  clear(): void {
    this.deleteAll.run()
  }
}
