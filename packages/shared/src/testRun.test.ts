import { describe, expect, it } from 'vitest'
import { parseTestRun } from './testRun'
import { WHATS_NEW } from './updates'

describe('parseTestRun', () => {
  it('reads Vitest, with the failing test', () => {
    const out = ` ❯ src/a.test.ts (3 tests | 1 failed) 12ms\n   × adds two numbers 3ms\n\n Test Files  1 failed (1)\n      Tests  2 passed | 1 failed (3)\n`
    expect(parseTestRun(out)).toEqual({ passed: 2, failed: 1, skipped: 0, failures: ['adds two numbers'] })
  })
  it('reads Jest', () => {
    const out = `  ● Maths › adds\n\n    expect(received)\n\nTests:       1 failed, 41 passed, 42 total\nSnapshots:   0 total`
    expect(parseTestRun(out)).toEqual({ passed: 41, failed: 1, skipped: 0, failures: ['Maths › adds'] })
  })
  it('reads pytest and go test', () => {
    expect(parseTestRun('FAILED tests/test_a.py::test_b - AssertionError\n===== 1 failed, 4 passed, 1 skipped in 0.12s =====')).toEqual({ passed: 4, failed: 1, skipped: 1, failures: ['tests/test_a.py::test_b'] })
    expect(parseTestRun('=== RUN   TestA\n--- PASS: TestA (0.00s)\n=== RUN   TestB\n--- FAIL: TestB (0.00s)\nFAIL\nFAIL\texample.com/m\t0.01s')).toEqual({ passed: 1, failed: 1, skipped: 0, failures: ['TestB'] })
  })
  it('reads cargo and Mocha, and says nothing about anything else', () => {
    expect(parseTestRun('test result: ok. 12 passed; 0 failed; 1 ignored; 0 measured')).toEqual({ passed: 12, failed: 0, skipped: 1, failures: [] })
    expect(parseTestRun('  3 passing (20ms)\n  1 pending')).toEqual({ passed: 3, failed: 0, skipped: 1, failures: [] })
    expect(parseTestRun('hello\nworld')).toBeNull()
    expect(parseTestRun('npm ERR! missing script: test')).toBeNull()
  })
})

describe('1.0.3', () => {
  it('says what’s new', () => {
    expect(WHATS_NEW[0]!.version).toBe('1.0.3')
    expect(WHATS_NEW[0]!.items.length).toBeGreaterThan(3)
  })
})
