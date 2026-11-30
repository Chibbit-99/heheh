/** A repository, issue or pull request on github.com, read from its address. */
export interface GithubTarget {
  /** owner/name */
  repo: string
  kind: 'repo' | 'issue' | 'pull'
  number?: number
}

/** First parts of github.com addresses that aren't repositories. */
const NOT_OWNERS = new Set(['settings', 'orgs', 'organizations', 'marketplace', 'explore', 'topics', 'trending', 'collections', 'sponsors', 'notifications', 'issues', 'pulls', 'search', 'login', 'logout', 'signup', 'new', 'codespaces', 'features', 'about', 'pricing', 'enterprise', 'apps', 'site', 'security', 'customer-stories', 'readme', 'team', 'contact', 'dashboard', 'stars', 'watching', 'account', 'users', 'gist'])

export function githubTarget(url: string): GithubTarget | null {
  if (!URL.canParse(url)) return null
  const parsed = new URL(url)
  if (parsed.protocol !== 'https:' || (parsed.hostname !== 'github.com' && parsed.hostname !== 'www.github.com')) return null
  const [owner, name, section, number] = parsed.pathname.split('/').filter(Boolean)
  if (!owner || !name || NOT_OWNERS.has(owner.toLowerCase()) || !/^[\w.-]+$/.test(owner) || !/^[\w.-]+$/.test(name)) return null
  const repo = `${owner}/${name.replace(/\.git$/, '')}`
  if ((section === 'issues' || section === 'pull') && number && /^\d+$/.test(number)) return { repo, kind: section === 'pull' ? 'pull' : 'issue', number: Number(number) }
  return { repo, kind: 'repo' }
}

/** Whether a git remote points at the repository, over HTTPS or SSH, with or without .git. */
export function remoteIsRepo(remote: string, repo: string): boolean {
  const match = /github\.com[:/]([\w.-]+\/[\w.-]+?)(?:\.git)?\/?$/i.exec(remote.trim())
  return !!match && match[1]!.toLowerCase() === repo.toLowerCase()
}

/** The words on a GitHub page's tab, without " · owner/name" and "· GitHub" after them. */
export const githubPageTitle = (title: string) => title.split(' · ')[0]!.replace(/ by [\w-]+ · Pull Request #\d+$/, '').trim()

/** What Terra Code is asked to do, from what was open on GitHub. Empty for a repository. */
export function githubTask(target: GithubTarget, title: string): string {
  const name = githubPageTitle(title)
  if (target.kind === 'issue') return `Work on issue #${target.number} in ${target.repo}${name ? `: “${name}”` : ''}. Read the issue first (gh issue view ${target.number}), then make the change and say how you checked it.`
  if (target.kind === 'pull') return `Review pull request #${target.number} in ${target.repo}${name ? `, “${name}”` : ''}. Read it with gh pr view ${target.number} and gh pr diff ${target.number}, then say what looks wrong or risky, file by file, without changing anything.`
  return ''
}
