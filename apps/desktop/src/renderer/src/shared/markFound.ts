/** The name of the CSS highlight words found by a search are marked with (`::highlight(sc-found)`). */
const HIGHLIGHT = 'sc-found'
const SHOWN_MS = 4000

/**
 * Scrolls to the first of `items` holding every one of `words` and marks those words for a few
 * seconds, without touching the page's elements (the CSS Custom Highlight API). False if none holds them.
 */
export function markFound(items: Iterable<Element>, words: string[]): boolean {
  const wanted = words.map((word) => word.toLowerCase()).filter(Boolean)
  if (wanted.length === 0) return false
  const found = [...items].find((item) => {
    const text = (item.textContent ?? '').toLowerCase()
    return wanted.every((word) => text.includes(word))
  })
  if (!found) return false
  found.scrollIntoView({ block: 'center' })
  if (typeof Highlight === 'undefined' || !CSS.highlights) return true
  const ranges: Range[] = []
  const walker = document.createTreeWalker(found, NodeFilter.SHOW_TEXT)
  for (let node = walker.nextNode(); node; node = walker.nextNode()) {
    const text = (node.textContent ?? '').toLowerCase()
    for (const word of wanted) {
      for (let at = text.indexOf(word); at !== -1 && ranges.length < 200; at = text.indexOf(word, at + word.length)) {
        const range = new Range()
        range.setStart(node, at)
        range.setEnd(node, at + word.length)
        ranges.push(range)
      }
    }
  }
  CSS.highlights.set(HIGHLIGHT, new Highlight(...ranges))
  setTimeout(() => CSS.highlights.delete(HIGHLIGHT), SHOWN_MS)
  return true
}
