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
