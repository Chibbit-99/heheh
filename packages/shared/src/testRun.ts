/**
 * What a test run printed, in a few numbers: passed, failed and skipped, and the names of what
 * failed. It reads the summaries of common runners (Vitest, Jest, Mocha, pytest, go test, cargo,
 * Playwright) and gives up (null) on anything else, so a card only shows when it's sure.
 */
export interface TestRun {
  passed: number
  failed: number
  skipped: number
  /** The failing tests' names, as the runner wrote them, at most 8. */
  failures: string[]
}

const count = (text: string, pattern: RegExp): number | null => {
  const match = pattern.exec(text)
  return match ? Number(match[1]) : null
}

/** Tests' names the runner said failed, without its decoration. */
function failingNames(output: string): string[] {
  const names: string[] = []
  const add = (name: string | undefined) => {
    const clean = name?.replace(/\s+\d+(?:\.\d+)?m?s$/, '').trim()
    if (clean && !names.includes(clean) && names.length < 8) names.push(clean)
  }
  for (const line of output.split('\n')) {
    let match: RegExpExecArray | null
    // Vitest: " × adds two numbers 3ms" or " FAIL  src/a.test.ts > adds"
    if ((match = /^\s*(?:×|✗|✕)\s+(.+)$/.exec(line))) add(match[1])
    else if ((match = /^\s*FAIL\s+\S+\s+>\s+(.+)$/.exec(line))) add(match[1])
    // Jest: "  ● Suite › does a thing"
    else if ((match = /^\s*●\s+(.+›.+)$/.exec(line))) add(match[1])
    // pytest: "FAILED tests/test_a.py::test_b - AssertionError"
    else if ((match = /^FAILED\s+(\S+)/.exec(line))) add(match[1])
    // go test: "--- FAIL: TestThing (0.00s)"
    else if ((match = /^\s*--- FAIL:\s+(\S+)/.exec(line))) add(match[1])
    // cargo: "test tests::thing ... FAILED"
    else if ((match = /^test\s+(\S+)\s+\.\.\.\s+FAILED/.exec(line))) add(match[1])
  }
  return names
}

export function parseTestRun(output: string): TestRun | null {
  // Colour codes would split the words the summaries are read by.
  const text = output.replace(/\x1b\[[0-9;]*m/g, '')
  let passed: number | null = null
  let failed: number | null = null
  let skipped: number | null = null

  // Vitest: "Tests  41 passed | 1 failed | 2 skipped (44)"
  const vitest = /^\s*Tests\s+(.+\(\d+\))\s*$/m.exec(text)
  // Jest: "Tests:       1 failed, 41 passed, 42 total"
  const jest = /^Tests:\s+(.+total)\s*$/m.exec(text)
  // pytest: "==== 1 failed, 41 passed, 2 skipped in 0.12s ===="
  const pytest = /^=+\s+((?:\d+ \w+(?:, )?)+) in [\d.]+s/m.exec(text)
  // cargo: "test result: FAILED. 41 passed; 1 failed; 0 ignored"
  const cargo = /test result: \w+\.\s+(\d+) passed;\s+(\d+) failed;\s+(\d+) ignored/.exec(text)
  // Playwright: "  1 failed" … "  41 passed (12.3s)"
  const playwright = /^\s+\d+ passed \([\d.]+m?s\)\s*$/m.test(text)

  if (vitest || jest || pytest) {
    const summary = (vitest ?? jest ?? pytest)![1]!
    passed = count(summary, /(\d+) passed/)
    failed = count(summary, /(\d+) failed/)
    skipped = count(summary, /(\d+) (?:skipped|todo|pending)/)
  } else if (cargo) {
    passed = Number(cargo[1])
    failed = Number(cargo[2])
    skipped = Number(cargo[3])
  } else if (playwright) {
    passed = count(text, /^\s+(\d+) passed/m)
    failed = count(text, /^\s+(\d+) failed/m)
    skipped = count(text, /^\s+(\d+) skipped/m)
  } else if (/^\s*\d+ passing \(/m.test(text)) {
    // Mocha: "  41 passing (2s)" and "  1 failing"
    passed = count(text, /^\s*(\d+) passing/m)
    failed = count(text, /^\s*(\d+) failing/m)
    skipped = count(text, /^\s*(\d+) pending/m)
  } else if (/^(?:ok|FAIL|---)\s/m.test(text) && /^(?:ok\s+\S+\s+[\d.]+s|FAIL\s+\S+\s+[\d.]+s|PASS|FAIL)$/m.test(text)) {
    // go test: one "ok  pkg 0.01s" or "FAIL pkg 0.01s" a package, "--- FAIL:" a test.
    passed = (text.match(/^\s*--- PASS:/gm) ?? []).length
    failed = (text.match(/^\s*--- FAIL:/gm) ?? []).length
    if (passed === 0 && failed === 0) {
      passed = (text.match(/^ok\s+\S+/gm) ?? []).length
      failed = (text.match(/^FAIL\s+\S+\s+[\d.]+s/gm) ?? []).length
    }
  }
  if (passed === null && failed === null) return null
  return { passed: passed ?? 0, failed: failed ?? 0, skipped: skipped ?? 0, failures: (failed ?? 0) > 0 ? failingNames(text) : [] }
}
