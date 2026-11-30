import { mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { DatabaseSync } from 'node:sqlite'
import { describe, expect, it } from 'vitest'
import { MAX_PROJECT_FILE_CHARS } from '@scbrowser/shared'
import { ProjectsStore } from './projects'
import { migrate } from './storage/database'
import { KeyValueRepo } from './storage/kv'

function store() {
  const db = new DatabaseSync(':memory:')
  migrate(db)
  return new ProjectsStore(new KeyValueRepo(db))
}

describe('projects', () => {
  it('are made, named, given instructions and listed newest first', () => {
    const projects = store()
    const first = projects.create('  Kitchen\nrenovation ')
    expect(first.name).toBe('Kitchen renovation')
    const second = projects.create('')
    expect(second.name).toBe('Untitled project')
    projects.update(first.id, { instructions: 'Use metric.', description: 'The\nnew kitchen', name: 42 })
    const saved = projects.get(first.id)!
    expect(saved).toMatchObject({ name: 'Kitchen renovation', instructions: 'Use metric.', description: 'The new kitchen' })
    expect(projects.list()[0]!.id).toBe(first.id)
    projects.delete(second.id)
    expect(projects.list()).toHaveLength(1)
    expect(() => projects.update('nope', {})).toThrow()
  })

  it('take text files, replacing one of the same name, and leave out what isn’t text or is too big', async () => {
    const projects = store()
    const { id } = projects.create('Notes')
    const dir = mkdtempSync(join(tmpdir(), 'scb-project-'))
    writeFileSync(join(dir, 'brief.md'), '# Brief\nKeep it short.')
    writeFileSync(join(dir, 'photo.png'), Buffer.from([0x89, 0x50, 0x4e, 0x47, 0, 0, 0, 1]))
    writeFileSync(join(dir, 'huge.txt'), 'x'.repeat(MAX_PROJECT_FILE_CHARS + 1))
    const { project, skipped } = await projects.addFiles(id, [join(dir, 'brief.md'), join(dir, 'photo.png'), join(dir, 'huge.txt'), join(dir, 'missing.txt')])
    expect(project.files.map((file) => file.name)).toEqual(['brief.md'])
    expect(skipped.sort()).toEqual(['huge.txt', 'missing.txt', 'photo.png'])
    writeFileSync(join(dir, 'brief.md'), 'Second version')
    const again = await projects.addFiles(id, [join(dir, 'brief.md')])
    expect(again.project.files).toHaveLength(1)
    expect(again.project.files[0]!.content).toBe('Second version')
    expect(projects.removeFile(id, 'brief.md').files).toEqual([])
  })
})
