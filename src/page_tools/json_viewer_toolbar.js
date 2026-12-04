(() => {
  "use strict";

  const controls = document.getElementById("json-controls");
  const tree = document.getElementById("json-tree");
  const raw = document.getElementById("json-raw");
  const treeButton = document.getElementById("json-show-tree");
  const rawButton = document.getElementById("json-show-raw");
  const expand = document.getElementById("json-expand");
  const collapse = document.getElementById("json-collapse");
  const copy = document.getElementById("json-copy");
  const original = document.getElementById("json-original");
  const rawText = document.getElementById("json-raw-text");

  function show(pretty) {
    tree.hidden = !pretty;
    raw.hidden = pretty;
    tree.open = pretty;
    raw.open = !pretty;
    treeButton.setAttribute("aria-pressed", String(pretty));
    rawButton.setAttribute("aria-pressed", String(!pretty));
    expand.disabled = collapse.disabled = !pretty;
  }

  treeButton.addEventListener("click", () => show(true));
  rawButton.addEventListener("click", () => show(false));
  expand.addEventListener("click", () => {
    for (const fold of tree.querySelectorAll("details")) fold.open = true;
  });
  collapse.addEventListener("click", () => {
    for (const fold of tree.querySelectorAll("details")) fold.open = false;
    const top = tree.querySelector("details");
    if (top) top.open = true;
  });
  let resetCopy;
  copy.addEventListener("click", async (event) => {
    if (!event.isTrusted) return;
    try {
      if (!navigator.clipboard || typeof navigator.clipboard.writeText !== "function") return;
      const text = original ? JSON.parse(original.content.textContent) : rawText.textContent;
      await navigator.clipboard.writeText(text);
      copy.textContent = "Copied";
      clearTimeout(resetCopy);
      resetCopy = setTimeout(() => {
        copy.textContent = "Copy";
      }, 1500);
    } catch {
      // A denied or unavailable clipboard leaves the button available for retry.
    }
  });

  show(true);
  document.body.classList.add("json-toolbar-ready");
  controls.hidden = false;
})();
