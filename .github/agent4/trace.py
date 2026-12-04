"""Adds TRACE lines to stderr for the sidebar's right-click path (scratch build only)."""
import re
now = "std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)"

def patch(path, old, new):
    s = open(path).read()
    assert s.count(old) == 1, (path, old)
    open(path, "w").write(s.replace(old, new))

patch("src/desktop/tab_utility_actions.rs",
      "            let Some(model) = model else { return };\n            model.clear();\n",
      "            eprintln!(\"TRACE {} ctxmenu link={:?}\", " + now + ", params.as_deref().map(|p| CefString::from(&p.link_url()).to_string()));\n"
      "            let Some(model) = model else { return };\n            model.clear();\n")
patch("src/desktop/mod.rs",
      "        Command::EditWorkspace(target) => {\n",
      "        Command::EditWorkspace(target) => {\n            eprintln!(\"TRACE {} edit open={} chrome={}\", " + now + ", target.is_some(), active_chrome(&window).is_some());\n")
patch("src/desktop/vertical_tabs.rs",
      "        fn on_load_end(&self, browser: Option<&mut Browser>, frame: Option<&mut Frame>, _status: i32) {\n",
      "        fn on_load_end(&self, browser: Option<&mut Browser>, frame: Option<&mut Frame>, _status: i32) {\n            eprintln!(\"TRACE {} sidebar load_end main={:?} state={}\", " + now + ", frame.as_ref().map(|f| f.is_main()), state(self.window).is_some());\n")
patch("src/desktop/vertical_tabs.rs",
      "            let Some(message) = message.map(CefString::to_string) else { return 0 };\n",
      "            let Some(message) = message.map(CefString::to_string) else { return 0 };\n            if let Some(rest) = message.strip_prefix(\"TRACE \") {\n                eprintln!(\"TRACE {} js {rest}\", " + now + ");\n            }\n")
patch("src/desktop/vertical_tabs.rs",
      "    const send = (route) => console.info('sc-sidebar:' + route);\n",
      "    const send = (route) => console.info('sc-sidebar:' + route);\n"
      "    console.info('TRACE listeners installed body=' + document.body.innerHTML.length);\n"
      "    addEventListener('pointerdown', (e) => console.info('TRACE pointerdown button=' + e.button + ' link=' + (e.target.closest && e.target.closest('a') ? e.target.closest('a').href : '-')), true);\n"
      "    addEventListener('contextmenu', (e) => console.info('TRACE contextmenu link=' + (e.target.closest && e.target.closest('a') ? e.target.closest('a').href : '-')), true);\n")
patch("src/desktop/vertical_tabs.rs",
      "      document.body.innerHTML = html;\n",
      "      console.info('TRACE apply ' + html.length);\n      document.body.innerHTML = html;\n")
print("trace patched")
