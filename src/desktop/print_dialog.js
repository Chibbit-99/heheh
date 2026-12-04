// The live parts of the print box, as the original PrintDialog's React state: the count of pages
// or sheets, the page range check, Save or Print, the Close tooltip, and a fresh preview whenever
// the pages or the layout change. The browser runs it once the box has loaded; the box's own
// address is a data: page, so it keeps nothing in storage.
;(() => {
  if (window.__scPrint) return

  /** The original's parsePageRanges: empty means every page; null when something can't be read. */
  const parsePageRanges = (text, pageCount) => {
    const trimmed = text.trim()
    if (!trimmed) return [{ from: 1, to: pageCount }]
    const ranges = []
    for (const part of trimmed.split(/\s*,\s*/)) {
      const match = /^(\d+)(?:\s*-\s*(\d+))?$/.exec(part)
      if (!match) return null
      const from = Number(match[1])
      const to = match[2] === undefined ? from : Number(match[2])
      if (from < 1 || to < from || to > pageCount) return null
      ranges.push({ from, to })
    }
    return ranges
  }
  /** How many pages the ranges cover, each once. */
  const pageTotal = (ranges) => {
    const seen = new Set()
    for (const { from, to } of ranges) for (let page = from; page <= to; page++) seen.add(page)
    return seen.size
  }

  const form = () => document.querySelector('form[data-print]')
  const field = (box, name) => new FormData(box).get(name) ?? ''
  let timer = 0

  const sync = () => {
    const box = form()
    if (!box) return
    const count = Number(box.dataset.pages) || 0
    const custom = field(box, 'page-selection') === 'custom'
    const toPdf = field(box, 'destination') === 'pdf'
    const range = box.querySelector('input[name=pages]')
    const typed = custom ? range.value : ''
    // Without a page count (no preview yet), the browser checks the range when it's sent.
    const ranges = count ? parsePageRanges(typed, count) : []
    range.setAttribute('aria-invalid', String(!ranges))
    const pages = ranges && count ? pageTotal(ranges) : 0
    const copies = toPdf ? 1 : Math.min(99, Math.max(1, Math.round(Number(field(box, 'copies')) || 1)))
    const sheets = Math.ceil((pages * copies) / (field(box, 'duplex') === 'on' && !toPdf ? 2 : 1))
    const label = document.querySelector('[data-print-count]')
    if (label) label.textContent = !count ? '' : toPdf ? `${pages} ${pages === 1 ? 'page' : 'pages'}` : `${sheets} ${sheets === 1 ? 'sheet' : 'sheets'} of paper`

    const busy = 'busy' in box.dataset
    const submit = box.querySelector('[data-print-submit]')
    if (submit) {
      submit.disabled = busy || !ranges || (count > 0 && pages === 0)
      submit.querySelector('[data-print-icon=pdf]').hidden = !toPdf
      submit.querySelector('[data-print-icon=printer]').hidden = toPdf
      submit.querySelector('[data-print-label]').textContent = busy && 'printing' in box.dataset ? (toPdf ? 'Saving…' : 'Printing…') : toPdf ? 'Save' : 'Print'
    }
    const chosen = document.querySelector('[data-print-sheets]')
    const none = document.querySelector('[data-print-none]')
    if (chosen && none) {
      chosen.hidden = !ranges
      none.hidden = !!ranges
    }

    // A new preview once the pages or the layout differ from the one drawn, a moment after typing.
    clearTimeout(timer)
    const wanted = `${typed.trim()}|${field(box, 'layout')}`
    if (ranges && !busy && wanted !== box.dataset.previewed) {
      timer = setTimeout(() => {
        const now = form()
        if (now === box && !('busy' in now.dataset)) now.requestSubmit(now.querySelector('[data-print-preview]'))
      }, custom ? 400 : 0)
    }
  }

  document.addEventListener('input', sync)
  document.addEventListener('change', (event) => {
    const target = event.target
    if (target.name === 'copies') target.value = String(Math.min(99, Math.max(1, Math.round(Number(target.value) || 1))))
    if (target.name === 'page-selection' && target.value === 'custom') form()?.querySelector('input[name=pages]')?.focus()
    sync()
  })

  // The kit's tooltip, for the Close button: below it after half a second, gone on leaving.
  let bubble = null
  let showing = 0
  const hide = () => {
    clearTimeout(showing)
    bubble?.remove()
    bubble = null
  }
  const show = (target) => {
    hide()
    bubble = document.createElement('div')
    bubble.className = 'sc-tooltip-host'
    bubble.setAttribute('role', 'tooltip')
    const inner = document.createElement('div')
    inner.className = 'sc-tooltip flex items-center gap-2 whitespace-nowrap rounded-md bg-surface px-2 py-1 text-xs text-text shadow-2'
    inner.textContent = target.dataset.tooltip
    bubble.append(inner)
    document.body.append(bubble)
    const anchor = target.getBoundingClientRect()
    const size = bubble.getBoundingClientRect()
    bubble.style.top = `${anchor.bottom + 6}px`
    bubble.style.left = `${Math.min(Math.max(4, anchor.left + anchor.width / 2 - size.width / 2), innerWidth - size.width - 4)}px`
  }
  document.addEventListener('pointerover', (event) => {
    const target = event.target.closest?.('[data-tooltip]')
    if (target && !target.contains(event.relatedTarget)) {
      clearTimeout(showing)
      showing = setTimeout(() => show(target), 500)
    }
  })
  document.addEventListener('pointerout', (event) => {
    const target = event.target.closest?.('[data-tooltip]')
    if (target && !target.contains(event.relatedTarget)) hide()
  })
  document.addEventListener('pointerdown', hide, true)

  window.__scPrint = { sync, hide }
})()
