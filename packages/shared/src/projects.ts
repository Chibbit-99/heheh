import { conversationFiles } from './files'
import { repliesReports } from './report'

/**
 * Projects, as Claude has them: a name, instructions every chat in it follows, and files it can
 * draw on. Chats join one when they start from its page.
 */
export interface ProjectFile {
  name: string
  content: string
  addedAt: number
}

export interface Project {
  id: string
  name: string
  description: string
  /** Followed in every reply of every chat in the project. */
  instructions: string
  /** Text the model reads with each message, like a style guide or notes. */
  files: ProjectFile[]
  createdAt: number
  updatedAt: number
}

export interface ProjectSummary {
  id: string
  name: string
  description: string
  updatedAt: number
  files: number
}

export const MAX_PROJECTS = 50
export const MAX_PROJECT_NAME = 80
export const MAX_PROJECT_DESCRIPTION = 300
export const MAX_PROJECT_INSTRUCTIONS = 8000
export const MAX_PROJECT_FILES = 20
/** One file, and all of a project's files together: they go with every message, so they're kept to what a model reads well. */
export const MAX_PROJECT_FILE_CHARS = 100_000
export const MAX_PROJECT_KNOWLEDGE_CHARS = 300_000

export const summariseProject = ({ id, name, description, updatedAt, files }: Project): ProjectSummary => ({ id, name, description, updatedAt, files: files.length })

export const knowledgeChars = (project: Pick<Project, 'files'>) => project.files.reduce((sum, file) => sum + file.content.length, 0)

/** What a chat in the project tells the model, after its usual instructions. */
export function projectPrompt(project: Pick<Project, 'name' | 'instructions' | 'files'>): string {
  const parts = [`This chat is part of the person's project "${project.name}".`]
  if (project.instructions.trim()) parts.push(`Their instructions for the project, to follow in every reply:\n<instructions>\n${project.instructions.trim()}\n</instructions>`)
  if (project.files.length > 0)
    parts.push(
      `Files in the project, the person's own documents, to draw on when they help. Name the file when you use one.\n${project.files.map((file) => `<file name="${file.name.replace(/"/g, "'")}">\n${file.content}\n</file>`).join('\n')}`
    )
  return parts.join('\n\n')
}

/** Something made in a chat, kept to find again: a report, a file, or a page kept as an app. */
export interface ArtifactSummary {
  /** Unique across the list. */
  id: string
  kind: 'report' | 'file' | 'app'
  title: string
  /** A line or two of what's in it. */
  preview: string
  updatedAt: number
  /** The chat it came from, and that chat's title; none for apps. */
  chatId?: string
  chatTitle?: string
  /** The project its chat is in. */
  project?: string
}

/** One line of words: Markdown's marks taken out for prose, left in for code. */
const flat = (text: string, code = false, max = 180) => (code ? text : text.replace(/[#*_`>|-]+/g, ' ')).replace(/\s+/g, ' ').trim().slice(0, max)

/**
 * The reports and files of one saved chat, newest version of each. A report asked for again with
 * the same title counts once.
 */
export function chatArtifacts(chat: { id: string; title: string; updatedAt: number; turns: { role: string; content: string }[] }, project?: string): ArtifactSummary[] {
  const reports = new Map<string, ArtifactSummary>()
  for (const turn of chat.turns) {
    if (turn.role !== 'assistant') continue
    for (const report of repliesReports(turn.content)) {
      reports.set(report.title, { id: `${chat.id}:report:${report.title}`, kind: 'report', title: report.title, preview: flat(report.summary), updatedAt: chat.updatedAt, chatId: chat.id, chatTitle: chat.title, ...(project ? { project } : {}) })
    }
  }
  const files = [...conversationFiles(chat.turns).files.entries()].map(([name, versions]): ArtifactSummary => ({
    id: `${chat.id}:file:${name}`,
    kind: 'file',
    title: name,
    preview: flat(versions.at(-1)!.content, true),
    updatedAt: chat.updatedAt,
    chatId: chat.id,
    chatTitle: chat.title,
    ...(project ? { project } : {})
  }))
  return [...reports.values(), ...files]
}
