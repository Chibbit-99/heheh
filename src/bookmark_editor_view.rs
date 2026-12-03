//! Passive bookmark-editor overlay presentation. This does not attach
//! focus, navigate, save, remove, or call the browser.

use crate::library::{BookmarkGroup, folder_tree};
use crate::ui_field::{FieldState, InputKind, SelectOption, render_input, render_select};

#[derive(Clone, Copy, Debug)]
pub struct BookmarkEditorView<'a> {
    pub title: &'a str,
    /// Present only when this editor exposes the address for editing.
    pub editable_address: Option<&'a str>,
    pub group_id: Option<u64>,
    pub groups: &'a [BookmarkGroup],
    pub problem: Option<&'a str>,
}

const ROW_START: &str = r#"<label class="flex flex-col gap-1 text-xs text-text-muted">"#;
const BUTTONS: &str = r#"<div class="mt-1 flex justify-between gap-2"><button type="button" disabled>Remove</button><div class="flex gap-2"><button type="button" disabled>Cancel</button><button type="button" disabled>Save</button></div></div>"#;

fn field(label: &str) -> FieldState<'_> {
    FieldState {
        label,
        disabled: false,
    }
}

fn labelled_row(out: &mut String, label: &'static str, control: &str) {
    out.push_str(ROW_START);
    out.push_str(label);
    out.push_str(control);
    out.push_str("</label>");
}

fn alert_text(out: &mut String, text: &str) {
    for ch in text.chars() {
        match ch {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            '\0' => out.push('\u{FFFD}'),
            _ => out.push(ch),
        }
    }
}

/// Render an inert dialog without a form target, event handlers, or bookmark
/// action identifiers. Field values are only for presentation.
pub fn render_bookmark_editor(view: BookmarkEditorView<'_>) -> String {
    let mut out = String::from(
        r#"<section role="dialog" aria-label="Edit bookmark" class="sc-glass-strong sc-tooltip flex flex-col gap-2 rounded-lg p-3 shadow-3">"#,
    );
    labelled_row(
        &mut out,
        "Name",
        &render_input(
            field("Bookmark name"),
            InputKind::Text,
            view.title,
            None,
            None,
        ),
    );
    if let Some(address) = view.editable_address {
        labelled_row(
            &mut out,
            "Address",
            &render_input(
                field("Bookmark address"),
                InputKind::Text,
                address,
                None,
                None,
            ),
        );
    }

    let tree = folder_tree(view.groups);
    let ids: Vec<_> = tree
        .iter()
        .map(|(group, _, _)| group.id.to_string())
        .collect();
    let mut options = Vec::with_capacity(tree.len() + 1);
    options.push(SelectOption {
        label: "None",
        value: "",
        disabled: false,
    });
    options.extend(
        tree.iter()
            .zip(&ids)
            .map(|((_, _, path), id)| SelectOption {
                label: path,
                value: id,
                disabled: false,
            }),
    );
    let selected = view
        .group_id
        .and_then(|id| tree.iter().position(|(group, _, _)| group.id == id))
        .map_or("", |index| ids[index].as_str());
    labelled_row(
        &mut out,
        "Folder",
        &render_select(field("Bookmark folder"), &options, Some(selected)),
    );

    if let Some(problem) = view.problem.filter(|problem| !problem.is_empty()) {
        out.push_str(r#"<p role="alert" class="text-xs text-danger">"#);
        alert_text(&mut out, problem);
        out.push_str("</p>");
    }
    out.push_str(BUTTONS);
    out.push_str("</section>");
    out
}
