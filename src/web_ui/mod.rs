//! Markup for the browser's own pages, drawn the way the original renderer's `@scbrowser/ui` kit drew
//! them. Class names are the original Tailwind classes; `assets/ui/build.sh` compiles the matching
//! stylesheet from these sources, so a class written here gets the original's exact rule.

mod icons;

use std::{fmt::Write, sync::OnceLock};

use base64::Engine;

/// Escapes text for HTML element content and quoted attribute values.
pub fn escape(input: &str) -> String {
    let mut output = String::with_capacity(input.len());
    for character in input.chars() {
        match character {
            '&' => output.push_str("&amp;"),
            '<' => output.push_str("&lt;"),
            '>' => output.push_str("&gt;"),
            '"' => output.push_str("&quot;"),
            '\'' => output.push_str("&#39;"),
            _ => output.push(character),
        }
    }
    output
}

/// Joins class lists, skipping empty ones, as the original's `cx` did.
pub fn cx(parts: &[&str]) -> String {
    parts
        .iter()
        .map(|part| part.trim())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// The inner SVG of a Lucide icon the original used, by its kebab-case name.
pub fn icon_paths(name: &str) -> Option<&'static str> {
    icons::ICONS
        .iter()
        .find(|(icon, _)| *icon == name)
        .map(|(_, paths)| *paths)
}

/// A Lucide icon as lucide-react rendered it: `<Name size stroke className aria-hidden />`.
pub fn icon(name: &str, size: u32, stroke: f32, class: &str) -> String {
    let paths = icon_paths(name).unwrap_or_default();
    let class = cx(&["lucide", &format!("lucide-{name}"), class]);
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="{size}" height="{size}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="{stroke}" stroke-linecap="round" stroke-linejoin="round" class="{class}" aria-hidden="true">{paths}</svg>"#
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    Primary,
    Secondary,
    Ghost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Size {
    Sm,
    Md,
    Lg,
}

const BUTTON_BASE: &str = "sc-no-drag inline-flex shrink-0 items-center justify-center rounded-md font-medium whitespace-nowrap transition-[background-color,color,opacity,scale] active:scale-[0.98] focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-focus-ring disabled:pointer-events-none disabled:opacity-50";

/// The class list of the kit's `Button`.
pub fn button_class(variant: Variant, size: Size, extra: &str) -> String {
    let size = match size {
        Size::Sm => "h-7 gap-1.5 px-2.5 text-xs",
        Size::Md => "h-8 gap-2 px-3 text-sm",
        Size::Lg => "h-10 gap-2 px-5 text-sm",
    };
    let variant = match variant {
        Variant::Primary => "bg-text text-surface hover:opacity-85",
        Variant::Secondary => "bg-surface text-text shadow-1 hover:bg-surface-hover",
        Variant::Ghost => "text-text-muted hover:bg-surface-hover hover:text-text",
    };
    cx(&[BUTTON_BASE, size, variant, extra])
}

const ICON_BUTTON_BASE: &str = "sc-no-drag inline-flex shrink-0 items-center justify-center rounded-md text-text-muted transition-colors hover:bg-surface-hover hover:text-text active:bg-surface-active disabled:pointer-events-none disabled:text-text-faint disabled:opacity-60 focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-focus-ring";

/// The class list of the kit's `IconButton`: `size-8` for `md`, `size-6` for `sm`.
pub fn icon_button_class(small: bool, extra: &str) -> String {
    cx(&[
        ICON_BUTTON_BASE,
        if small { "size-6" } else { "size-8" },
        extra,
    ])
}

/// Attributes giving an element the kit's tooltip, with an optional shortcut after the label.
pub fn tooltip(label: &str, shortcut: Option<&str>) -> String {
    let mut result = format!(r#" data-tooltip="{}""#, escape(label));
    if let Some(shortcut) = shortcut {
        let _ = write!(result, r#" data-shortcut="{}""#, escape(shortcut));
    }
    result
}

/// An `IconButton`: a labelled square button holding an icon, with the label as its tooltip.
/// `attributes` carries the rest, such as `data-href` for the action it takes.
pub fn icon_button(
    label: &str,
    shortcut: Option<&str>,
    small: bool,
    class: &str,
    attributes: &str,
    content: &str,
) -> String {
    format!(
        r#"<button type="button" aria-label="{}"{} class="{}"{attributes}>{content}</button>"#,
        escape(label),
        tooltip(label, shortcut),
        icon_button_class(small, class),
    )
}

/// The kit's `Input`, `Select` and `Textarea` controls.
pub const CONTROL: &str = "h-8 rounded-md border border-border bg-field px-2.5 text-sm text-text outline-none placeholder:text-text-faint focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-focus-ring";

pub fn input_class(extra: &str) -> String {
    cx(&[CONTROL, extra])
}

pub fn select_class(extra: &str) -> String {
    cx(&[CONTROL, "sc-select", extra])
}

pub const TEXTAREA: &str = "min-h-16 resize-y rounded-md border border-border bg-field px-2.5 py-2 text-sm leading-relaxed text-text outline-none placeholder:text-text-faint focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-focus-ring";

/// The kit's `Switch`, as a link or button that flips it: `attributes` carries the action.
pub fn switch(label: &str, checked: bool, attributes: &str) -> String {
    let track = if checked {
        "bg-accent"
    } else {
        "bg-border-strong"
    };
    let knob = if checked { "translate-x-4" } else { "" };
    format!(
        r#"<button type="button" role="switch" aria-checked="{checked}" aria-label="{}" class="{}"{attributes}><span class="{}"></span></button>"#,
        escape(label),
        cx(&[
            "relative h-5 w-9 shrink-0 rounded-full transition-colors disabled:pointer-events-none focus-visible:outline-2 focus-visible:outline-offset-1 focus-visible:outline-focus-ring",
            track
        ]),
        cx(&[
            "absolute top-0.5 left-0.5 size-4 rounded-full bg-surface shadow-1 transition-transform",
            knob
        ])
    )
}

/// What a list shows with nothing in it, as the original's `EmptyState`.
pub fn empty_state(icon_name: &str, title: &str, help: &str, compact: bool) -> String {
    let frame = if compact {
        "px-4 py-6"
    } else {
        "rounded-lg border border-dashed border-border px-6 py-10"
    };
    let help = if help.is_empty() {
        String::new()
    } else {
        format!(
            r#"<p class="max-w-96 text-xs text-text-muted">{}</p>"#,
            escape(help)
        )
    };
    format!(
        r#"<div role="status" class="{}">{}<p class="font-medium">{}</p>{help}</div>"#,
        cx(&["flex flex-col items-center gap-2 text-center", frame]),
        icon(icon_name, 18, 1.5, "text-text-faint"),
        escape(title)
    )
}

/// An [`empty_state`] with a button under it, as the original's `action`. `help` is markup, so it
/// may hold `<kbd>` keys; callers escape what goes in it.
pub fn empty_state_action(icon_name: &str, title: &str, help: &str, action: &str) -> String {
    format!(
        r#"<div role="status" class="flex flex-col items-center gap-2 rounded-lg border border-dashed border-border px-6 py-10 text-center">{}<p class="font-medium">{}</p><p class="max-w-96 text-xs text-text-muted">{help}</p><div class="flex flex-wrap justify-center gap-1.5 pt-2">{action}</div></div>"#,
        icon(icon_name, 18, 1.5, "text-text-faint"),
        escape(title)
    )
}

/// A search on a list page that found nothing.
pub fn no_matches() -> String {
    empty_state(
        "search-x",
        "Nothing matches that search",
        "Try fewer or different words.",
        false,
    )
}

/// The original's `ConfirmButton`: the first press asks, the second goes to `href`, and it forgets
/// after four seconds or when focus leaves. internal.js runs it.
pub fn confirm_button(
    label: &str,
    confirm: &str,
    href: &str,
    disabled: bool,
    class: &str,
) -> String {
    confirm_button_as(Variant::Secondary, label, confirm, href, disabled, class)
}

/// A [`confirm_button`] drawn as another of the kit's buttons, such as a ghost one.
pub fn confirm_button_as(
    variant: Variant,
    label: &str,
    confirm: &str,
    href: &str,
    disabled: bool,
    class: &str,
) -> String {
    format!(
        r#"<button type="button" aria-live="polite" data-confirm="{}" data-href="{}" class="{}"{}>{}</button>"#,
        escape(confirm),
        escape(href),
        button_class(variant, Size::Md, class),
        if disabled { " disabled" } else { "" },
        escape(label)
    )
}

/// The original's `Menu`: a button and the panel it opens below it. Rows move with the arrow keys;
/// Escape or a press elsewhere closes it. `trigger` is the button's look and contents, as from
/// [`icon_button_class`]; `rows` are [`menu_item`]s, [`menu_label`]s and [`menu_separator`]s.
pub fn menu(
    label: &str,
    trigger_label: &str,
    trigger: (&str, &str),
    end: bool,
    width: &str,
    rows: &str,
) -> String {
    let (class, content) = trigger;
    format!(
        r#"<div class="relative" data-menu><button type="button" aria-haspopup="menu" aria-expanded="false" aria-label="{}"{} class="{class}">{content}</button><div hidden class="{}"><div role="menu" aria-label="{}" tabindex="-1" class="{}">{rows}</div></div></div>"#,
        escape(trigger_label),
        tooltip(trigger_label, None),
        cx(&[
            "absolute top-full z-30 mt-1",
            if end { "right-0" } else { "left-0" }
        ]),
        escape(label),
        cx(&[
            "sc-glass-strong z-30 flex max-h-[min(28rem,70vh)] flex-col overflow-y-auto rounded-lg p-1 text-text shadow-3 outline-none",
            width
        ]),
    )
}

/// One row of a [`menu`]: an optional icon, the words, a quieter line under them, and a tick when
/// `checked` is `Some(true)`. `Some(_)` makes it one of a set of choices. It goes to `href`.
pub fn menu_item(
    icon_name: &str,
    label: &str,
    hint: &str,
    danger: bool,
    checked: Option<bool>,
    href: &str,
) -> String {
    let role = match checked {
        None => r#"role="menuitem""#.to_owned(),
        Some(checked) => format!(r#"role="menuitemradio" aria-checked="{checked}""#),
    };
    let icon = if icon_name.is_empty() {
        String::new()
    } else {
        format!(
            r#"<span class="{}">{}</span>"#,
            cx(&[
                "flex size-4 shrink-0 items-center justify-center",
                if danger {
                    "text-danger"
                } else {
                    "text-text-muted"
                }
            ]),
            self::icon(icon_name, 13, 1.75, "")
        )
    };
    let hint = if hint.is_empty() {
        String::new()
    } else {
        format!(
            r#"<span class="text-2xs leading-snug text-text-faint">{}</span>"#,
            escape(hint)
        )
    };
    let tick = if checked == Some(true) {
        r#"<svg aria-hidden="true" viewBox="0 0 16 16" class="size-3.5 shrink-0 text-accent"><path d="M3.5 8.5l3 3 6-7" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"/></svg>"#
    } else {
        ""
    };
    format!(
        r#"<button type="button" {role} data-href="{}" class="{}">{icon}<span class="flex min-w-0 flex-1 flex-col"><span class="truncate">{}</span>{hint}</span>{tick}</button>"#,
        escape(href),
        cx(&[
            "flex min-h-8 w-full shrink-0 items-center gap-2.5 rounded-md px-2 py-1 text-left text-sm outline-none transition-colors enabled:hover:bg-surface-hover focus-visible:bg-surface-hover disabled:opacity-45",
            if danger { "text-danger" } else { "text-text" }
        ]),
        escape(label)
    )
}

/// A small heading over a group of a [`menu`]'s rows.
pub fn menu_label(text: &str) -> String {
    format!(
        r#"<p class="px-2 pt-2 pb-1 text-2xs font-medium text-text-faint">{}</p>"#,
        escape(text)
    )
}

/// Put on a page whose content changes in the background, it is drawn again whenever its tab comes
/// back into view, as the original pages that listen for `visibilitychange`. internal.js runs it.
pub const REFRESH_ON_SHOW: &str = r#"<span hidden data-refresh-on-show></span>"#;

pub const MENU_SEPARATOR: &str =
    r#"<div role="separator" class="mx-1 my-1 h-px shrink-0 bg-border"></div>"#;

/// The script every page of ours shares: tooltips, confirm buttons, live search and returning to the
/// same scroll position after an action. Pages allow only this script, by its hash.
pub const SCRIPT: &str = include_str!("../../assets/ui/internal.js");

/// The Content-Security-Policy `script-src` source allowing [`SCRIPT`] and nothing else.
pub fn script_source() -> &'static str {
    static SOURCE: OnceLock<String> = OnceLock::new();
    SOURCE.get_or_init(|| {
        let digest = ring::digest::digest(&ring::digest::SHA256, SCRIPT.as_bytes());
        format!(
            "'sha256-{}'",
            base64::engine::general_purpose::STANDARD.encode(digest.as_ref())
        )
    })
}

/// The compiled stylesheet for the browser's own pages, with the Geist font inlined.
pub fn internal_styles() -> &'static str {
    static STYLES: OnceLock<String> = OnceLock::new();
    STYLES.get_or_init(|| {
        let font = base64::engine::general_purpose::STANDARD
            .encode(include_bytes!("../../assets/geist-latin.woff2"));
        format!(
            "@font-face{{font-family:'Geist Variable';src:url(data:font/woff2;base64,{font}) format('woff2');font-weight:100 900;font-display:swap}}\n{}",
            include_str!("../../assets/ui/internal.generated.css")
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icons_render_as_lucide_react_did() {
        let svg = icon("history", 14, 1.75, "shrink-0");
        assert!(svg.starts_with(r#"<svg xmlns="http://www.w3.org/2000/svg" width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75""#));
        assert!(svg.contains(r#"class="lucide lucide-history shrink-0""#));
        assert!(svg.contains(r#"<path d="M3 3v5h5"/>"#));
    }

    #[test]
    fn script_hash_is_stable_base64() {
        let source = script_source();
        assert!(source.starts_with("'sha256-") && source.ends_with("='"));
    }

    #[test]
    fn confirm_button_escapes_its_target() {
        let html = confirm_button(
            "Clear all",
            "Clear everything?",
            "sc://history/change?a=1&b=2",
            false,
            "h-9",
        );
        assert!(html.contains(r#"data-href="sc://history/change?a=1&amp;b=2""#));
        assert!(html.contains(">Clear all</button>"));
    }
}
