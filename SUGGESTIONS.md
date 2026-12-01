# Suggestions: refinements for scTerra

Only ideas that are still open. Built ones are taken out once they ship; CONTEXT.md and the git history say what each round built. Each one names where it lives so it can be picked up on its own, roughly in order of how much difference it would make day to day.

## Convenience: more from what's already there (brainstormed for 1.0.3)

Built from this list in 1.0.3: open a download when it's done, drag a finished download out of the panel, a note with Open when one finishes, clear finished downloads from the panel, archive chats, and drop files on a project. Still open:

173. **Artifacts you can use in place.** Copy a report's text or a file's contents, or save it, from its card in Artifacts, without opening the chat (`ArtifactsView.tsx`, a new `artifacts:content`).
174. **Run a project's scripts.** The terminal lists `package.json` scripts (and a Makefile's targets) to start with one click, each in its own terminal tab, with "Send what it printed" per tab (`TerminalDrawer.tsx`).
175. **Always open files like this.** In the downloads panel, a finished PDF or image can be set to open by itself next time, per kind of file, as Firefox offers (`DownloadsPanel.tsx`, a setting by extension).
176. **Try a failed download again.** An interrupted download gets Try again in the panel and on the Downloads page, resuming where Chromium can (`downloads.ts` keeps the URL; `session.downloadURL`).
177. **The command palette knows the new switches.** Ctrl K finds Hide the toolbar, Open the downloads panel, Send this tab to a device and Open a terminal (`packages/shared` palette commands).
178. **Drag tabs into and out of groups.** Dropping a side tab on a group's name adds it; dragging a group's name moves the whole group (`VerticalTabs.tsx`, `TabGroupHeader.tsx`).
179. **A project's own model and style.** A project can pick the model and reply style its chats use, so a study project can be patient and a work one terse (`ProjectsView.tsx`, `projectPrompt`).
180. **Move chats by dragging.** Drop a chat from the sidebar onto Projects or a project's page to move it there; Shift-click to pick several to archive or delete together (`ChatSidebar.tsx`).
181. **Open a day again.** In History, a day's heading offers Open all, and a folded site's row opens all its pages from that day (`HistoryPage.tsx`).
182. **The side panel remembers per site.** Pin a chat to a site, so opening the assistant there brings that chat back (`AssistantPanel.tsx`, chat flags).
183. **Real icons on new tab shortcuts.** Once a site has been visited, its shortcut uses the icon already saved for it, still without contacting anyone when the new tab opens (`NewTabPage.tsx`, `siteIcons.ts`).
184. **Bookmarks by keyboard.** Arrow keys move through the bookmarks page, Enter opens, F2 renames and Delete removes (`BookmarksPage.tsx`).
185. **The toolbar hides itself in more places.** Per workspace, or always while a video plays full width, as an option of Hide the toolbar (`App.tsx` `HidingToolbar`).

Everything from the earlier lists has been built: 62 (hide the toolbar) and 151 (a terminal) were the last, in 1.0.3.

## Refinements of what's already built (brainstormed 1 December 2026)

All sixteen (186 to 201) were built in 1.0.4; CONTEXT.md says how.

## New ideas (brainstormed 1 December 2026)

203 (tabs opened from a page sitting under it) was taken out: the tab tree (`tabTree`) already does it.

202. **A note on a tab.** One line of your own on any tab ("reply by Friday"), shown in its hover card and found by tab search, kept through sleep, archive and restart (`Tab.tsx`'s hover card, `TabManager` snapshot).
204. **Group tabs by site, without AI.** "Group by site" in the tab menu puts every site with three or more tabs into a group named after it, all on this computer, next to the AI's Organise tabs into groups (`menus.ts`, `tabs.setGroup`).
205. **Ask about a group.** "Ask about these tabs" in a group's menu opens the side assistant with the group's tabs already attached as chips (`tabs:group-menu`, `AssistantPanel.tsx`).
206. **Let a site keep its own shortcuts.** In the padlock: "Let this site use its own keys", so Ctrl K in Slack or GitHub reaches the page instead of scTerra's palette; Ctrl T, Ctrl W and Ctrl L always stay scTerra's (`shortcuts.ts`, `before-input-event`, a per-site setting).
207. **A volume for each tab.** Now playing gets a slider per tab, set on the page's players the way its own controls would and kept for the site (`media.ts`, `NowPlaying.tsx`).
208. **Copy a session's changes as a patch.** Review's ⋯ copies or saves the changes as a `git diff` patch, to paste into a chat or apply elsewhere (`coder:export` with a `patch` format, `CodeWorkspace.tsx`).
209. **Terra Code on a schedule.** Like Briefs, but for a project: "every morning, run the tests and tell me what broke", starting a session that waits under Needs you with its findings and never changes files without asking (`briefs.ts`'s scheduler, `SessionsBoard.tsx`).
210. **The reading list keeps a copy.** Saving to the reading list also keeps a readable copy, so it opens on a train or after the page changes, with "Open the live page" at the top (`readingList.ts`, `savePage.ts`, `ReadingPage.tsx`).
