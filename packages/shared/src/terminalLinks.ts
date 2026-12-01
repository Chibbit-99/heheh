/** A file and line a terminal printed, such as `src/app.ts:12:5` or `src/app.ts(12,5)`, where it sits on its line. */
export interface TerminalFileRef {
  /** Where it starts and ends on the line, in characters, end not included. */
  start: number
  end: number
  /** Relative to the project folder, with forward slashes. */
  path: string
  line: number
}

// A path with a dot-extension, then :line[:column] or (line,column), as compilers, linters and test runners print them.
const FILE_LINE = /(?<![\w./\\-])((?:[A-Za-z]:)?[\w.@+\\/-]*[\w@+-]\.[A-Za-z][A-Za-z0-9]{0,9})(?::(\d{1,7})(?::\d{1,7})?|\((\d{1,7}),\d{1,7}\))/g

/**
 * The project files a line of terminal output points at, with their line numbers. Paths outside the
 * project (absolute elsewhere, or climbing out with `..`) and addresses (`http://…:8080`) are left out.
 */
export function terminalFileRefs(text: string, folder: string): TerminalFileRef[] {
  const root = folder.replace(/\\/g, '/').replace(/\/+$/, '')
  const refs: TerminalFileRef[] = []
  // Anything inside a web address is part of the address, not a file.
  const addresses = [...text.matchAll(/\b[a-z][\w+.-]*:\/\/\S+/gi)].map((found) => [found.index, found.index + found[0].length] as const)
  for (const match of text.matchAll(FILE_LINE)) {
    const raw = match[1]!
    const line = Number(match[2] ?? match[3])
    if (!line || addresses.some(([from, to]) => match.index < to && match.index + match[0].length > from)) continue
    let path = raw.replace(/\\/g, '/')
    const absolute = path.startsWith('/') || /^[A-Za-z]:\//.test(path)
    if (absolute) {
      if (!root || !(path.toLowerCase().startsWith(`${root.toLowerCase()}/`))) continue
      path = path.slice(root.length + 1)
    }
    path = path.replace(/^(\.\/)+/, '')
    if (!path || path.split('/').includes('..')) continue
    refs.push({ start: match.index, end: match.index + match[0].length, path, line })
  }
  return refs
}
