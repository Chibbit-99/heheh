# Suggestions: refinements for scTerra

Only ideas that are still open. Built ones are taken out once they ship; CONTEXT.md and the git history say what each round built. Each one names where it lives so it can be picked up on its own, roughly in order of how much difference it would make day to day.

## Still open from earlier lists

62. **Hide the toolbar.** The address bar shows when the pointer reaches the top or with Ctrl L, giving the page the whole height (Zen's compact mode, Arc). Pairs with the hiding sidebar from 0.7.4. It was started in 0.9.3 and taken out again: the window's own buttons are drawn over its top right corner, so with the toolbar hidden they'd sit over the page. It needs those buttons moved first (into the sidebar, as Arc does, or shown only with the toolbar).
114. **Always show full addresses.** A setting to keep `https://` and `www.` in the address bar (Chrome's right-click option).
115. **Certificate details under the padlock.** Who issued the site's certificate and until when, as Chrome and Firefox show.
116. **Site storage under the padlock.** How much a site keeps (cookies, storage, cache) with a Clear button, as Chrome's "Cookies and site data".
119. **Terra Code session names.** A short name for each session written by the quick model after its first message, shown in the list. `/rename` and Rename in the lists are built (1.0.2); the quick model's names aren't.
120. **Terra Code side-by-side diffs.** A two-column view in Review for wide windows.
121. **Undo close as a toast.** A brief "Tab closed · Reopen" note after closing a tab with the mouse.

## After 1.0.2: still open

From the polish scan and features brainstormed after 1.0.2 (the rest were built in the round after it; see CONTEXT.md).

145. **Choices drawn the same way.** The teal borders on chosen options are gone (Passwords' setup, Settings' and VPN's chips), but VPN's "What it covers" still uses plain radios and the question card its own bordered rows. One way, as theme.html does lists: rows in one bordered box with hairlines, the chosen row `surface-active` with a teal dot.
146. **Card titles above or inside.** Settings, Briefs and Site blocker put a group's title and hint above its card; AI, VPN and Passwords put them inside as the card's first line. Above, as Settings does (theme.html's `.tk-sec` over `.tk-list`), everywhere.

Features:

151. **A terminal tab.** A real shell in the project folder, below the conversation or as a panel tab, with "Send what it printed to Terra Code". `!` covers one command at a time; this is for watching a dev server or poking around by hand. xterm.js with node-pty, which is a native module, so it needs a look at packaging on all three systems first (and the owner's say, as it adds a native dependency).
153. **Attach any text file from the desktop.** Files and tabs picked with @ (or from the Files tab) are chips above the box now; dragging a text file in from the desktop still only works for pictures. Allow text files up to a size cap, sent as the file's contents.
154. **A sessions board.** Every session across projects as cards in three columns, Working, Needs you and Done (theme.html's `.tk-cols`), each with its last line and how many files it changed, for running several at once (Claude Code's desktop app, Conductor). The states exist already (`waiting` and `running` in `CodeSessions.tsx`).
155. **"Needs you" outside the page.** When a session waits for an answer and you're in another tab, a dot on the toolbar's Assistant button and a line in the sc://assistant tab's hover card; clicking goes straight to the question. Today only the list inside the page and an optional desktop notification show it.
158. **Start from an issue.** "Work on an issue" on the empty screen lists the repository's open issues; picking one makes its text the task, names the branch from it, and has the pull request say "Fixes #12". The `@terra` comment trigger (42) does this from GitHub; this is the way in from the app.
159. **Open in Terra Code from GitHub.** On a github.com repository, issue or pull request, a button in the address bar opens it in Terra Code: cloned first if it isn't on this computer (37), with the issue as the task or the pull request in /review. Only a browser with a coding agent can offer this.
160. **Send a page's errors to Terra Code.** On a localhost tab, the page menu offers "Send errors to Terra Code": the console errors and failed requests go to the session working on that project, matched by its dev server's port. The preview tab already reads its own console; this works on whatever tab the person is looking at.
161. **Try a code block from the web.** Right-click a code block on any page (documentation, an answer, a gist) for "Try this in Terra Code": it opens the current project's session with the snippet and the page's address attached.
163. **Ctrl R in the box.** Search earlier messages across this project's sessions, as a terminal's reverse search does. The up arrow only steps back through this session.
165. **Pinned files.** Files sent with every message of a session (a spec, a schema), shown as chips under the box with what they cost in tokens, and counted by /context.
169. **Forget a site when its tabs close.** Per site, "Clear its cookies and data when I close its last tab", from the padlock and a list under Privacy (Firefox's exceptions, Cookie AutoDelete). Forget this site already does it once, by hand, and "Forget when scTerra closes" in Settings does it when the app closes.
170. **Send a tab to another device.** "Send to…" in the tab menu, through the sync folder: it opens on the other computer the next time it syncs (Firefox, Chrome). Sync is a folder, so this is one small encrypted file per device.
172. **Quieter permission requests.** A site asking for notifications as it loads gets a small crossed bell in the address bar instead of a popup, and sites that are often refused are quieted by themselves (Chrome's quiet notification prompts). The popup stays for requests that follow a click.
