import { Bookmark as BookmarkIcon, ChevronRight, Ellipsis, FileDown, FileUp, Folder, FolderInput, FolderPlus, Globe, Pencil, Search, Sparkles, Trash2, X } from 'lucide-react'
import { useCallback, useEffect, useState, type ReactNode } from 'react'
import { Button, cx, IconButton, Input, Menu, MenuItem, MenuLabel, MenuSeparator } from '@scbrowser/ui'
import { duplicateBookmarks, folderTree, type Bookmark, type BookmarkGroup, type LinkCheck } from '@scbrowser/shared'
import { api } from '../api'
import { EmptyState, NoMatches } from '../EmptyState'
import { ConfirmButton } from '../ConfirmButton'

/** An address without the parts everyone knows: the scheme, "www." and a lone trailing slash. */
const shortAddress = (url: string) => url.replace(/^https?:\/\/(www\.)?/i, '').replace(/\/$/, '')

/** Rows in one box with hairlines between them, as theme.html draws lists. No clipping, so a row's menu can hang below the box. */
const LIST = 'flex flex-col divide-y divide-border rounded-lg border border-border bg-surface'
const ROW = 'group relative flex min-h-11 items-center gap-3 px-3 first:rounded-t-[inherit] last:rounded-b-[inherit] hover:bg-surface-hover focus-within:bg-surface-hover'
/** Shown on the row under the pointer or keyboard, and while its menu is open. */
const ON_HOVER = 'opacity-0 group-hover:opacity-100 group-focus-within:opacity-100 has-[[aria-expanded=true]]:opacity-100'

function BookmarkRow({ bookmark, groups, path, reload }: { bookmark: Bookmark; groups: BookmarkGroup[]; /** Its folder, shown in search results where folders aren't. */ path?: string; reload: () => void }) {
  const [editing, setEditing] = useState(false)
  const [title, setTitle] = useState('')
  const [url, setUrl] = useState('')
  const [problem, setProblem] = useState(false)
  const name = bookmark.title || bookmark.url

  if (editing) {
    const save = () =>
      void api()
        .invoke('bookmarks:edit', bookmark.id, title, url)
        .then(() => {
          setEditing(false)
          reload()
        })
        .catch(() => setProblem(true))
    return (
      <li className="flex flex-wrap items-center gap-2 bg-surface-hover px-3 py-2 first:rounded-t-[inherit] last:rounded-b-[inherit]">
        <form
          className="contents"
          onSubmit={(e) => {
            e.preventDefault()
            save()
          }}
        >
          <Input autoFocus aria-label="Bookmark name" className="h-8 min-w-40 flex-1" value={title} onChange={(e) => setTitle(e.target.value)} />
          <Input aria-label="Bookmark address" className="h-8 min-w-40 flex-1" value={url} onChange={(e) => setUrl(e.target.value)} />
          <Button size="sm" type="submit" variant="primary">
            Save
          </Button>
          <Button size="sm" variant="ghost" onClick={() => setEditing(false)}>
            Cancel
          </Button>
        </form>
        {problem && (
          <span role="alert" className="w-full text-xs text-danger">
            Check the address
          </span>
        )}
      </li>
    )
  }

  return (
    <li className={ROW}>
      {bookmark.icon ? <img src={bookmark.icon} alt="" className="size-4 shrink-0 rounded-sm object-contain" /> : <Globe aria-hidden size={15} strokeWidth={1.5} className="shrink-0 text-text-faint" />}
      <span className="flex min-w-0 flex-1 flex-col py-1.5 leading-tight">
        {/* The whole row opens it: the link stretches over it, under the buttons. */}
        <a href={bookmark.url} className="truncate text-sm after:absolute after:inset-0 after:content-['']">
          {name}
        </a>
        <span title={bookmark.url} className="truncate text-2xs text-text-faint">
          {shortAddress(bookmark.url)}
          {path && <span> · {path}</span>}
        </span>
      </span>
      {/* Positioned, so it sits over the link stretched across the row. */}
      <div className={cx('relative flex shrink-0 items-center gap-0.5', ON_HOVER)}>
        <IconButton
          size="sm"
          label="Edit"
          onClick={() => {
            setTitle(bookmark.title)
            setUrl(bookmark.url)
            setProblem(false)
            setEditing(true)
          }}
        >
          <Pencil size={12} strokeWidth={1.75} />
        </IconButton>
        {groups.length > 0 && (
          <Menu
            label={`Move ${name} to a folder`}
            align="end"
            width="w-60"
            trigger={(props) => (
              <IconButton size="sm" label={`Folder for ${name}`} {...props}>
                <FolderInput size={13} strokeWidth={1.75} />
              </IconButton>
            )}
          >
            {(close) => (
              <>
                <MenuLabel>Move to</MenuLabel>
                <MenuItem
                  label="No folder"
                  checked={bookmark.groupId === null}
                  onClick={() => {
                    close()
                    void api().invoke('bookmarks:set-group', bookmark.id, null).then(reload)
                  }}
                />
                {folderTree(groups).map(({ group, path: folderPath }) => (
                  <MenuItem
                    key={group.id}
                    label={folderPath}
                    checked={bookmark.groupId === group.id}
                    onClick={() => {
                      close()
                      void api().invoke('bookmarks:set-group', bookmark.id, group.id).then(reload)
                    }}
                  />
                ))}
              </>
            )}
          </Menu>
        )}
        <IconButton size="sm" label="Delete bookmark" onClick={() => void api().invoke('bookmarks:remove', bookmark.id).then(reload)}>
          <X size={13} strokeWidth={1.75} />
        </IconButton>
      </div>
    </li>
  )
}

/** Where a folder can move to: anywhere but inside itself. */
const folderTargets = (group: BookmarkGroup, groups: BookmarkGroup[]) => {
  const tree = folderTree(groups)
  const self = tree.find((entry) => entry.group.id === group.id)!
  return tree.filter(({ path }) => path !== self.path && !path.startsWith(`${self.path} / `))
}

/** Everything in a folder, however deep. */
const countIn = (group: BookmarkGroup, groups: BookmarkGroup[], bookmarks: Bookmark[]): number =>
  bookmarks.filter((bookmark) => bookmark.groupId === group.id).length + groups.filter((child) => child.parentId === group.id).reduce((sum, child) => sum + countIn(child, groups, bookmarks), 0)

function NameField({ value, label, onDone }: { value: string; label: string; onDone: (name: string | null) => void }) {
  return (
    <input
      autoFocus
      aria-label={label}
      defaultValue={value}
      maxLength={80}
      onFocus={(e) => e.currentTarget.select()}
      onBlur={(e) => onDone(e.currentTarget.value.trim() || null)}
      onKeyDown={(e) => {
        if (e.key === 'Enter') e.currentTarget.blur()
        if (e.key === 'Escape') {
          e.currentTarget.value = ''
          e.currentTarget.blur()
        }
      }}
      className="h-7 min-w-0 flex-1 rounded-md border border-border-strong bg-field px-2 text-sm font-medium outline-none focus:border-focus-ring"
    />
  )
}

/** A folder's name over its box: click to fold it, and a menu for the rest. */
function FolderHeading({ group, groups, count, folded, onFold, onAddInside, reload }: { group: BookmarkGroup; groups: BookmarkGroup[]; count: number; folded: boolean; onFold: () => void; onAddInside: () => void; reload: () => void }) {
  const [renaming, setRenaming] = useState(false)
  return (
    <div className="group flex h-8 items-center gap-1">
      {renaming ? (
        <NameField
          value={group.name}
          label={`Name of folder ${group.name}`}
          onDone={(name) => {
            setRenaming(false)
            if (name && name !== group.name) void api().invoke('bookmarks:rename-group', group.id, name).then(reload)
          }}
        />
      ) : (
        <button type="button" aria-expanded={!folded} onClick={onFold} onDoubleClick={() => setRenaming(true)} className="-ml-1 flex h-7 min-w-0 items-center gap-1.5 rounded-md px-1 text-sm font-medium transition-colors hover:bg-surface-hover">
          <ChevronRight aria-hidden size={13} strokeWidth={2} className={cx('shrink-0 text-text-faint transition-transform duration-(--sc-duration-fast)', !folded && 'rotate-90')} />
          <Folder aria-hidden size={14} strokeWidth={1.75} className="shrink-0 text-text-muted" />
          <span className="truncate">{group.name}</span>
          <span className="shrink-0 text-xs font-normal text-text-faint tabular-nums">{count}</span>
        </button>
      )}
      <div className={cx('ml-auto flex shrink-0 items-center gap-0.5', ON_HOVER)}>
        <IconButton size="sm" label={`Add a folder inside ${group.name}`} onClick={onAddInside}>
          <FolderPlus size={13} strokeWidth={1.75} />
        </IconButton>
        <Menu
          label={`Folder ${group.name}`}
          align="end"
          width="w-60"
          trigger={(props) => (
            <IconButton size="sm" label={`More for folder ${group.name}`} {...props}>
              <Ellipsis size={14} strokeWidth={1.75} />
            </IconButton>
          )}
        >
          {(close) => (
            <>
              <MenuItem
                icon={<Pencil size={13} strokeWidth={1.75} />}
                label="Rename"
                onClick={() => {
                  close()
                  setRenaming(true)
                }}
              />
              <MenuSeparator />
              <MenuLabel>Move to</MenuLabel>
              <MenuItem
                label="The bar"
                checked={group.parentId === null}
                onClick={() => {
                  close()
                  void api().invoke('bookmarks:move-group', group.id, null).then(reload)
                }}
              />
              {folderTargets(group, groups).map(({ group: target, path }) => (
                <MenuItem
                  key={target.id}
                  label={path}
                  checked={group.parentId === target.id}
                  onClick={() => {
                    close()
                    void api().invoke('bookmarks:move-group', group.id, target.id).then(reload)
                  }}
                />
              ))}
              <MenuSeparator />
              <MenuItem
                danger
                icon={<Trash2 size={13} strokeWidth={1.75} />}
                label="Delete folder"
                hint="What's inside moves up a level"
                onClick={() => {
                  close()
                  void api().invoke('bookmarks:remove-group', group.id).then(reload)
                }}
              />
            </>
          )}
        </Menu>
      </div>
    </div>
  )
}

/** A folder: its name, then what's inside in a box, and folders inside it set in a little further. */
function FolderSection({ group, groups, bookmarks, folded, onFold, reload }: { group: BookmarkGroup; groups: BookmarkGroup[]; bookmarks: Bookmark[]; folded: Set<number>; onFold: (id: number) => void; reload: () => void }) {
  const [adding, setAdding] = useState(false)
  const inside = bookmarks.filter((bookmark) => bookmark.groupId === group.id)
  const children = groups.filter((child) => child.parentId === group.id)
  const closed = folded.has(group.id)
  return (
    <section aria-label={group.name} className="flex flex-col gap-1.5">
      <FolderHeading group={group} groups={groups} count={countIn(group, groups, bookmarks)} folded={closed} onFold={() => onFold(group.id)} onAddInside={() => setAdding(true)} reload={reload} />
      {!closed && (
        <div className="flex flex-col gap-3">
          {adding && (
            <div className="flex items-center gap-2 pl-5">
              <FolderPlus aria-hidden size={14} strokeWidth={1.75} className="shrink-0 text-text-faint" />
              <NameField
                value=""
                label={`New folder inside ${group.name}`}
                onDone={(name) => {
                  setAdding(false)
                  if (name) void api().invoke('bookmarks:add-group', name, group.id).then(reload)
                }}
              />
            </div>
          )}
          {inside.length > 0 ? (
            <ul className={LIST}>
              {inside.map((bookmark) => (
                <BookmarkRow key={bookmark.id} bookmark={bookmark} groups={groups} reload={reload} />
              ))}
            </ul>
          ) : (
            children.length === 0 && !adding && <p className="rounded-lg border border-dashed border-border px-3 py-3 text-xs text-text-faint">Empty. Move a bookmark here with its folder button, or drag one onto this folder on the bar.</p>
          )}
          {children.length > 0 && (
            <div className="ml-2 flex flex-col gap-4 border-l border-border pl-4">
              {children.map((child) => (
                <FolderSection key={child.id} group={child} groups={groups} bookmarks={bookmarks} folded={folded} onFold={onFold} reload={reload} />
              ))}
            </div>
          )}
        </div>
      )}
    </section>
  )
}

function Heading({ children }: { children: ReactNode }) {
  return <h2 className="flex h-8 items-center gap-1.5 text-sm font-medium">{children}</h2>
}

export function BookmarksPage() {
  const [bookmarks, setBookmarks] = useState<Bookmark[] | null>(null)
  const [groups, setGroups] = useState<BookmarkGroup[]>([])
  const [query, setQuery] = useState('')
  const [creating, setCreating] = useState(false)
  const [newFolder, setNewFolder] = useState('')
  const [tidying, setTidying] = useState(false)
  const [folded, setFolded] = useState<Set<number>>(new Set())
  const [fileNote, setFileNote] = useState<{ text: string; error: boolean } | null>(null)

  const load = useCallback(() => {
    void api().invoke('bookmarks:list').then(setBookmarks)
    void api().invoke('bookmarks:groups').then(setGroups)
  }, [])
  useEffect(load, [load])

  const cleanError = (error: Error) => error.message.replace(/^Error invoking remote method '[^']+': (Error: )?/, '')
  // A bookmarks file is the HTML every browser saves and reads, so nothing is locked in here.
  const importFile = () =>
    void api()
      .invoke('bookmarks:import-html')
      .then(
        (added) => {
          if (added === null) return
          setFileNote({ text: added === 0 ? 'Everything in that file was already bookmarked.' : `Imported ${added} ${added === 1 ? 'bookmark' : 'bookmarks'}, in their folders.`, error: false })
          load()
        },
        (error: Error) => setFileNote({ text: cleanError(error), error: true })
      )
  const exportFile = () =>
    void api()
      .invoke('bookmarks:export-html')
      .then((saved) => saved && setFileNote({ text: 'Saved. Any browser can import that file.', error: false }), (error: Error) => setFileNote({ text: cleanError(error), error: true }))

  if (bookmarks === null) return null
  const all = bookmarks
  const loose = all.filter((bookmark) => bookmark.groupId === null)
  const words = query.toLowerCase().split(/\s+/).filter(Boolean)
  const paths = new Map(folderTree(groups).map(({ group, path }) => [group.id, path]))
  const matches = words.length === 0 ? [] : all.filter((bookmark) => words.every((word) => `${bookmark.title} ${bookmark.url} ${paths.get(bookmark.groupId ?? -1) ?? ''}`.toLowerCase().includes(word)))
  const fold = (id: number) => setFolded((current) => new Set(current.has(id) ? [...current].filter((other) => other !== id) : [...current, id]))

  if (all.length === 0 && groups.length === 0)
    return (
      <EmptyState
        icon={BookmarkIcon}
        title="No bookmarks yet"
        action={
          <Button size="sm" onClick={importFile}>
            <FileUp aria-hidden size={13} strokeWidth={1.75} />
            Import a bookmarks file
          </Button>
        }
      >
        Press <kbd className="sc-kbd">Ctrl</kbd> <kbd className="sc-kbd">D</kbd> on any page to add one, import them from another browser in Settings, or from a bookmarks file.
        {fileNote && <span className={cx('mt-2 block', fileNote.error && 'text-danger')}>{fileNote.text}</span>}
      </EmptyState>
    )

  return (
    <div className="flex flex-col gap-6">
      <div className="flex flex-col gap-2">
        <div className="flex items-center gap-2">
          <label className="relative min-w-0 flex-1">
            <Search aria-hidden size={15} strokeWidth={1.75} className="pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-text-faint" />
            <Input type="search" aria-label="Search bookmarks" placeholder="Search bookmarks" className="h-9 w-full pl-9" value={query} onChange={(e) => setQuery(e.target.value)} onKeyDown={(e) => e.key === 'Escape' && setQuery('')} />
          </label>
          <Button className="h-9 shrink-0" onClick={() => setCreating(true)}>
            <FolderPlus aria-hidden size={14} strokeWidth={1.75} className="text-text-muted" />
            New folder
          </Button>
          <Menu
            label="Bookmark tools"
            align="end"
            width="w-72"
            trigger={(props) => (
              <IconButton label="More bookmark actions" className="size-9 shrink-0 border border-border" {...props}>
                <Ellipsis size={15} strokeWidth={1.75} />
              </IconButton>
            )}
          >
            {(close) => (
              <>
                <MenuItem
                  icon={<FileUp size={14} strokeWidth={1.75} />}
                  label="Import a bookmarks file"
                  hint="The HTML file every browser saves"
                  onClick={() => {
                    close()
                    importFile()
                  }}
                />
                <MenuItem
                  icon={<FileDown size={14} strokeWidth={1.75} />}
                  label="Export as a file"
                  onClick={() => {
                    close()
                    exportFile()
                  }}
                />
                {all.length > 1 && (
                  <>
                    <MenuSeparator />
                    <MenuItem
                      icon={<Sparkles size={14} strokeWidth={1.75} />}
                      label="Tidy up: find duplicates and dead links"
                      onClick={() => {
                        close()
                        setTidying(true)
                      }}
                    />
                  </>
                )}
              </>
            )}
          </Menu>
        </div>
        <p className="flex flex-wrap gap-x-3 px-1 text-xs text-text-faint">
          <span>
            {all.length} {all.length === 1 ? 'bookmark' : 'bookmarks'}
            {groups.length > 0 && `, ${groups.length} ${groups.length === 1 ? 'folder' : 'folders'}`}
          </span>
          {fileNote && (
            <span role="status" className={fileNote.error ? 'text-danger' : 'text-text-muted'}>
              {fileNote.text}
            </span>
          )}
        </p>
      </div>
      {creating && (
        <form
          className="flex items-center gap-2"
          onSubmit={(e) => {
            e.preventDefault()
            void api()
              .invoke('bookmarks:add-group', newFolder.trim(), null)
              .then(() => {
                setNewFolder('')
                setCreating(false)
                load()
              })
          }}
        >
          <Input autoFocus aria-label="New folder name" placeholder="Folder name" className="h-9 min-w-0 flex-1" value={newFolder} onChange={(e) => setNewFolder(e.target.value)} onKeyDown={(e) => e.key === 'Escape' && setCreating(false)} />
          <Button type="submit" variant="primary" className="h-9" disabled={!newFolder.trim()}>
            Add folder
          </Button>
          <Button variant="ghost" className="h-9" onClick={() => setCreating(false)}>
            Cancel
          </Button>
        </form>
      )}
      {tidying && <TidyUp bookmarks={all} onClose={() => setTidying(false)} reload={load} />}
      {words.length > 0 ? (
        matches.length === 0 ? (
          <NoMatches />
        ) : (
          <ul aria-label="Matching bookmarks" className={LIST}>
            {matches.map((bookmark) => (
              <BookmarkRow key={bookmark.id} bookmark={bookmark} groups={groups} path={bookmark.groupId === null ? undefined : paths.get(bookmark.groupId)} reload={load} />
            ))}
          </ul>
        )
      ) : (
        <>
          {groups
            .filter((group) => group.parentId === null)
            .map((group) => (
              <FolderSection key={group.id} group={group} groups={groups} bookmarks={all} folded={folded} onFold={fold} reload={load} />
            ))}
          {loose.length > 0 && (
            <section aria-label="Not in a folder" className="flex flex-col gap-1.5">
              {groups.length > 0 && (
                <Heading>
                  <BookmarkIcon aria-hidden size={14} strokeWidth={1.75} className="text-text-muted" />
                  Not in a folder
                  <span className="text-xs font-normal text-text-faint tabular-nums">{loose.length}</span>
                </Heading>
              )}
              <ul className={LIST}>
                {loose.map((bookmark) => (
                  <BookmarkRow key={bookmark.id} bookmark={bookmark} groups={groups} reload={load} />
                ))}
              </ul>
            </section>
          )}
        </>
      )}
    </div>
  )
}

/**
 * Finds bookmarks saved twice and pages that are gone, and removes them only when asked: each one,
 * or all of a kind after a second press.
 */
function TidyUp({ bookmarks, onClose, reload }: { bookmarks: Bookmark[]; onClose: () => void; reload: () => void }) {
  const [checks, setChecks] = useState<LinkCheck[] | null>(null)
  const [checking, setChecking] = useState(false)
  const duplicates = duplicateBookmarks(bookmarks)
  const extra = duplicates.flatMap((set) => set.slice(1))
  const deadUrls = new Set((checks ?? []).filter((check) => check.state === 'dead').map((check) => check.url))
  const dead = bookmarks.filter((bookmark) => deadUrls.has(bookmark.url))
  const unknown = (checks ?? []).filter((check) => check.state === 'unknown').length
  const remove = (ids: number[]) => void Promise.all(ids.map((id) => api().invoke('bookmarks:remove', id))).then(reload)
  const check = () => {
    setChecking(true)
    void api()
      .invoke('bookmarks:check-links', [...new Set(bookmarks.map((bookmark) => bookmark.url))])
      .then(setChecks, () => setChecks([]))
      .finally(() => setChecking(false))
  }
  const row = (bookmark: Bookmark, note: string) => (
    <li key={bookmark.id} className="group flex h-9 items-center gap-3 rounded-md px-2 hover:bg-surface-hover">
      <a href={bookmark.url} className="min-w-0 flex-1 truncate">
        {bookmark.title || bookmark.url}
      </a>
      <span className="min-w-0 max-w-64 truncate text-xs text-text-faint">{note}</span>
      <Button variant="ghost" size="sm" onClick={() => remove([bookmark.id])}>
        Remove
      </Button>
    </li>
  )
  return (
    <section aria-label="Tidy up bookmarks" className="flex flex-col gap-4 rounded-lg border border-border bg-surface p-4">
      <div className="flex items-start justify-between gap-3">
        <div>
          <h2 className="font-medium">Tidy up</h2>
          <p className="text-xs text-text-faint">Nothing is removed until you press Remove.</p>
        </div>
        <IconButton size="sm" label="Close tidy up" onClick={onClose}>
          <X size={13} strokeWidth={1.75} />
        </IconButton>
      </div>
      <div className="flex flex-col gap-1.5">
        <div className="flex items-center justify-between gap-3">
          <h3 className="text-sm">Saved more than once</h3>
          {extra.length > 1 && (
            <ConfirmButton variant="ghost" confirmLabel={`Remove ${extra.length}?`} onConfirm={() => remove(extra.map((bookmark) => bookmark.id))}>
              Remove all {extra.length} copies
            </ConfirmButton>
          )}
        </div>
        {extra.length === 0 ? <p className="text-xs text-text-muted">No duplicates.</p> : <ul>{extra.map((bookmark) => row(bookmark, 'A copy; the first one stays'))}</ul>}
      </div>
      <div className="flex flex-col gap-1.5 border-t border-border pt-3">
        <div className="flex items-center justify-between gap-3">
          <h3 className="text-sm">Pages that are gone</h3>
          {checks === null ? (
            <Button size="sm" disabled={checking} onClick={check}>
              {checking ? 'Checking…' : `Check ${bookmarks.length} links`}
            </Button>
          ) : (
            dead.length > 1 && (
              <ConfirmButton variant="ghost" confirmLabel={`Remove ${dead.length}?`} onConfirm={() => remove(dead.map((bookmark) => bookmark.id))}>
                Remove all {dead.length}
              </ConfirmButton>
            )
          )}
        </div>
        {checks === null ? (
          <p className="text-xs text-text-muted">Asks each site whether the page is still there. Sites see a visit from scTerra, without your sign-ins.</p>
        ) : dead.length === 0 ? (
          <p role="status" className="text-xs text-text-muted">Every page answered{unknown > 0 ? `, apart from ${unknown} that didn’t reply in time, so they’re left alone` : ''}.</p>
        ) : (
          <ul aria-label="Pages that are gone">{dead.map((bookmark) => row(bookmark, (checks.find((one) => one.url === bookmark.url)?.status ?? 0) ? `Answered ${checks.find((one) => one.url === bookmark.url)!.status}` : 'The site no longer exists'))}</ul>
        )}
      </div>
    </section>
  )
}
