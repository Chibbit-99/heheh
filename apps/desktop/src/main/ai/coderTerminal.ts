import { spawn, type ChildProcess } from 'node:child_process'
import { randomUUID } from 'node:crypto'
import type { WebContents } from 'electron'
import type { TerminalEvent } from '@scbrowser/shared'
import { commandEnv, findProgram } from './coderTools'

/**
 * A real terminal (a pseudo-terminal, so prompts, colours, Ctrl C and full-screen programs work)
 * without a native module: Python's own `pty`, which Linux and Macs have. It copies between the
 * terminal and its pipes, and takes "columns rows" lines on fd 3 to resize it.
 */
export const PTY_HELPER = String.raw`
import os, pty, sys, select, struct, fcntl, termios, signal
shell, cols, rows = sys.argv[1], int(sys.argv[2]), int(sys.argv[3])
pid, fd = pty.fork()
if pid == 0:
    os.execvp(shell, [shell, '-i'])
def size(c, r):
    fcntl.ioctl(fd, termios.TIOCSWINSZ, struct.pack('HHHH', r, c, 0, 0))
def out(data):
    while data:
        data = data[os.write(1, data):]
size(cols, rows)
watch, pending = [fd, 0, 3], b''
while True:
    try:
        ready = select.select(watch, [], [])[0]
    except InterruptedError:
        continue
    if fd in ready:
        try:
            data = os.read(fd, 65536)
        except OSError:
            data = b''
        if not data:
            break
        out(data)
    if 0 in ready:
        data = os.read(0, 65536)
        if not data:
            os.kill(pid, signal.SIGHUP)
            break
        os.write(fd, data)
    if 3 in ready:
        data = os.read(3, 256)
        if not data:
            watch.remove(3)
        pending += data
        while b'\n' in pending:
            line, pending = pending.split(b'\n', 1)
            try:
                c, r = (int(part) for part in line.split())
                size(c, r)
                os.kill(pid, signal.SIGWINCH)
            except (ValueError, OSError):
                pass
try:
    status = os.waitpid(pid, 0)[1]
    sys.exit(os.waitstatus_to_exitcode(status))
except ChildProcessError:
    sys.exit(0)
`

/** How the terminal is run here: a real one through Python, `script` without resizing, or plain pipes on Windows. */
export type TerminalKind = 'pty' | 'script' | 'pipes'

interface Session {
  child: ChildProcess
  owner: WebContents
  kind: TerminalKind
}

const clampSize = (value: number, max: number) => Math.max(2, Math.min(max, Math.round(value) || 2))

/** Terminals opened from Terra Code, each in the project folder, ended with the page that opened them. */
export class CoderTerminals {
  private readonly sessions = new Map<string, Session>()

  start(owner: WebContents, cwd: string, cols: number, rows: number): { id: string; kind: TerminalKind } {
    const id = randomUUID()
    const env = { ...commandEnv(), TERM: 'xterm-256color', COLORTERM: 'truecolor', TERM_PROGRAM: 'scTerra' }
    const c = clampSize(cols, 500)
    const r = clampSize(rows, 200)
    let child: ChildProcess
    let kind: TerminalKind
    if (process.platform === 'win32') {
      kind = 'pipes'
      child = spawn(findProgram('pwsh') ?? 'powershell.exe', ['-NoLogo'], { cwd, env, windowsHide: true })
    } else {
      const shell = process.env.SHELL || (process.platform === 'darwin' ? '/bin/zsh' : '/bin/bash')
      const python = findProgram('python3')
      if (python) {
        kind = 'pty'
        child = spawn(python, ['-c', PTY_HELPER, shell, String(c), String(r)], { cwd, env, stdio: ['pipe', 'pipe', 'pipe', 'pipe'] })
      } else {
        kind = 'script'
        const args = process.platform === 'darwin' ? ['-q', '/dev/null', shell, '-i'] : ['-qfc', `stty cols ${c} rows ${r}; exec ${shell} -i`, '/dev/null']
        child = spawn('script', args, { cwd, env })
      }
    }
    const session: Session = { child, owner, kind }
    this.sessions.set(id, session)
    const send = (event: TerminalEvent) => {
      if (!owner.isDestroyed()) owner.send('coder:terminal', event)
    }
    const data = (chunk: Buffer) => send({ id, type: 'data', data: chunk.toString('utf8') })
    child.stdout?.on('data', data)
    child.stderr?.on('data', data)
    child.on('error', (error) => send({ id, type: 'data', data: `\r\nCouldn't start the terminal: ${error.message}\r\n` }))
    child.on('exit', (code) => {
      this.sessions.delete(id)
      send({ id, type: 'exit', code })
    })
    // A terminal never outlives the page that opened it.
    owner.once('destroyed', () => this.stop(id))
    owner.once('did-navigate', () => this.stop(id))
    return { id, kind }
  }

  write(owner: WebContents, id: string, data: string): void {
    const session = this.sessions.get(id)
    if (session?.owner !== owner) return
    // Plain pipes have no terminal to turn Enter's carriage return into a new line.
    session.child.stdin?.write(session.kind === 'pipes' ? data.replace(/\r/g, '\r\n') : data)
  }

  resize(owner: WebContents, id: string, cols: number, rows: number): void {
    const session = this.sessions.get(id)
    if (session?.owner !== owner || session.kind !== 'pty') return
    const control = session.child.stdio[3] as NodeJS.WritableStream | null
    control?.write(`${clampSize(cols, 500)} ${clampSize(rows, 200)}\n`)
  }

  stop(id: string): void {
    const session = this.sessions.get(id)
    if (!session) return
    this.sessions.delete(id)
    session.child.stdin?.end()
    session.child.kill('SIGHUP')
  }

  stopAll(): void {
    for (const id of [...this.sessions.keys()]) this.stop(id)
  }
}
