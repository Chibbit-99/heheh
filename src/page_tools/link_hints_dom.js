(() => {
  "use strict";

  const SELECTOR = [
    "a[href]", "area[href]", "button", "input:not([type=hidden])", "select", "textarea",
    "summary", "label[for]", "[role=button]", "[role=link]", "[role=tab]",
    "[role=menuitem]", "[role=checkbox]", "[role=radio]", "[role=switch]", "[role=option]",
    "[role=treeitem]", "[onclick]", '[contenteditable=""]', "[contenteditable=true]",
    '[tabindex]:not([tabindex="-1"])',
  ].join(",");
  const MAX_HINTS = 600;
  const MAX_SHADOW_DEPTH = 3;
  // Unlike querySelectorAll("*"), the walker does not retain an unbounded snapshot.
  // Extremely large documents may reach this total scan budget before all subtrees.
  const MAX_SCANNED_ELEMENTS = 20000;
  const width = window.innerWidth;
  const height = window.innerHeight;
  if (!Number.isFinite(width) || !Number.isFinite(height) || width < 1 || height < 1) {
    return [];
  }
  const inViewport = (value, extent) => Math.min(extent - 1, Math.max(0, value));
  const positions = [];
  let scanned = 0;

  function consider(element, root) {
    if (!element.matches(SELECTOR) || element.disabled || element.getAttribute("aria-hidden") === "true") {
      return;
    }
    const box = element.getClientRects()[0];
    if (!box || ![box.width, box.height, box.left, box.right, box.top, box.bottom].every(Number.isFinite) ||
        box.width < 2 || box.height < 2 || box.bottom < 0 || box.right < 0 ||
        box.top > height || box.left > width) {
      return;
    }
    const style = window.getComputedStyle(element);
    if (style.visibility === "hidden" || style.display === "none" || Number(style.opacity) === 0) {
      return;
    }
    const x = inViewport(box.left + Math.min(box.width / 2, 12), width);
    const y = inViewport(box.top + box.height / 2, height);
    const hitRoot = typeof root.elementFromPoint === "function" ? root : document;
    const hit = hitRoot.elementFromPoint(x, y);
    if (hit && hit !== element && !element.contains(hit) && !hit.contains(element)) {
      return;
    }
    positions.push({ left: inViewport(box.left, width), top: inViewport(box.top, height) });
  }

  function collect(root, depth) {
    const shadows = [];
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_ELEMENT);
    while (positions.length < MAX_HINTS && scanned < MAX_SCANNED_ELEMENTS) {
      const element = walker.nextNode();
      if (!element) break;
      scanned += 1;
      consider(element, root);
      if (depth < MAX_SHADOW_DEPTH && element.shadowRoot) {
        shadows.push(element.shadowRoot);
      }
    }
    // Match the original: inspect this root first, then open shadow roots in host order.
    for (const shadow of shadows) {
      if (positions.length === MAX_HINTS || scanned === MAX_SCANNED_ELEMENTS) break;
      collect(shadow, depth + 1);
    }
  }

  collect(document, 0);
  return positions;
})();
