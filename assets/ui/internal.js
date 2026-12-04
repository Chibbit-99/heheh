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

  // A recording marker is transient. Never restore suppression after restart.
  if (location.host === 'settings' && location.hash.startsWith('#keyboard/record/')) history.replaceState(null, '', '#keyboard')
  let recording = null
  const endRecording = (cancel = false) => {
    if (!recording) return
    const input = recording
    recording = null
    if (cancel) {
      input.value = input.dataset.current
      input.closest('form').querySelector('[data-shortcut-save]').disabled = true
    }
    history.replaceState(null, '', '#keyboard')
    input.closest('form').querySelector('[data-shortcut-status]').textContent = cancel ? 'Canceled' : 'Choose Save to keep this key'
  }
  document.addEventListener('focusin', (event) => {
    const input = event.target.closest?.('[data-shortcut-record]')
    if (!input) return
    endRecording(true)
    recording = input
    history.replaceState(null, '', `#keyboard/record/${input.dataset.shortcutRecord}`)
    input.closest('form').querySelector('[data-shortcut-status]').textContent = 'Press a shortcut. Esc cancels.'
  })
  document.addEventListener('focusout', (event) => {
    if (event.target === recording) endRecording(true)
  })
  addEventListener('blur', () => endRecording(true))
  document.addEventListener('visibilitychange', () => { if (document.hidden) endRecording(true) })
  const shortcutKey = (event) => {
    if (['Control', 'Shift', 'Alt', 'Meta', 'AltGraph', 'CapsLock', 'OS'].includes(event.key)) return null
    if (/^[a-z]$/i.test(event.key)) return event.key.toUpperCase()
    if (/^F([1-9]|1[0-9]|2[0-4])$/.test(event.key)) return event.key
    const named = { ArrowLeft: 'Left', ArrowRight: 'Right', ArrowUp: 'Up', ArrowDown: 'Down', ' ': 'Space', '+': 'Plus', Esc: 'Escape', Del: 'Delete' }
    if (named[event.key]) return named[event.key]
    if (['Tab', 'Escape', 'Delete', 'Backspace', 'Home', 'End', 'PageUp', 'PageDown', 'Left', 'Right', 'Up', 'Down', 'Space', 'Enter', 'Insert', 'Plus'].includes(event.key)) return event.key
    if (/^(Digit|Numpad)[0-9]$/.test(event.code)) return event.code.slice(-1)
    if (!event.shiftKey && ['.', ',', '-', '=', '[', ']', '/', ';', "'", '`', '\\'].includes(event.key)) return event.key
    return { Period: '.', Comma: ',', Minus: '-', NumpadSubtract: '-', Equal: '=', BracketLeft: '[', BracketRight: ']', Slash: '/', Semicolon: ';', Quote: "'", Backquote: '`', Backslash: '\\', NumpadAdd: 'Plus' }[event.code] || (/^Key[A-Z]$/.test(event.code) ? event.code.slice(3) : null)
  }
  document.addEventListener('keydown', (event) => {
    if (!recording) return
    if (event.key === 'Escape') { event.preventDefault(); event.stopImmediatePropagation(); endRecording(true); return }
    if (event.key === 'Tab' && !event.ctrlKey && !event.altKey) return
    event.preventDefault()
    event.stopImmediatePropagation()
    const key = shortcutKey(event)
    if (!key) return
    const ctrl = navigator.platform.startsWith('Mac') ? event.metaKey || (event.ctrlKey && key === 'Tab') : event.ctrlKey
    const combo = [ctrl && 'Ctrl', event.altKey && 'Alt', event.shiftKey && 'Shift', key].filter(Boolean).join('+')
    const form = recording.closest('form')
    if (!ctrl && !event.altKey && !/^F[0-9]+$/.test(key) && combo !== 'Shift+Escape') {
      form.querySelector('[data-shortcut-status]').textContent = 'Use Ctrl, Alt or a function key.'; return
    }
    recording.value = combo
    form.querySelector('[data-shortcut-save]').disabled = false
    endRecording()
  }, true)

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

  // Menus, as the kit's: the button opens its panel, which takes focus so the arrow keys work at
  // once; a press elsewhere, Escape or picking a row closes it.
  const menuPanel = (menu) => menu.querySelector(':scope > div')
  const closeMenu = (menu, focus) => {
    const button = menu.querySelector(':scope > button')
    button.setAttribute('aria-expanded', 'false')
    menuPanel(menu).hidden = true
    if (focus) button.focus()
  }
  const openMenus = () => [...document.querySelectorAll('[data-menu]')].filter((menu) => !menuPanel(menu).hidden)
  document.addEventListener('mousedown', (event) => {
    for (const menu of openMenus()) if (!menu.contains(event.target)) closeMenu(menu)
  })
  document.addEventListener(
    'keydown',
    (event) => {
      const menu = event.target.closest?.('[data-menu]')
      if (!menu || menuPanel(menu).hidden) return
      if (event.key === 'Escape') {
        event.stopPropagation()
        event.preventDefault()
        closeMenu(menu, true)
        return
      }
      if (!['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(event.key)) return
      const rows = [...menu.querySelectorAll('[role^="menuitem"]:not([disabled])')]
      if (rows.length === 0) return
      event.preventDefault()
      const at = rows.indexOf(document.activeElement)
      const next = event.key === 'Home' ? 0 : event.key === 'End' ? rows.length - 1 : event.key === 'ArrowDown' ? (at + 1) % rows.length : at <= 0 ? rows.length - 1 : at - 1
      rows[next].focus()
    },
    true
  )

  document.addEventListener('click', (event) => {
    const trigger = event.target.closest?.('[data-menu] > button')
    if (trigger) {
      const menu = trigger.parentElement
      const open = menuPanel(menu).hidden
      for (const other of openMenus()) closeMenu(other)
      if (open) {
        trigger.setAttribute('aria-expanded', 'true')
        menuPanel(menu).hidden = false
        menu.querySelector('[role=menu]').focus({ preventScroll: true })
      }
      return
    }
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
      // Only a fold left the other way from how it's drawn is remembered.
      if (open !== fold.hasAttribute('data-open')) sessionStorage.setItem(foldKey(fold.dataset.toggle), '1')
      else sessionStorage.removeItem(foldKey(fold.dataset.toggle))
      return
    }
    const action = event.target.closest?.('[data-href]')
    if (action && !action.disabled) {
      event.preventDefault()
      // One at a time, saying what it's doing, as the original's Importing…
      if (action.dataset.busyLabel) {
        for (const other of document.querySelectorAll('[data-busy-label]')) other.disabled = true
        action.textContent = action.dataset.busyLabel
      }
      go(action.dataset.href)
      return
    }
    const group = event.target.closest?.('a[data-settings-group]')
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
    // A name box, as the original's NameField: leaving it keeps a new name, and an empty or
    // unchanged one goes back as it was.
    const name = event.target.closest?.('input[data-submit-on-blur]')
    if (name && !name.dataset.done) {
      name.dataset.done = '1'
      const value = name.value.trim()
      if (value && value !== name.defaultValue.trim()) {
        remember()
        name.form?.requestSubmit()
      } else if (name.dataset.escapeHref) go(name.dataset.escapeHref, true)
    }
  })
  // A setting typed in, as the original's Home page: leaving the box saves what changed, even
  // nothing, which puts the setting back.
  document.addEventListener('focusout', (event) => {
    const box = event.target.closest?.('input[data-save-on-blur]')
    if (!box || box.dataset.done || box.value.trim() === box.defaultValue.trim()) return
    box.dataset.done = '1'
    remember()
    box.form?.requestSubmit()
  })
  document.addEventListener('submit', (event) => {
    if (event.target.action?.includes('/change')) remember()
    for (const name of event.target.querySelectorAll?.('input[data-submit-on-blur], input[data-save-on-blur]') ?? []) name.dataset.done = '1'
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
      cancel.dataset.done = '1'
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
    submit.disabled = submit.hasAttribute('data-always-disabled') || empty || noDay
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
    const links = document.querySelectorAll('a[data-settings-group]')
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

  // Settings, as the original's SettingsPage: the page the address names, or, while searching or
  // with Changed only pressed, the matching rows from every page, each name leading to its page.
  const settings = document.querySelector('[data-settings]')
  const filterKey = 'sc-settings-filter'
  const filter = { query: '', changedOnly: false }
  const settingsPages = () => [...document.querySelectorAll('div[data-settings-group]')]
  const shownPage = () => {
    const id = decodeURIComponent(location.hash.slice(1)).toLowerCase().split('/')[0]
    const pages = settingsPages()
    return pages.find((page) => page.dataset.settingsGroup === id) ?? pages[0]
  }
  const flash = (element) => {
    element.classList.remove('sc-flash')
    void element.offsetWidth
    element.classList.add('sc-flash')
  }
  const drawSettings = () => {
    if (!settings) return
    const words = filter.query.toLowerCase().split(/\s+/).filter(Boolean)
    const filtering = words.length > 0 || filter.changedOnly
    document.documentElement.toggleAttribute('data-settings-searching', filtering)
    const shown = shownPage()
    for (const page of settingsPages()) {
      page.hidden = !filtering && page !== shown
      page.querySelector('[data-group-title]').hidden = !filtering
      const reset = page.querySelector('[data-group-reset]')
      if (reset) reset.hidden = filtering
    }
    let any = false
    for (const item of settings.querySelectorAll('[data-setting]')) {
      const row = item.hasAttribute('data-setting-label')
      item.hidden = !words.every((word) => item.dataset.words.includes(word)) || (row && filter.changedOnly && !item.hasAttribute('data-changed'))
      if (!item.hidden && !item.closest('[hidden]')) any = true
      if (row) {
        item.querySelector('[data-name]').hidden = filtering
        item.querySelector('[data-jump]').hidden = !filtering
      }
    }
    const title = settings.querySelector('[data-page-title]')
    const description = settings.querySelector('[data-page-description]')
    title.hidden = filtering
    title.textContent = shown.dataset.title
    description.textContent = !filtering ? shown.dataset.description : filter.changedOnly && words.length === 0 ? 'Every setting you’ve changed, from all the pages.' : 'Matches from every page.'
    const nothing = settings.querySelector('[data-nothing-found]')
    nothing.hidden = !filtering || any
    nothing.textContent = words.length > 0 ? `No ${filter.changedOnly ? 'changed ' : ''}settings match “${filter.query.trim()}”.` : 'Everything is as scTerra comes. Settings you change show up here, each with a button to put it back.'
    const changed = settings.querySelector('[data-changed-only]')
    changed.setAttribute('aria-pressed', String(filter.changedOnly))
    changed.className = filter.changedOnly ? changed.dataset.onClass : changed.dataset.offClass
    const box = settings.querySelector('[data-settings-search]')
    if (box.value !== filter.query) box.value = filter.query
    settings.querySelector('[data-clear-search]').hidden = !filter.query
    settings.querySelector('[data-settings-pick]').value = shown.dataset.settingsGroup
    sessionStorage.setItem(filterKey, JSON.stringify(filter))
    markGroup()
  }
  const setFilter = (query, changedOnly) => {
    filter.query = query
    filter.changedOnly = changedOnly
    drawSettings()
  }
  // #privacy/clear-data and the like: the page opens at that part, which flashes.
  const showPart = () => {
    const part = decodeURIComponent(location.hash.slice(1)).split('/')[1]
    const target = part && document.getElementById(part)
    if (!target) return
    target.scrollIntoView({ block: 'start' })
    flash(target)
  }
  if (settings) {
    addEventListener('hashchange', () => {
      setFilter('', false)
      showPart()
    })
    settings.addEventListener('input', (event) => {
      if (event.target.matches('[data-settings-search]')) setFilter(event.target.value, filter.changedOnly)
    })
    settings.addEventListener('change', (event) => {
      if (event.target.matches('[data-settings-pick]')) {
        history.replaceState(null, '', `#${event.target.value}`)
        dispatchEvent(new HashChangeEvent('hashchange'))
      }
      // Cleared. goes once anything in the panel changes.
      if (event.target.closest('[data-clear-data]')) event.target.form?.querySelector('[role=status]')?.remove()
    })
    settings.addEventListener('click', (event) => {
      if (event.target.closest('[data-clear-search]')) {
        setFilter('', filter.changedOnly)
        settings.querySelector('[data-settings-search]').focus()
      } else if (event.target.closest('[data-changed-only]')) {
        setFilter(filter.query, !filter.changedOnly)
      } else if (event.target.closest('[data-jump]')) {
        // Leave the search, open the setting's page, and show where it is.
        const row = event.target.closest('[data-setting]')
        setFilter('', false)
        history.replaceState(null, '', `#${row.closest('div[data-settings-group]').dataset.settingsGroup}`)
        drawSettings()
        row.scrollIntoView({ block: 'center' })
        flash(row)
        const control = row.querySelector('[role="switch"], select, input, textarea') ?? row.querySelector('a:not([aria-label^="Reset"]), button:not([data-jump])')
        control?.focus({ preventScroll: true })
      }
    })
    document.addEventListener('keydown', (event) => {
      const box = settings.querySelector('[data-settings-search]')
      if (event.target === box && event.key === 'Escape' && filter.query) {
        event.preventDefault()
        setFilter('', filter.changedOnly)
        return
      }
      // "/" jumps to the search, as on many sites, unless something is being typed already.
      const typing = event.target instanceof HTMLElement && (event.target.isContentEditable || /^(INPUT|TEXTAREA|SELECT)$/.test(event.target.tagName))
      if (event.key === '/' && !typing && !event.ctrlKey && !event.metaKey && !event.altKey) {
        event.preventDefault()
        box.focus()
      }
    })
  }

  const restore = () => {
    markGroup()
    if (settings) {
      // Back from a change made on the page: the same search, as the original never left it.
      const back = sessionStorage.getItem(scrollKey()) !== null
      const saved = back ? JSON.parse(sessionStorage.getItem(filterKey) ?? 'null') : null
      setFilter(saved?.query ?? '', saved?.changedOnly ?? false)
      if (!back) requestAnimationFrame(showPart)
    }
    for (const form of document.forms) syncSubmit(form)
    for (const fold of document.querySelectorAll('[data-toggle]')) {
      if (sessionStorage.getItem(foldKey(fold.dataset.toggle))) {
        const open = !fold.hasAttribute('data-open')
        fold.setAttribute('aria-expanded', String(open))
        label(fold, open)
        const panel = document.getElementById(fold.dataset.toggle)
        if (panel) panel.hidden = !open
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
    // A page whose content changes in the background looks again when its tab comes back into
    // view, as the original pages listening for visibilitychange.
    if (document.querySelector('[data-refresh-on-show]')) {
      document.addEventListener('visibilitychange', () => {
        const busy = document.activeElement?.matches?.('input, textarea, select') || document.querySelector('[data-asking]')
        if (!busy && document.visibilityState === 'visible') go(location.href, true)
      })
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
