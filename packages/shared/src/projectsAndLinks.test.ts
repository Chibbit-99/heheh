import { describe, expect, it } from 'vitest'
import { chatArtifacts, githubTarget, githubTask, knowledgeChars, projectPrompt, quietNotificationRequest, remoteIsRepo, sendTargets } from './index'

describe('projects', () => {
  it('tells the model the project, its instructions and its files', () => {
    const prompt = projectPrompt({ name: 'Kitchen', instructions: 'Answer in metric.', files: [{ name: 'plan "v2".md', content: 'Bench 2.4 m', addedAt: 1 }] })
    expect(prompt).toContain('project "Kitchen"')
    expect(prompt).toContain('<instructions>\nAnswer in metric.\n</instructions>')
    expect(prompt).toContain(`<file name="plan 'v2'.md">\nBench 2.4 m\n</file>`)
    expect(projectPrompt({ name: 'Empty', instructions: '  ', files: [] })).not.toContain('<instructions>')
    expect(knowledgeChars({ files: [{ name: 'a', content: 'abc', addedAt: 1 }, { name: 'b', content: 'de', addedAt: 1 }] })).toBe(5)
  })

  it('finds the reports and files a chat made, the newest of each once', () => {
    const report = (title: string, summary: string) => ['Here it is.', '```scterra-report', JSON.stringify({ title, summary, theme: 'clean', blocks: [{ type: 'paragraph', text: 'Body' }] }), '```'].join('\n')
    const found = chatArtifacts(
      {
        id: 'c1',
        title: 'Trip',
        updatedAt: 5,
        turns: [
          { role: 'user', content: 'plan it' },
          { role: 'assistant', content: report('Lisbon plan', 'First go') },
          { role: 'assistant', content: report('Lisbon plan', 'Second go') },
          { role: 'assistant', content: 'Here:\n````scterra-file name="index.html"\n<h1>Hi there</h1>\n````' }
        ]
      },
      'p1'
    )
    const lisbon = found.find((one) => one.kind === 'report')
    expect(found.filter((one) => one.kind === 'report')).toHaveLength(1)
    expect(lisbon?.preview).toContain('Second go')
    expect(lisbon).toMatchObject({ chatId: 'c1', chatTitle: 'Trip', project: 'p1' })
    expect(found.find((one) => one.kind === 'file')).toMatchObject({ title: 'index.html', preview: '<h1>Hi there</h1>' })
  })
})

describe('GitHub pages in Terra Code', () => {
  it('reads repositories, issues and pull requests, and nothing else', () => {
    expect(githubTarget('https://github.com/sc-simpledev/scBrowser')).toEqual({ repo: 'sc-simpledev/scBrowser', kind: 'repo' })
    expect(githubTarget('https://github.com/a/b/issues/12')).toEqual({ repo: 'a/b', kind: 'issue', number: 12 })
    expect(githubTarget('https://github.com/a/b/pull/7/files')).toEqual({ repo: 'a/b', kind: 'pull', number: 7 })
    expect(githubTarget('https://github.com/a/b/tree/main/src')).toEqual({ repo: 'a/b', kind: 'repo' })
    expect(githubTarget('https://github.com/settings/profile')).toBeNull()
    expect(githubTarget('https://github.com/a')).toBeNull()
    expect(githubTarget('https://gitlab.com/a/b')).toBeNull()
    expect(githubTarget('http://github.com/a/b')).toBeNull()
  })

  it('matches a clone by its remote, over HTTPS or SSH', () => {
    expect(remoteIsRepo('https://github.com/A/b.git\n', 'a/b')).toBe(true)
    expect(remoteIsRepo('git@github.com:a/b.git', 'a/b')).toBe(true)
    expect(remoteIsRepo('https://github.com/a/bc', 'a/b')).toBe(false)
  })

  it('turns an issue or pull request into the task, from its tab title', () => {
    expect(githubTask({ repo: 'a/b', kind: 'issue', number: 3 }, 'Login fails on Safari · Issue #3 · a/b · GitHub')).toContain('issue #3 in a/b: “Login fails on Safari”')
    expect(githubTask({ repo: 'a/b', kind: 'pull', number: 9 }, 'Add dark mode by sam · Pull Request #9 · a/b · GitHub')).toContain('gh pr diff 9')
    expect(githubTask({ repo: 'a/b', kind: 'repo' }, 'a/b')).toBe('')
  })
})

describe('quieter notification requests', () => {
  it('holds a request made without a click, and every request once most were refused', () => {
    expect(quietNotificationRequest('auto', false, { blocked: 0, allowed: 0 })).toBe(true)
    expect(quietNotificationRequest('auto', true, { blocked: 0, allowed: 0 })).toBe(false)
    expect(quietNotificationRequest('auto', true, { blocked: 4, allowed: 1 })).toBe(true)
    expect(quietNotificationRequest('auto', true, { blocked: 4, allowed: 3 })).toBe(false)
    expect(quietNotificationRequest('never', false, { blocked: 9, allowed: 0 })).toBe(false)
    expect(quietNotificationRequest('always', true, { blocked: 0, allowed: 0 })).toBe(true)
  })
})

describe('sending tabs between devices', () => {
  it('offers the other devices, newest first, leaving out this one and ones long gone', () => {
    const now = 1_000 * 86_400_000
    const devices = { me: { name: 'Laptop', seen: now }, a: { name: 'Desktop', seen: now - 1000 }, b: { name: 'Old PC', seen: now - 200 * 86_400_000 }, c: { name: 'Work', seen: now - 10 } }
    expect(sendTargets(devices, 'me', now).map((d) => d.name)).toEqual(['Work', 'Desktop'])
    expect(sendTargets(undefined, 'me', now)).toEqual([])
  })
})
