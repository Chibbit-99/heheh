//! sc://bookmarks, as the original's `BookmarksPage`: a search, the folders with what's in them, and
//! the bookmarks in none, each row with Edit, Folder and Delete; a tidy-up for copies and pages
//! that are gone. Actions go to `sc://bookmarks/change`, which the desktop checks and carries out.

use std::fmt::Write;

use url::Url;

use crate::{
    library::{BookmarkGroup, LibraryBookmark, duplicate_bookmarks, folder_tree},
    link_check::{LinkCheck, LinkState},
    navigation::is_web,
    web_ui::{
        MENU_SEPARATOR, Size, Variant, button_class, confirm_button_as, cx, empty_state_action,
        escape, icon, icon_button, icon_button_class, input_class, menu, menu_item, menu_label,
        no_matches,
    },
};

pub const PAGE: &str = "sc://bookmarks/";
pub const CHANGE: &str = "sc://bookmarks/change";
/// The longest folder name, as the original's `maxLength`.
pub const MAX_FOLDER_NAME: usize = 80;

/// Rows in one box with hairlines between them, as theme.html draws lists.
const LIST: &str =
    "flex flex-col divide-y divide-border rounded-lg border border-border bg-surface";
const ROW: &str = "group relative flex min-h-11 items-center gap-3 px-3 first:rounded-t-[inherit] last:rounded-b-[inherit] hover:bg-surface-hover focus-within:bg-surface-hover";
/// Shown on the row under the pointer or keyboard, and while its menu is open.
const ON_HOVER: &str = "opacity-0 group-hover:opacity-100 group-focus-within:opacity-100 has-[[aria-expanded=true]]:opacity-100";
const NAME_FIELD: &str = "h-7 min-w-0 flex-1 rounded-md border border-border-strong bg-field px-2 text-sm font-medium outline-none focus:border-focus-ring";

/// Where the dead-link check is.
#[derive(Clone, Copy, Debug)]
pub enum LinkChecks<'a> {
    NotRun,
    Running,
    Done(&'a [LinkCheck]),
}

/// What the page shows, from the profile and the page's address.
#[derive(Clone, Copy, Debug)]
pub struct BookmarksView<'a> {
    pub bookmarks: &'a [LibraryBookmark],
    pub groups: &'a [BookmarkGroup],
    pub query: &'a str,
    /// The bookmark being edited, with what was typed when the address was refused.
    pub editing: Option<Editing<'a>>,
    /// The folder being renamed.
    pub renaming: Option<u64>,
    /// The folder a new folder is being named inside.
    pub adding_inside: Option<u64>,
    /// The New folder box under the search.
    pub creating: bool,
    /// The tidy-up panel, with the check token and how far it is.
    pub tidy: Option<(&'a str, LinkChecks<'a>)>,
    /// A line under the counts after importing or exporting, and whether it's a problem.
    pub note: Option<(&'a str, bool)>,
    pub private: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Editing<'a> {
    pub id: u64,
    pub title: Option<&'a str>,
    pub url: Option<&'a str>,
    pub refused: bool,
}

/// An address without the parts everyone knows: the scheme, "www." and a lone trailing slash.
pub fn short_address(url: &str) -> String {
    let lower = url.to_ascii_lowercase();
    let mut rest = url;
    for scheme in ["https://", "http://"] {
        if lower.starts_with(scheme) {
            rest = &url[scheme.len()..];
            break;
        }
    }
    if rest.to_ascii_lowercase().starts_with("www.") {
        rest = &rest[4..];
    }
    rest.strip_suffix('/').unwrap_or(rest).to_owned()
}

/// An action's address. `tidy` keeps the tidy-up open after it.
pub fn change_url(action: &str, fields: &[(&str, &str)], tidy: Option<&str>) -> String {
    let mut url = Url::parse(CHANGE).expect("bookmarks change URL");
    {
        let mut query = url.query_pairs_mut();
        query.append_pair("action", action);
        for (key, value) in fields {
            query.append_pair(key, value);
        }
        if let Some(token) = tidy {
            query.append_pair("tidy", "1");
            if !token.is_empty() {
                query.append_pair("check", token);
            }
        }
    }
    url.into()
}

/// The page's own address with these parameters.
pub fn page_url(fields: &[(&str, &str)]) -> String {
    let mut url = Url::parse(PAGE).expect("bookmarks URL");
    if !fields.is_empty() {
        url.query_pairs_mut().extend_pairs(fields);
    }
    url.into()
}

fn data_href(url: &str) -> String {
    format!(r#" data-href="{}""#, escape(url))
}

/// Everything in a folder, however deep.
pub fn count_in(group: u64, groups: &[BookmarkGroup], bookmarks: &[LibraryBookmark]) -> usize {
    let mut seen = vec![group];
    let mut at = 0;
    while let Some(&id) = seen.get(at) {
        for child in groups.iter().filter(|child| child.parent_id == Some(id)) {
            if !seen.contains(&child.id) {
                seen.push(child.id);
            }
        }
        at += 1;
    }
    bookmarks
        .iter()
        .filter(|bookmark| bookmark.group_id.is_some_and(|id| seen.contains(&id)))
        .count()
}

/// The copies the tidy-up removes: all but the first of each set saved more than once.
pub fn extra_copies(bookmarks: &[LibraryBookmark]) -> Vec<&LibraryBookmark> {
    duplicate_bookmarks(bookmarks)
        .into_iter()
        .flat_map(|set| set.into_iter().skip(1))
        .collect()
}

/// Bookmarks matching every word, in their title, address or folder path.
pub fn matching<'a>(
    view: &BookmarksView<'a>,
    paths: &[(u64, String)],
) -> Vec<(&'a LibraryBookmark, Option<String>)> {
    let lower = view.query.to_lowercase();
    let words: Vec<&str> = lower.split_whitespace().collect();
    view.bookmarks
        .iter()
        .filter_map(|bookmark| {
            let path = bookmark
                .group_id
                .and_then(|id| paths.iter().find(|(group, _)| *group == id))
                .map(|(_, path)| path.clone());
            let text = format!(
                "{} {} {}",
                bookmark.title,
                bookmark.url,
                path.as_deref().unwrap_or_default()
            )
            .to_lowercase();
            words
                .iter()
                .all(|word| text.contains(word))
                .then_some((bookmark, path))
        })
        .collect()
}

struct Context<'a> {
    view: &'a BookmarksView<'a>,
    tree: Vec<(&'a BookmarkGroup, usize, String)>,
}

fn edit_row(out: &mut String, bookmark: &LibraryBookmark, editing: Editing<'_>) {
    let back = page_url(&[]);
    let _ = write!(
        out,
        r#"<li class="flex flex-wrap items-center gap-2 bg-surface-hover px-3 py-2 first:rounded-t-[inherit] last:rounded-b-[inherit]"><form action="{CHANGE}" method="get" class="contents"><input type="hidden" name="action" value="edit"><input type="hidden" name="id" value="{id}"><input name="title" aria-label="Bookmark name" maxlength="500" value="{title}" data-autofocus data-escape-href="{back}" class="{input}"><input name="url" aria-label="Bookmark address" maxlength="8192" value="{url}" required data-escape-href="{back}" class="{input}"><button type="submit" class="{save}">Save</button><button type="button" data-href="{back}" class="{cancel}">Cancel</button></form>{problem}</li>"#,
        id = bookmark.id,
        title = escape(editing.title.unwrap_or(&bookmark.title)),
        url = escape(editing.url.unwrap_or(&bookmark.url)),
        back = escape(&back),
        input = input_class("h-8 min-w-40 flex-1"),
        save = button_class(Variant::Primary, Size::Sm, ""),
        cancel = button_class(Variant::Ghost, Size::Sm, ""),
        problem = if editing.refused {
            r#"<span role="alert" class="w-full text-xs text-danger">Check the address</span>"#
        } else {
            ""
        },
    );
}

fn bookmark_row(
    out: &mut String,
    context: &Context<'_>,
    bookmark: &LibraryBookmark,
    path: Option<&str>,
) {
    if !is_web(&bookmark.url) {
        return;
    }
    let view = context.view;
    if let Some(editing) = view
        .editing
        .filter(|editing| editing.id == bookmark.id && !view.private)
    {
        edit_row(out, bookmark, editing);
        return;
    }
    let name = if bookmark.title.trim().is_empty() {
        bookmark.url.as_str()
    } else {
        bookmark.title.as_str()
    };
    let favicon = match bookmark
        .icon
        .as_deref()
        .filter(|icon| icon.starts_with("data:image/"))
    {
        Some(src) => format!(
            r#"<img src="{}" alt="" class="size-4 shrink-0 rounded-sm object-contain">"#,
            escape(src)
        ),
        // Marked with its site, so an icon found while the page is open replaces it in place.
        None => icon("globe", 15, 1.5, "shrink-0 text-text-faint").replacen(
            "<svg ",
            &format!(
                r#"<svg data-icon-host="{}" "#,
                escape(&site_of(&bookmark.url))
            ),
            1,
        ),
    };
    let path = path
        .map(|path| format!("<span> · {}</span>", escape(path)))
        .unwrap_or_default();
    // The whole row opens it: the link stretches over it, under the buttons.
    let _ = write!(
        out,
        r#"<li class="{ROW}">{favicon}<span class="flex min-w-0 flex-1 flex-col py-1.5 leading-tight"><a href="{url}" class="truncate text-sm after:absolute after:inset-0 after:content-['']">{name}</a><span title="{url}" class="truncate text-2xs text-text-faint">{short}{path}</span></span>"#,
        url = escape(&bookmark.url),
        name = escape(name),
        short = escape(&short_address(&bookmark.url)),
    );
    if !view.private {
        let id = bookmark.id.to_string();
        let tidy = view.tidy.map(|(token, _)| token);
        let mut edit = vec![("edit", id.as_str())];
        if !view.query.is_empty() {
            edit.push(("q", view.query));
        }
        let _ = write!(
            out,
            r#"<div class="{}">"#,
            cx(&["relative flex shrink-0 items-center gap-0.5", ON_HOVER])
        );
        out.push_str(&icon_button(
            "Edit",
            None,
            true,
            "",
            &data_href(&page_url(&edit)),
            &icon("pencil", 12, 1.75, ""),
        ));
        if !view.groups.is_empty() {
            let mut rows = menu_label("Move to");
            rows.push_str(&menu_item(
                "",
                "No folder",
                "",
                false,
                Some(bookmark.group_id.is_none()),
                &change_url("move-bookmark", &[("id", &id), ("folder", "")], tidy),
            ));
            for (group, _, folder) in &context.tree {
                rows.push_str(&menu_item(
                    "",
                    folder,
                    "",
                    false,
                    Some(bookmark.group_id == Some(group.id)),
                    &change_url(
                        "move-bookmark",
                        &[("id", &id), ("folder", &group.id.to_string())],
                        tidy,
                    ),
                ));
            }
            out.push_str(&menu(
                &format!("Move {name} to a folder"),
                &format!("Folder for {name}"),
                (
                    &icon_button_class(true, ""),
                    &icon("folder-input", 13, 1.75, ""),
                ),
                true,
                "w-60",
                &rows,
            ));
        }
        out.push_str(&icon_button(
            "Delete bookmark",
            None,
            true,
            "",
            &data_href(&change_url("remove", &[("id", &id)], tidy)),
            &icon("x", 13, 1.75, ""),
        ));
        out.push_str("</div>");
    }
    out.push_str("</li>");
}

fn name_field(out: &mut String, label: &str, value: &str, action: &str, id: Option<u64>) {
    let back = page_url(&[]);
    let _ = write!(
        out,
        r#"<form action="{CHANGE}" method="get" class="flex min-w-0 flex-1"><input type="hidden" name="action" value="{action}">{id}<input name="name" aria-label="{label}" value="{value}" maxlength="{MAX_FOLDER_NAME}" required data-autofocus="select" data-submit-on-blur data-escape-href="{back}" spellcheck="false" autocomplete="off" class="{NAME_FIELD}"></form>"#,
        id = id
            .map(|id| format!(r#"<input type="hidden" name="id" value="{id}">"#))
            .unwrap_or_default(),
        label = escape(label),
        value = escape(value),
        back = escape(&back),
    );
}

/// Where a folder can move to: anywhere but inside itself.
fn folder_targets<'a>(
    context: &'a Context<'a>,
    group: &BookmarkGroup,
) -> Vec<&'a (&'a BookmarkGroup, usize, String)> {
    let own = context
        .tree
        .iter()
        .find(|(entry, _, _)| entry.id == group.id)
        .map(|(_, _, path)| path.clone())
        .unwrap_or_default();
    let inside = format!("{own} / ");
    context
        .tree
        .iter()
        .filter(|(_, _, path)| *path != own && !path.starts_with(&inside))
        .collect()
}

fn folder_heading(out: &mut String, context: &Context<'_>, group: &BookmarkGroup, panel: &str) {
    let view = context.view;
    out.push_str(r#"<div class="group flex h-8 items-center gap-1">"#);
    if view.renaming == Some(group.id) && !view.private {
        name_field(
            out,
            &format!("Name of folder {}", group.name),
            &group.name,
            "rename-group",
            Some(group.id),
        );
    } else {
        let count = count_in(group.id, view.groups, view.bookmarks);
        let _ = write!(
            out,
            r#"<button type="button" aria-expanded="true" data-open data-toggle="{panel}" class="-ml-1 flex h-7 min-w-0 items-center gap-1.5 rounded-md px-1 text-sm font-medium transition-colors hover:bg-surface-hover">{chevron}{folder}<span class="truncate">{name}</span><span class="shrink-0 text-xs font-normal text-text-faint tabular-nums">{count}</span></button>"#,
            chevron = icon(
                "chevron-right",
                13,
                2.0,
                "shrink-0 text-text-faint transition-transform duration-(--sc-duration-fast) [[aria-expanded=true]>&]:rotate-90"
            ),
            folder = icon("folder", 14, 1.75, "shrink-0 text-text-muted"),
            name = escape(&group.name),
        );
    }
    if !view.private {
        let id = group.id.to_string();
        let _ = write!(
            out,
            r#"<div class="{}">"#,
            cx(&["ml-auto flex shrink-0 items-center gap-0.5", ON_HOVER])
        );
        out.push_str(&icon_button(
            &format!("Add a folder inside {}", group.name),
            None,
            true,
            "",
            &data_href(&page_url(&[("inside", &id)])),
            &icon("folder-plus", 13, 1.75, ""),
        ));
        let mut rows = menu_item(
            "pencil",
            "Rename",
            "",
            false,
            None,
            &page_url(&[("rename", &id)]),
        );
        rows.push_str(MENU_SEPARATOR);
        rows.push_str(&menu_label("Move to"));
        rows.push_str(&menu_item(
            "",
            "The bar",
            "",
            false,
            Some(group.parent_id.is_none()),
            &change_url("move-group", &[("id", &id), ("folder", "")], None),
        ));
        for (target, _, path) in folder_targets(context, group) {
            rows.push_str(&menu_item(
                "",
                path,
                "",
                false,
                Some(group.parent_id == Some(target.id)),
                &change_url(
                    "move-group",
                    &[("id", &id), ("folder", &target.id.to_string())],
                    None,
                ),
            ));
        }
        rows.push_str(MENU_SEPARATOR);
        rows.push_str(&menu_item(
            "trash-2",
            "Delete folder",
            "What's inside moves up a level",
            true,
            None,
            &change_url("remove-group", &[("id", &id)], None),
        ));
        out.push_str(&menu(
            &format!("Folder {}", group.name),
            &format!("More for folder {}", group.name),
            (
                &icon_button_class(true, ""),
                &icon("ellipsis", 14, 1.75, ""),
            ),
            true,
            "w-60",
            &rows,
        ));
        out.push_str("</div>");
    }
    out.push_str("</div>");
}

/// A folder: its name, then what's inside in a box, and folders inside it set in a little further.
fn folder_section(out: &mut String, context: &Context<'_>, group: &BookmarkGroup, depth: usize) {
    let view = context.view;
    let panel = format!("folder-{}", group.id);
    let _ = write!(
        out,
        r#"<section aria-label="{}" class="flex flex-col gap-1.5">"#,
        escape(&group.name)
    );
    folder_heading(out, context, group, &panel);
    let _ = write!(out, r#"<div id="{panel}" class="flex flex-col gap-3">"#);
    let adding = view.adding_inside == Some(group.id) && !view.private;
    if adding {
        out.push_str(r#"<div class="flex items-center gap-2 pl-5">"#);
        out.push_str(&icon("folder-plus", 14, 1.75, "shrink-0 text-text-faint"));
        name_field(
            out,
            &format!("New folder inside {}", group.name),
            "",
            "add-group",
            Some(group.id),
        );
        out.push_str("</div>");
    }
    let inside: Vec<&LibraryBookmark> = view
        .bookmarks
        .iter()
        .filter(|bookmark| bookmark.group_id == Some(group.id))
        .collect();
    // Guards against a folder loop in a damaged profile: each folder is drawn once.
    let children: Vec<&BookmarkGroup> = if depth < context.tree.len() {
        view.groups
            .iter()
            .filter(|child| child.parent_id == Some(group.id))
            .collect()
    } else {
        Vec::new()
    };
    if !inside.is_empty() {
        let _ = write!(out, r#"<ul class="{LIST}">"#);
        for bookmark in inside {
            bookmark_row(out, context, bookmark, None);
        }
        out.push_str("</ul>");
    } else if children.is_empty() && !adding {
        out.push_str(r#"<p class="rounded-lg border border-dashed border-border px-3 py-3 text-xs text-text-faint">Empty. Move a bookmark here with its folder button, or drag one onto this folder on the bar.</p>"#);
    }
    if !children.is_empty() {
        out.push_str(r#"<div class="ml-2 flex flex-col gap-4 border-l border-border pl-4">"#);
        for child in children {
            folder_section(out, context, child, depth + 1);
        }
        out.push_str("</div>");
    }
    out.push_str("</div></section>");
}

fn tidy_row(out: &mut String, bookmark: &LibraryBookmark, note: &str, token: &str) {
    let name = if bookmark.title.is_empty() {
        &bookmark.url
    } else {
        &bookmark.title
    };
    let _ = write!(
        out,
        r#"<li class="group flex h-9 items-center gap-3 rounded-md px-2 hover:bg-surface-hover"><a href="{}" class="min-w-0 flex-1 truncate">{}</a><span class="min-w-0 max-w-64 truncate text-xs text-text-faint">{}</span><button type="button"{} class="{}">Remove</button></li>"#,
        escape(&bookmark.url),
        escape(name),
        escape(note),
        data_href(&change_url(
            "remove",
            &[("id", &bookmark.id.to_string())],
            Some(token)
        )),
        button_class(Variant::Ghost, Size::Sm, ""),
    );
}

/// Finds bookmarks saved twice and pages that are gone, and removes them only when asked: each one,
/// or all of a kind after a second press.
fn tidy_up(out: &mut String, view: &BookmarksView<'_>, token: &str, checks: LinkChecks<'_>) {
    let extra = extra_copies(view.bookmarks);
    let _ = write!(
        out,
        r#"<section aria-label="Tidy up bookmarks" class="flex flex-col gap-4 rounded-lg border border-border bg-surface p-4"><div class="flex items-start justify-between gap-3"><div><h2 class="font-medium">Tidy up</h2><p class="text-xs text-text-faint">Nothing is removed until you press Remove.</p></div>{close}</div><div class="flex flex-col gap-1.5"><div class="flex items-center justify-between gap-3"><h3 class="text-sm">Saved more than once</h3>"#,
        close = icon_button(
            "Close tidy up",
            None,
            true,
            "",
            &data_href(PAGE),
            &icon("x", 13, 1.75, "")
        ),
    );
    if extra.len() > 1 {
        out.push_str(&confirm_button_as(
            Variant::Ghost,
            &format!("Remove all {} copies", extra.len()),
            &format!("Remove {}?", extra.len()),
            &change_url("remove-copies", &[], Some(token)),
            false,
            "",
        ));
    }
    out.push_str("</div>");
    if extra.is_empty() {
        out.push_str(r#"<p class="text-xs text-text-muted">No duplicates.</p>"#);
    } else {
        out.push_str("<ul>");
        for bookmark in &extra {
            tidy_row(out, bookmark, "A copy; the first one stays", token);
        }
        out.push_str("</ul>");
    }
    out.push_str(r#"</div><div class="flex flex-col gap-1.5 border-t border-border pt-3"><div class="flex items-center justify-between gap-3"><h3 class="text-sm">Pages that are gone</h3>"#);
    let dead: Vec<(&LibraryBookmark, &LinkCheck)> = match checks {
        LinkChecks::Done(results) => view
            .bookmarks
            .iter()
            .filter_map(|bookmark| {
                results
                    .iter()
                    .find(|check| check.state == LinkState::Dead && check.url == bookmark.url)
                    .map(|check| (bookmark, check))
            })
            .collect(),
        _ => Vec::new(),
    };
    match checks {
        LinkChecks::NotRun | LinkChecks::Running => {
            let running = matches!(checks, LinkChecks::Running);
            let _ = write!(
                out,
                r#"<button type="button"{}{} class="{}">{}</button>"#,
                data_href(&change_url("check-links", &[], None)),
                if running { " disabled" } else { "" },
                button_class(Variant::Secondary, Size::Sm, ""),
                if running {
                    "Checking…".to_owned()
                } else {
                    format!("Check {} links", view.bookmarks.len())
                }
            );
        }
        LinkChecks::Done(_) if dead.len() > 1 => out.push_str(&confirm_button_as(
            Variant::Ghost,
            &format!("Remove all {}", dead.len()),
            &format!("Remove {}?", dead.len()),
            &change_url("remove-dead", &[], Some(token)),
            false,
            "",
        )),
        LinkChecks::Done(_) => {}
    }
    out.push_str("</div>");
    match checks {
        LinkChecks::NotRun | LinkChecks::Running => out.push_str(r#"<p class="text-xs text-text-muted">Asks each site whether the page is still there. Sites see a visit from scTerra, without your sign-ins.</p>"#),
        LinkChecks::Done(results) if dead.is_empty() => {
            let unknown = results.iter().filter(|check| check.state == LinkState::Unknown).count();
            let apart = if unknown > 0 {
                format!(", apart from {unknown} that didn’t reply in time, so they’re left alone")
            } else {
                String::new()
            };
            let _ = write!(out, r#"<p role="status" class="text-xs text-text-muted">Every page answered{apart}.</p>"#);
        }
        LinkChecks::Done(_) => {
            out.push_str(r#"<ul aria-label="Pages that are gone">"#);
            for (bookmark, check) in &dead {
                let note = match check.status {
                    Some(status) if status != 0 => format!("Answered {status}"),
                    _ => "The site no longer exists".to_owned(),
                };
                tidy_row(out, bookmark, &note, token);
            }
            out.push_str("</ul>");
        }
    }
    out.push_str("</div></section>");
}

fn plural(count: usize, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

pub fn render(view: &BookmarksView<'_>) -> String {
    let import = change_url("import-html", &[], None);
    if view.bookmarks.is_empty() && view.groups.is_empty() {
        let note = view
            .note
            .map(|(text, error)| {
                format!(
                    r#"<span class="{}">{}</span>"#,
                    cx(&["mt-2 block", if error { "text-danger" } else { "" }]),
                    escape(text)
                )
            })
            .unwrap_or_default();
        let action = if view.private {
            String::new()
        } else {
            format!(
                r#"<button type="button"{} class="{}">{}Import a bookmarks file</button>"#,
                data_href(&import),
                button_class(Variant::Secondary, Size::Sm, ""),
                icon("file-up", 13, 1.75, "")
            )
        };
        return empty_state_action(
            "bookmark",
            "No bookmarks yet",
            &format!(
                r#"Press <kbd class="sc-kbd">Ctrl</kbd> <kbd class="sc-kbd">D</kbd> on any page to add one, import them from another browser in Settings, or from a bookmarks file.{note}"#
            ),
            &action,
        );
    }
    let tree = folder_tree(view.groups);
    let paths: Vec<(u64, String)> = tree
        .iter()
        .map(|(group, _, path)| (group.id, path.clone()))
        .collect();
    let context = Context { view, tree };
    let mut out = String::from(
        r#"<div class="flex flex-col gap-6"><div class="flex flex-col gap-2"><div class="flex items-center gap-2">"#,
    );
    let _ = write!(
        out,
        r#"<form action="{PAGE}" method="get" role="search" class="relative min-w-0 flex-1"><label>{search}<input type="search" name="q" aria-label="Search bookmarks" placeholder="Search bookmarks" spellcheck="false" autocomplete="off" value="{value}" data-search="{PAGE}" data-escape-href="{PAGE}" class="{input}"></label></form>"#,
        search = icon(
            "search",
            15,
            1.75,
            "pointer-events-none absolute top-1/2 left-3 -translate-y-1/2 text-text-faint"
        ),
        value = escape(view.query),
        input = input_class("h-9 w-full pl-9"),
    );
    if !view.private {
        let _ = write!(
            out,
            r#"<button type="button"{} class="{}">{}New folder</button>"#,
            data_href(&page_url(&[("new", "1")])),
            button_class(Variant::Secondary, Size::Md, "h-9 shrink-0"),
            icon("folder-plus", 14, 1.75, "text-text-muted")
        );
        let mut rows = menu_item(
            "file-up",
            "Import a bookmarks file",
            "The HTML file every browser saves",
            false,
            None,
            &import,
        );
        rows.push_str(&menu_item(
            "file-down",
            "Export as a file",
            "",
            false,
            None,
            &change_url("export-html", &[], None),
        ));
        if view.bookmarks.len() > 1 {
            rows.push_str(MENU_SEPARATOR);
            // The original's sparkles: the tidy-up finds things without the assistant.
            rows.push_str(&menu_item(
                "sparkles",
                "Tidy up: find duplicates and dead links",
                "",
                false,
                None,
                &page_url(&[("tidy", "1")]),
            ));
        }
        out.push_str(&menu(
            "Bookmark tools",
            "More bookmark actions",
            (
                &icon_button_class(false, "size-9 shrink-0 border border-border"),
                &icon("ellipsis", 15, 1.75, ""),
            ),
            true,
            "w-72",
            &rows,
        ));
    }
    let mut counts = plural(view.bookmarks.len(), "bookmark", "bookmarks");
    if !view.groups.is_empty() {
        let _ = write!(
            counts,
            ", {}",
            plural(view.groups.len(), "folder", "folders")
        );
    }
    let _ = write!(
        out,
        r#"</div><p class="flex flex-wrap gap-x-3 px-1 text-xs text-text-faint"><span>{counts}</span>"#
    );
    if let Some((text, error)) = view.note {
        let _ = write!(
            out,
            r#"<span role="status" class="{}">{}</span>"#,
            if error {
                "text-danger"
            } else {
                "text-text-muted"
            },
            escape(text)
        );
    }
    out.push_str("</p></div>");
    if view.creating && !view.private {
        let _ = write!(
            out,
            r#"<form action="{CHANGE}" method="get" class="flex items-center gap-2"><input type="hidden" name="action" value="add-group"><input name="name" aria-label="New folder name" placeholder="Folder name" maxlength="{MAX_FOLDER_NAME}" required data-autofocus data-escape-href="{PAGE}" spellcheck="false" autocomplete="off" class="{input}"><button type="submit" disabled class="{add}">Add folder</button><button type="button" data-href="{PAGE}" class="{cancel}">Cancel</button></form>"#,
            input = input_class("h-9 min-w-0 flex-1"),
            add = button_class(Variant::Primary, Size::Md, "h-9"),
            cancel = button_class(Variant::Ghost, Size::Md, "h-9"),
        );
    }
    if let Some((token, checks)) = view.tidy.filter(|_| !view.private) {
        tidy_up(&mut out, view, token, checks);
    }
    if view.query.trim().is_empty() {
        for group in view.groups.iter().filter(|group| group.parent_id.is_none()) {
            folder_section(&mut out, &context, group, 0);
        }
        let loose: Vec<&LibraryBookmark> = view
            .bookmarks
            .iter()
            .filter(|bookmark| bookmark.group_id.is_none())
            .collect();
        if !loose.is_empty() {
            out.push_str(r#"<section aria-label="Not in a folder" class="flex flex-col gap-1.5">"#);
            if !view.groups.is_empty() {
                let _ = write!(
                    out,
                    r#"<h2 class="flex h-8 items-center gap-1.5 text-sm font-medium">{}Not in a folder<span class="text-xs font-normal text-text-faint tabular-nums">{}</span></h2>"#,
                    icon("bookmark", 14, 1.75, "text-text-muted"),
                    loose.len()
                );
            }
            let _ = write!(out, r#"<ul class="{LIST}">"#);
            for bookmark in loose {
                bookmark_row(&mut out, &context, bookmark, None);
            }
            out.push_str("</ul></section>");
        }
    } else {
        let matches = matching(view, &paths);
        if matches.is_empty() {
            out.push_str(&no_matches());
        } else {
            let _ = write!(
                out,
                r#"<ul aria-label="Matching bookmarks" class="{LIST}">"#
            );
            for (bookmark, path) in matches {
                bookmark_row(&mut out, &context, bookmark, path.as_deref());
            }
            out.push_str("</ul>");
        }
    }
    out.push_str("</div>");
    out
}

/// A bookmark's site as icons are kept by: its host and any port.
fn site_of(address: &str) -> String {
    Url::parse(address)
        .map(|url| url[url::Position::BeforeHost..url::Position::AfterPort].to_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bookmark(id: u64, url: &str, title: &str, group: Option<u64>) -> LibraryBookmark {
        LibraryBookmark {
            id,
            url: url.into(),
            title: title.into(),
            created_at: 0,
            group_id: group,
            position: id as usize,
            icon: None,
        }
    }

    fn folder(id: u64, name: &str, parent: Option<u64>) -> BookmarkGroup {
        BookmarkGroup {
            id,
            name: name.into(),
            position: id as usize,
            parent_id: parent,
        }
    }

    fn view<'a>(
        bookmarks: &'a [LibraryBookmark],
        groups: &'a [BookmarkGroup],
    ) -> BookmarksView<'a> {
        BookmarksView {
            bookmarks,
            groups,
            query: "",
            editing: None,
            renaming: None,
            adding_inside: None,
            creating: false,
            tidy: None,
            note: None,
            private: false,
        }
    }

    #[test]
    fn a_site_icon_replaces_the_globe() {
        let mut with_icon = bookmark(2, "https://b.example/", "B", None);
        with_icon.icon = Some("data:image/png;base64,AAAA".into());
        let bookmarks = [
            bookmark(1, "http://127.0.0.1:8765/a.html", "A", None),
            with_icon,
        ];
        let html = render(&view(&bookmarks, &[]));
        assert!(html.contains(r#"<svg data-icon-host="127.0.0.1:8765" "#));
        assert!(html.contains(r#"<img src="data:image/png;base64,AAAA""#));
        assert!(!html.contains(r#"data-icon-host="b.example""#));
    }

    #[test]
    fn addresses_lose_what_everyone_knows() {
        assert_eq!(short_address("https://www.example.com/"), "example.com");
        assert_eq!(short_address("HTTP://Example.com/a/"), "Example.com/a");
        assert_eq!(
            short_address("https://example.com/a?b=1"),
            "example.com/a?b=1"
        );
    }

    #[test]
    fn folders_count_everything_inside_however_deep() {
        let groups = [
            folder(1, "Work", None),
            folder(2, "Docs", Some(1)),
            folder(3, "Home", None),
        ];
        let bookmarks = [
            bookmark(10, "https://a.example/", "A", Some(1)),
            bookmark(11, "https://b.example/", "B", Some(2)),
            bookmark(12, "https://c.example/", "C", None),
        ];
        assert_eq!(count_in(1, &groups, &bookmarks), 2);
        assert_eq!(count_in(3, &groups, &bookmarks), 0);
        let html = render(&view(&bookmarks, &groups));
        assert!(html.contains("3 bookmarks, 3 folders"));
        assert!(html.contains(r#"aria-label="Not in a folder""#));
        assert!(html.contains("Empty. Move a bookmark here"));
        // Docs sits inside Work, set in.
        let work = html.find(r#"aria-label="Work""#).unwrap();
        let docs = html.find(r#"aria-label="Docs""#).unwrap();
        let home = html.find(r#"aria-label="Home""#).unwrap();
        assert!(work < docs && docs < home);
        assert!(html.contains(r#"data-open data-toggle="folder-1""#));
    }

    #[test]
    fn folders_never_move_inside_themselves() {
        let groups = [
            folder(1, "Work", None),
            folder(2, "Docs", Some(1)),
            folder(3, "Home", None),
        ];
        let bookmarks = [bookmark(10, "https://a.example/", "A", Some(1))];
        let html = render(&view(&bookmarks, &groups));
        let work_menu = &html[html.find(r#"aria-label="Folder Work""#).unwrap()..];
        let work_menu = &work_menu[..work_menu.find("Delete folder").unwrap()];
        assert!(work_menu.contains("Home") && !work_menu.contains("Work / Docs"));
        assert!(
            work_menu.contains(r#"aria-checked="true""#),
            "Work is on the bar"
        );
    }

    #[test]
    fn search_matches_every_word_and_shows_the_folder() {
        let groups = [folder(1, "Recipes", None)];
        let bookmarks = [
            bookmark(10, "https://food.example/soup", "Tomato soup", Some(1)),
            bookmark(11, "https://food.example/bread", "Bread", None),
        ];
        let mut search = view(&bookmarks, &groups);
        search.query = "recipes soup";
        let html = render(&search);
        assert!(html.contains("Tomato soup") && html.contains("<span> · Recipes</span>"));
        assert!(!html.contains(">Bread<"));
        search.query = "nothing";
        assert!(render(&search).contains("Nothing matches that search"));
    }

    #[test]
    fn edits_keep_what_was_typed_when_the_address_is_refused() {
        let bookmarks = [bookmark(10, "https://a.example/", "A", None)];
        let mut editing = view(&bookmarks, &[]);
        editing.editing = Some(Editing {
            id: 10,
            title: Some("New name"),
            url: Some("not an address"),
            refused: true,
        });
        let html = render(&editing);
        assert!(html.contains(r#"value="New name""#) && html.contains(r#"value="not an address""#));
        assert!(html.contains("Check the address"));
    }

    #[test]
    fn empty_and_private_pages() {
        let html = render(&view(&[], &[]));
        assert!(html.contains("No bookmarks yet") && html.contains("Import a bookmarks file"));
        assert!(html.contains(r#"<kbd class="sc-kbd">Ctrl</kbd>"#));
        let bookmarks = [bookmark(10, "https://a.example/", "A", None)];
        let mut private = view(&bookmarks, &[]);
        private.private = true;
        let html = render(&private);
        assert!(!html.contains("New folder") && !html.contains("Delete bookmark"));
    }

    #[test]
    fn tidy_up_offers_copies_and_gone_pages() {
        let bookmarks = [
            bookmark(1, "https://a.example/", "A", None),
            bookmark(2, "https://www.a.example", "A again", None),
            bookmark(3, "https://a.example/", "A thrice", None),
            bookmark(4, "https://gone.example/", "Gone", None),
        ];
        assert_eq!(extra_copies(&bookmarks).len(), 2);
        let mut tidy = view(&bookmarks, &[]);
        tidy.tidy = Some(("", LinkChecks::NotRun));
        let html = render(&tidy);
        assert!(html.contains("Remove all 2 copies") && html.contains("Check 4 links"));
        let results = [
            LinkCheck {
                url: "https://gone.example/".into(),
                state: LinkState::Dead,
                status: Some(404),
            },
            LinkCheck {
                url: "https://a.example/".into(),
                state: LinkState::Unknown,
                status: None,
            },
        ];
        tidy.tidy = Some(("t1", LinkChecks::Done(&results)));
        let html = render(&tidy);
        assert!(html.contains("Answered 404"));
        assert!(html.contains("action=remove&amp;id=4&amp;tidy=1&amp;check=t1"));
        tidy.tidy = Some(("t1", LinkChecks::Done(&results[1..])));
        assert!(
            render(&tidy).contains("Every page answered, apart from 1 that didn’t reply in time")
        );
        tidy.tidy = Some(("t1", LinkChecks::Running));
        assert!(render(&tidy).contains("Checking…"));
    }
}
