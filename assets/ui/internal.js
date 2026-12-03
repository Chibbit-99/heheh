// The one script the browser's own sc:// pages run, allowed by its hash. The pages are drawn in Rust;
// this adds what the original's React components did in the page: tooltips, two-press confirm
// buttons, search as you type, folding rows, and keeping the scroll position across an action.
;(() => {
  const main = () => document.querySelector('main')
  const scrollKey = () => `sc-scroll:${location.host}${location.pathname}`
  const foldKey = (id) => `sc-open:${location.host}${location.pathname}:${id}`
  const remember = () => {
    const scroller = main()
    if (scroller) sessionStorage.setItem(scrollKey(), String(scroller.scrollTop))
  }
  const go = (href, replace) => {
    remember()
    if (replace) location.replace(href)
    else location.href = href
  }

  // Tooltips, as the kit's Radix ones: below the button after half a second, at once when moving
  // straight on from another, gone on leaving, pressing or blurring.
  const SHOW_DELAY_MS = 500
  const SKIP_DELAY_MS = 300
  let bubble = null
  let timer = 0
  let lastHiddenAt = 0
  let shownFor = null
  const hide = () => {
    clearTimeout(timer)
    if (bubble) {
      bubble.remove()
      bubble = null
      lastHiddenAt = Date.now()
    }
    shownFor = null
  }
  const show = (target) => {
    hide()
    shownFor = target
    bubble = document.createElement('div')
    bubble.className = 'sc-tooltip-host'
    bubble.setAttribute('role', 'tooltip')
    const inner = document.createElement('div')
    inner.className = 'sc-tooltip flex items-center gap-2 whitespace-nowrap rounded-md bg-surface px-2 py-1 text-xs text-text shadow-2'
    inner.append(target.dataset.tooltip)
    if (target.dataset.shortcut) {
      const kbd = document.createElement('kbd')
      kbd.className = 'font-sans text-2xs text-text-faint'
      kbd.textContent = target.dataset.shortcut
      inner.append(kbd)
    }
    bubble.append(inner)
    document.body.append(bubble)
    const anchor = target.getBoundingClientRect()
    const box = bubble.getBoundingClientRect()
    const below = anchor.bottom + 6 + box.height <= innerHeight
    const top = below ? anchor.bottom + 6 : anchor.top - 6 - box.height
    const left = Math.min(Math.max(4, anchor.left + anchor.width / 2 - box.width / 2), innerWidth - box.width - 4)
    bubble.style.top = `${top}px`
    bubble.style.left = `${left}px`
  }
  const schedule = (target) => {
    clearTimeout(timer)
    if (Date.now() - lastHiddenAt < SKIP_DELAY_MS) show(target)
    else timer = setTimeout(() => show(target), SHOW_DELAY_MS)
  }
  document.addEventListener('pointerover', (event) => {
    const target = event.target.closest?.('[data-tooltip]')
    if (target && target !== shownFor && !target.contains(event.relatedTarget)) schedule(target)
  })
  document.addEventListener('pointerout', (event) => {
    const target = event.target.closest?.('[data-tooltip]')
    if (target && !target.contains(event.relatedTarget)) hide()
  })
  document.addEventListener('pointerdown', hide, true)
  document.addEventListener('focusin', (event) => {
    const target = event.target.closest?.('[data-tooltip]')
    if (target && target.matches(':focus-visible')) schedule(target)
  })
  document.addEventListener('focusout', hide)
  addEventListener('scroll', hide, true)

  // Two-press confirm buttons: the first press asks, the second acts. Forgotten after four seconds.
  const CONFIRM_MS = 4000
  // A folding button may say what it does open and shut, as "Summary" and "Hide summary".
  const label = (fold, open) => {
    if (!fold.dataset.openLabel) return
    fold.dataset.closedLabel ??= fold.textContent
    fold.textContent = open ? fold.dataset.openLabel : fold.dataset.closedLabel
  }
  const reset = (button) => {
    if (!button.dataset.asking) return
    clearTimeout(Number(button.dataset.asking))
    delete button.dataset.asking
    button.textContent = button.dataset.label
    button.classList.remove('text-danger')
  }

  document.addEventListener('click', (event) => {
    const confirm = event.target.closest?.('[data-confirm]')
    if (confirm) {
      event.preventDefault()
      if (confirm.dataset.asking) {
        reset(confirm)
        go(confirm.dataset.href)
        return
      }
      confirm.dataset.label = confirm.textContent
      confirm.textContent = confirm.dataset.confirm
      confirm.classList.add('text-danger')
      confirm.dataset.asking = String(setTimeout(() => reset(confirm), CONFIRM_MS))
      return
    }
    const fold = event.target.closest?.('[data-toggle]')
    if (fold) {
      const panel = document.getElementById(fold.dataset.toggle)
      const open = fold.getAttribute('aria-expanded') !== 'true'
      fold.setAttribute('aria-expanded', String(open))
      label(fold, open)
      if (panel) panel.hidden = !open
      if (open) sessionStorage.setItem(foldKey(fold.dataset.toggle), '1')
      else sessionStorage.removeItem(foldKey(fold.dataset.toggle))
      return
    }
    const action = event.target.closest?.('[data-href]')
    if (action && !action.disabled) {
      event.preventDefault()
      go(action.dataset.href)
      return
    }
    const group = event.target.closest?.('[data-settings-group]')
    if (group) {
      event.preventDefault()
      history.replaceState(null, '', `#${group.dataset.settingsGroup}`)
      dispatchEvent(new HashChangeEvent('hashchange'))
      main()?.scrollTo({ top: 0 })
      return
    }
    const link = event.target.closest?.('a[href]')
    if (link && link.pathname === '/change') remember()
  })
  document.addEventListener('focusout', (event) => {
    if (event.target.matches?.('[data-confirm]')) reset(event.target)
  })
  document.addEventListener('submit', (event) => {
    if (event.target.action?.includes('/change')) remember()
  })
  document.addEventListener('change', (event) => {
    if (event.target.matches?.('[data-submit-on-change]')) {
      remember()
      event.target.form?.requestSubmit()
    }
  })
  document.addEventListener('keydown', (event) => {
    if (event.key !== 'Escape') return
    const cancel = event.target.closest?.('[data-escape-href]')
    if (cancel) {
      event.preventDefault()
      go(cancel.dataset.escapeHref, true)
    }
  })

  // A form's submit button waits for what it needs, as the original's disabled Save and Rename:
  // text in its required boxes, and a day ticked where it asks for days.
  const syncSubmit = (form) => {
    const submit = form.querySelector('button[type=submit]')
    if (!submit) return
    const empty = [...form.querySelectorAll('input[required]:not([type=hidden]):not([type=checkbox])')].some((box) => !box.value.trim())
    const days = form.querySelectorAll('[role=group] input[type=checkbox]')
    const noDay = days.length > 0 && ![...days].some((day) => day.checked)
    submit.disabled = empty || noDay
  }
  const syncFrom = (event) => {
    const form = event.target.closest?.('form')
    if (form) syncSubmit(form)
  }
  document.addEventListener('input', syncFrom)
  document.addEventListener('change', syncFrom)

  // Search as you type: the page is drawn again for the new words, keeping the caret in the box.
  let searchTimer = 0
  document.addEventListener('input', (event) => {
    const box = event.target
    if (!box.matches?.('input[data-search]')) return
    clearTimeout(searchTimer)
    searchTimer = setTimeout(() => {
      const target = new URL(box.dataset.search)
      if (box.value) target.searchParams.set(box.name || 'q', box.value)
      sessionStorage.setItem('sc-search-focus', location.host)
      location.replace(target.href)
    }, 150)
  })

  // Settings' pages, listed in the sidebar under Settings: the one in the address is marked.
  const markGroup = () => {
    const links = document.querySelectorAll('[data-settings-group]')
    if (links.length === 0) return
    const searching = document.documentElement.hasAttribute('data-settings-searching')
    const id = decodeURIComponent(location.hash.slice(1)).toLowerCase().split('/')[0]
    const known = [...links].some((link) => link.dataset.settingsGroup === id)
    const current = searching ? null : known ? id : links[0].dataset.settingsGroup
    for (const link of links) {
      const on = link.dataset.settingsGroup === current
      if (on) link.setAttribute('aria-current', 'page')
      else link.removeAttribute('aria-current')
      link.className = on ? link.dataset.onClass : link.dataset.offClass
    }
  }
  addEventListener('hashchange', markGroup)

  const restore = () => {
    markGroup()
    for (const form of document.forms) syncSubmit(form)
    for (const fold of document.querySelectorAll('[data-toggle]')) {
      if (sessionStorage.getItem(foldKey(fold.dataset.toggle))) {
        fold.setAttribute('aria-expanded', 'true')
        label(fold, true)
        const panel = document.getElementById(fold.dataset.toggle)
        if (panel) panel.hidden = false
      }
    }
    const saved = sessionStorage.getItem(scrollKey())
    if (saved !== null) {
      sessionStorage.removeItem(scrollKey())
      const scroller = main()
      if (scroller) scroller.scrollTop = Number(saved)
    }
    const search = document.querySelector('input[data-search]')
    if (search && sessionStorage.getItem('sc-search-focus') === location.host) {
      sessionStorage.removeItem('sc-search-focus')
      search.focus()
      search.setSelectionRange(search.value.length, search.value.length)
    }
    // A page with something still changing draws itself again, as the original polled, unless
    // something is being typed or chosen on it.
    const poll = document.querySelector('[data-poll]')
    if (poll) {
      setInterval(() => {
        const busy = document.activeElement?.matches?.('input, textarea, select') || document.querySelector('[data-asking]')
        if (!busy && document.visibilityState === 'visible') go(location.href, true)
      }, Number(poll.dataset.poll))
    }
    const first = document.querySelector('[data-autofocus]')
    if (first) {
      first.focus()
      if (first.select && first.dataset.autofocus === 'select') first.select()
    }
  }
  if (document.readyState === 'loading') document.addEventListener('DOMContentLoaded', restore)
  else restore()
})()
