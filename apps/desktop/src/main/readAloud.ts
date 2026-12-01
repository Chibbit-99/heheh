export const READ_ALOUD_WORLD = 1006

/** The sentence being read, marked on the page. Its own colour, as the page's CSS is the page's. */
export const READ_ALOUD_CSS = '::highlight(sc-read-aloud) { background-color: rgb(255 214 102 / 0.45); color: inherit; }'

/**
 * Speaks the selection or the page's main text, or stops if it's already speaking. Long text goes
 * in pieces (sentences), as Chromium stops long utterances partway. Each piece is found again in the
 * page's own text so it can be marked as it's read and kept in view, and while reading, a click on a
 * sentence (not on a link or a field) reads from there.
 */
export const READ_ALOUD = `(async () => {
  const speech = window.speechSynthesis
  if (speech.speaking || window.__scReadAloud) {
    window.__scReadAloud?.stop()
    speech.cancel()
    return 'stopped'
  }
  if (speech.getVoices().length === 0) await new Promise((done) => { speech.addEventListener('voiceschanged', done, { once: true }); setTimeout(done, 800) })
  if (speech.getVoices().length === 0) return 'no-voices'
  const selection = getSelection()
  const picked = String(selection || '').trim()
  const root = document.querySelector('article') || document.querySelector('main') || document.body
  const text = (picked || root.innerText || '').slice(0, 60000)
  const pieces = (text.match(/[^.!?\\n]{1,220}[.!?\\n]*|[.!?\\n]+/g) || []).map((piece) => piece.trim()).filter(Boolean)

  // The page's text, node by node, and the same without spaces, as innerText lays spacing out differently.
  const scope = picked && selection.rangeCount ? selection.getRangeAt(0).commonAncestorContainer : root
  const walker = document.createTreeWalker(scope.nodeType === 3 ? scope.parentNode : scope, NodeFilter.SHOW_TEXT, {
    acceptNode: (node) => (node.parentElement && !node.parentElement.closest('script,style,noscript,template') ? NodeFilter.FILTER_ACCEPT : NodeFilter.FILTER_REJECT)
  })
  const nodes = []
  let flat = ''
  for (let node = walker.nextNode(); node && flat.length < 400000; node = walker.nextNode()) {
    nodes.push({ node, start: flat.length })
    flat += node.textContent
  }
  const squeeze = []
  let squeezed = ''
  for (let i = 0; i < flat.length; i++) if (!/\\s/.test(flat[i])) { squeeze.push(i); squeezed += flat[i] }
  const at = (index) => {
    let low = 0
    let high = nodes.length - 1
    while (low < high) {
      const mid = (low + high + 1) >> 1
      if (nodes[mid].start <= index) low = mid
      else high = mid - 1
    }
    return { node: nodes[low].node, offset: Math.min(index - nodes[low].start, nodes[low].node.textContent.length) }
  }
  let from = 0
  const ranges = pieces.map((piece) => {
    const key = piece.replace(/\\s+/g, '')
    const found = key && nodes.length ? squeezed.indexOf(key, from) : -1
    if (found === -1) return null
    from = found + key.length
    const start = at(squeeze[found])
    const end = at(squeeze[found + key.length - 1] + 1)
    try {
      const range = new Range()
      range.setStart(start.node, start.offset)
      range.setEnd(end.node, end.offset)
      return range
    } catch {
      return null
    }
  })

  const canMark = typeof Highlight !== 'undefined' && !!CSS.highlights
  const mark = (index) => {
    if (!canMark) return
    const range = ranges[index]
    if (!range) return CSS.highlights.delete('sc-read-aloud')
    CSS.highlights.set('sc-read-aloud', new Highlight(range))
    const box = range.getBoundingClientRect()
    if (box.height > 0 && (box.top < 80 || box.bottom > innerHeight - 80)) scrollBy({ top: box.top - innerHeight / 3, behavior: 'smooth' })
  }
  let generation = 0
  const stop = () => {
    generation++
    if (canMark) CSS.highlights.delete('sc-read-aloud')
    removeEventListener('click', onClick, true)
    window.__scReadAloud = null
  }
  const speakFrom = (first) => {
    const mine = ++generation
    speech.cancel()
    pieces.slice(first).forEach((piece, k) => {
      const utterance = new SpeechSynthesisUtterance(piece)
      utterance.onstart = () => mine === generation && mark(first + k)
      if (first + k === pieces.length - 1) utterance.onend = () => mine === generation && stop()
      speech.speak(utterance)
    })
  }
  const onClick = (event) => {
    if (!(event.target instanceof Element) || event.target.closest('a,button,input,textarea,select,label,summary,[contenteditable],[role="button"],[role="link"]')) return
    const caret = document.caretRangeFromPoint(event.clientX, event.clientY)
    if (!caret) return
    const index = ranges.findIndex((range) => {
      try {
        return !!range && range.isPointInRange(caret.startContainer, caret.startOffset)
      } catch {
        return false
      }
    })
    if (index !== -1) speakFrom(index)
  }
  window.__scReadAloud = { stop }
  addEventListener('click', onClick, true)
  speakFrom(0)
  return 'speaking'
})()`
