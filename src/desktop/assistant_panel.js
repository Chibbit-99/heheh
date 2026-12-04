// The host supplies state and listens for assistant-action events on this root.
export function mountAssistant(root) {
  const log = root.querySelector('.conversation')
  const setup = root.querySelector('.setup')
  const composer = root.querySelector('.composer')
  const input = root.querySelector('textarea')
  const send = root.querySelector('[data-action="send"]')
  let state = { ready: false, hostedAvailable: false, webSearch: false, includePage: true, streaming: false, turns: [] }
  const emit = (action, value) => root.dispatchEvent(new CustomEvent('assistant-action', { detail: { action, value } }))
  const updateSend = () => { send.disabled = !state.streaming && !input.value.trim(); send.setAttribute('aria-label', state.streaming ? 'Stop' : 'Send'); send.textContent = state.streaming ? '■' : '↑' }
  const submit = () => { if (state.streaming) return emit('stop'); const text = input.value.trim(); if (text) { emit('send', text); input.value = ''; updateSend() } }
  const onClick = (event) => {
    const button = event.target.closest('[data-action]')
    if (!button || button.disabled) return
    const action = button.dataset.action
    if (action === 'send') return submit()
    if (action === 'web' || action === 'page') { const value = button.getAttribute('aria-pressed') !== 'true'; button.setAttribute('aria-pressed', String(value)); return emit(action, value) }
    emit(action)
  }
  const onKeydown = (event) => { if (event.key === 'Enter' && !event.shiftKey && !event.isComposing) { event.preventDefault(); submit() } }
  root.addEventListener('click', onClick)
  input.addEventListener('input', updateSend)
  input.addEventListener('keydown', onKeydown)
  function render(next) {
    state = { ...state, ...next }
    root.querySelector('.model').textContent = state.model || ''
    setup.hidden = state.ready
    composer.hidden = !state.ready
    log.hidden = !state.ready
    setup.querySelector('p').textContent = state.hostedAvailable ? 'Use scTerra AI for free, with daily limits, or connect your own API key or local model.' : 'Connect an AI provider with your own API key, or a local model.'
    setup.querySelector('[data-action="hosted"]').hidden = !state.hostedAvailable
    setup.querySelector('.hosted-note').hidden = !state.hostedAvailable
    setup.querySelector('[data-action="settings"]').textContent = state.hostedAvailable ? 'Use my own key' : 'Set up AI'
    root.querySelector('[data-action="web"]').setAttribute('aria-pressed', String(state.webSearch))
    root.querySelector('[data-action="page"]').setAttribute('aria-pressed', String(state.includePage))
    log.replaceChildren()
    if (!state.turns.length) { const empty = document.createElement('div'); empty.className = 'empty'; const title = document.createElement('h2'); title.textContent = state.pageReadable ? 'What do you want to know about this page?' : 'What can I help with?'; empty.append(title); log.append(empty) }
    for (const turn of state.turns) { const message = document.createElement('div'); message.className = `message ${turn.role === 'user' ? 'user' : 'assistant-reply'}${turn.error ? ' error' : ''}`; message.textContent = turn.error || turn.content; log.append(message) }
    updateSend()
  }
  render.dispose = () => {
    root.removeEventListener('click', onClick)
    input.removeEventListener('input', updateSend)
    input.removeEventListener('keydown', onKeydown)
  }
  return render
}

// The native host supplies a transport; snapshots are always authoritative.
export function connectAssistant(root, host) {
  const render = mountAssistant(root)
  const onAction = (event) => host.dispatch(event.detail)
  root.addEventListener('assistant-action', onAction)
  const unsubscribe = host.subscribe(render)
  return () => {
    root.removeEventListener('assistant-action', onAction)
    unsubscribe()
    render.dispose()
  }
}
