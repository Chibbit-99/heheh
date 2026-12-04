import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'

const source = readFileSync(new URL('../assets/ui/internal.js', import.meta.url), 'utf8')
const prelude = source.slice(source.indexOf(';(() => {') + ';(() => {'.length, source.indexOf('  // Tooltips,'))
function recorder(initialHash = '#keyboard') {
  const listeners = {}
  const status = { textContent: '' }
  const save = { disabled: true }
  const form = { querySelector: (selector) => selector === '[data-shortcut-save]' ? save : status }
  const input = { value: 'Ctrl+T', dataset: { shortcutRecord: 'new-tab', current: 'Ctrl+T' }, closest: (selector) => selector === 'form' ? form : input }
  const location = { host: 'settings', hash: initialHash }
  const context = {
    location, navigator: { platform: 'Linux x86_64' },
    history: { replaceState: (_state, _title, hash) => { location.hash = hash } },
    document: { hidden: false, addEventListener: (name, handler) => { listeners[name] = handler } },
    addEventListener: (name, handler) => { listeners[name] = handler },
  }
  vm.runInNewContext(prelude, context)
  const focus = () => listeners.focusin({ target: input })
  const key = (key, properties = {}) => {
    const event = { key, code: key, ctrlKey: false, altKey: false, shiftKey: false, metaKey: false,
      preventDefault() { this.prevented = true }, stopImmediatePropagation() { this.stopped = true }, ...properties }
    listeners.keydown(event)
    return event
  }
  return { ...context, listeners, focus, key, input, status, save }
}

test('recording a destructive browser combo captures it without executing a DOM default', () => {
  const r = recorder()
  r.focus()
  assert.equal(r.location.hash, '#keyboard/record/new-tab')
  const event = r.key('w', { code: 'KeyW', ctrlKey: true })
  assert.equal(r.input.value, 'Ctrl+W')
  assert.equal(r.location.hash, '#keyboard')
  assert.equal(r.save.disabled, false)
  assert.ok(event.prevented && event.stopped)
})

test('modifier-only and unmodified typing do not finish; Escape cancels without changing the saved value', () => {
  const r = recorder()
  r.focus()
  r.key('Control', { ctrlKey: true })
  r.key('x', { code: 'KeyX' })
  assert.equal(r.location.hash, '#keyboard/record/new-tab')
  assert.equal(r.save.disabled, true)
  assert.match(r.status.textContent, /Use Ctrl/)
  r.key('Escape')
  assert.equal(r.location.hash, '#keyboard')
  assert.equal(r.input.value, 'Ctrl+T')
  assert.equal(r.save.disabled, true)
})

test('canonical named, physical punctuation, function and shifted digit keys match shared definitions', () => {
  for (const [key, properties, expected] of [
    ['Y', { code: 'KeyY', ctrlKey: true, shiftKey: true }, 'Ctrl+Shift+Y'],
    ['ArrowLeft', { altKey: true }, 'Alt+Left'],
    ['F12', { ctrlKey: true }, 'Ctrl+F12'],
    ['!', { code: 'Digit1', ctrlKey: true, shiftKey: true }, 'Ctrl+Shift+1'],
    ['?', { code: 'Slash', ctrlKey: true, shiftKey: true }, 'Ctrl+Shift+/'],
    ['+', { code: 'NumpadAdd', ctrlKey: true }, 'Ctrl+Plus'],
  ]) {
    const r = recorder()
    r.focus()
    r.key(key, properties)
    assert.equal(r.input.value, expected)
    assert.equal(r.location.hash, '#keyboard')
  }
})

test('blur, tab visibility changes and startup never leave native accelerators suspended', () => {
  const restored = recorder('#keyboard/record/new-tab')
  assert.equal(restored.location.hash, '#keyboard')
  for (const end of [r => r.listeners.blur(), r => r.listeners.focusout({ target: r.input }), r => { r.document.hidden = true; r.listeners.visibilitychange() }]) {
    const r = recorder()
    r.focus()
    end(r)
    assert.equal(r.location.hash, '#keyboard')
    assert.equal(r.input.value, 'Ctrl+T')
    assert.equal(r.save.disabled, true)
  }
})
