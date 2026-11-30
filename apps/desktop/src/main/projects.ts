import { randomUUID } from 'node:crypto'
import { readFile, stat } from 'node:fs/promises'
import { basename } from 'node:path'
import {
  knowledgeChars,
  MAX_PROJECT_DESCRIPTION,
  MAX_PROJECT_FILE_CHARS,
  MAX_PROJECT_FILES,
  MAX_PROJECT_INSTRUCTIONS,
  MAX_PROJECT_KNOWLEDGE_CHARS,
  MAX_PROJECT_NAME,
  MAX_PROJECTS,
  summariseProject,
  type Project,
  type ProjectSummary
} from '@scbrowser/shared'
import type { KeyValueRepo } from './storage/kv'

const KEY = 'projects'

const oneLine = (value: string, max: number) => value.replace(/\s+/g, ' ').trim().slice(0, max)

/** A project as saved, or nothing if it isn't one: what's on disk is checked like anything else read back. */
function readProject(value: unknown): Project | null {
  if (!value || typeof value !== 'object') return null
  const p = value as Record<string, unknown>
  if (typeof p.id !== 'string' || typeof p.name !== 'string' || !Array.isArray(p.files)) return null
  return {
    id: p.id,
    name: p.name,
    description: typeof p.description === 'string' ? p.description : '',
    instructions: typeof p.instructions === 'string' ? p.instructions : '',
    files: p.files.filter((f): f is Project['files'][number] => !!f && typeof f === 'object' && typeof (f as { name?: unknown }).name === 'string' && typeof (f as { content?: unknown }).content === 'string'),
    createdAt: typeof p.createdAt === 'number' ? p.createdAt : Date.now(),
    updatedAt: typeof p.updatedAt === 'number' ? p.updatedAt : Date.now()
  }
}

/** Projects, kept in the profile's key-value store. Small enough to read whole each time. */
export class ProjectsStore {
  constructor(private readonly kv: KeyValueRepo) {}

  private all(): Project[] {
    const saved = this.kv.get(KEY)
    return Array.isArray(saved) ? saved.flatMap((one) => readProject(one) ?? []) : []
  }

  private save(projects: Project[]): void {
    this.kv.set(KEY, projects)
  }

  list(): ProjectSummary[] {
    return this.all()
      .sort((a, b) => b.updatedAt - a.updatedAt)
      .map(summariseProject)
  }

  get(id: string): Project | null {
    return this.all().find((project) => project.id === id) ?? null
  }

  create(name: string, now = Date.now()): Project {
    const projects = this.all()
    if (projects.length >= MAX_PROJECTS) throw new Error(`There can be up to ${MAX_PROJECTS} projects`)
    const project: Project = { id: randomUUID(), name: oneLine(name, MAX_PROJECT_NAME) || 'Untitled project', description: '', instructions: '', files: [], createdAt: now, updatedAt: now }
    this.save([...projects, project])
    return project
  }

  private change(id: string, edit: (project: Project) => Project): Project {
    const projects = this.all()
    const at = projects.findIndex((project) => project.id === id)
    if (at === -1) throw new Error('No such project')
    const next = { ...edit(projects[at]!), updatedAt: Date.now() }
    projects[at] = next
    this.save(projects)
    return next
  }

  update(id: string, patch: { name?: unknown; description?: unknown; instructions?: unknown }): Project {
    return this.change(id, (project) => ({
      ...project,
      ...(typeof patch.name === 'string' ? { name: oneLine(patch.name, MAX_PROJECT_NAME) || project.name } : {}),
      ...(typeof patch.description === 'string' ? { description: oneLine(patch.description, MAX_PROJECT_DESCRIPTION) } : {}),
      ...(typeof patch.instructions === 'string' ? { instructions: patch.instructions.slice(0, MAX_PROJECT_INSTRUCTIONS) } : {})
    }))
  }

  delete(id: string): void {
    this.save(this.all().filter((project) => project.id !== id))
  }

  /** Adds text files, replacing ones of the same name. Pictures, binaries and files over the limits are left out, by name. */
  async addFiles(id: string, paths: string[]): Promise<{ project: Project; skipped: string[] }> {
    const skipped: string[] = []
    const read: { name: string; content: string }[] = []
    for (const path of paths.slice(0, MAX_PROJECT_FILES)) {
      const name = basename(path)
      try {
        if ((await stat(path)).size > MAX_PROJECT_FILE_CHARS * 4) throw new Error('too big')
        read.push({ name, content: await readFile(path, 'utf8') })
      } catch {
        skipped.push(name)
      }
    }
    const added = this.addText(id, read)
    return { project: added.project, skipped: [...skipped, ...added.skipped] }
  }

  /** Text already read, as from files dropped on the project's page. */
  addText(id: string, files: { name: string; content: string }[]): { project: Project; skipped: string[] } {
    const skipped: string[] = []
    const read: Project['files'] = []
    for (const { name, content } of files.slice(0, MAX_PROJECT_FILES)) {
      const clean = basename(String(name)).slice(0, 200) || 'file.txt'
      // A NUL or a lot of replacement characters means it isn't text.
      if (typeof content !== 'string' || content.includes('\0') || (content.match(/\uFFFD/g)?.length ?? 0) > 20 || content.length > MAX_PROJECT_FILE_CHARS) skipped.push(clean)
      else read.push({ name: clean, content, addedAt: Date.now() })
    }
    const project = this.change(id, (project) => {
      let files = [...project.files.filter((file) => !read.some((added) => added.name === file.name)), ...read]
      // The newest go back out if everything together is too much to send.
      while (files.length > MAX_PROJECT_FILES || knowledgeChars({ files }) > MAX_PROJECT_KNOWLEDGE_CHARS) {
        const dropped = files.pop()!
        skipped.push(dropped.name)
      }
      files = files.sort((a, b) => a.name.localeCompare(b.name))
      return { ...project, files }
    })
    return { project, skipped }
  }

  removeFile(id: string, name: string): Project {
    return this.change(id, (project) => ({ ...project, files: project.files.filter((file) => file.name !== name) }))
  }
}
