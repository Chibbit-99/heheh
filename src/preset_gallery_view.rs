//! Passive report-preset cards and labels. This module does not invoke a report,
//! control native focus, or remove a preset.

use std::fmt::Write;

use crate::reports::{
    presets::{REPORT_PRESETS, ReportPreset},
    report::{THEMES, escape_html},
};

const ICONS: [&str; 16] = [
    "BookOpen",
    "Briefcase",
    "Columns3",
    "GraduationCap",
    "History",
    "Info",
    "LayoutGrid",
    "Library",
    "Lightbulb",
    "ListChecks",
    "Map",
    "Newspaper",
    "Scale",
    "Signpost",
    "Star",
    "Users",
];

pub const GALLERY_LABEL: &str = "Report presets";
pub const CLOSE_LABEL: &str = "Close presets";

pub fn preset_icon(preset: &ReportPreset) -> &'static str {
    let icon: &str = preset.icon.as_ref();
    ICONS
        .into_iter()
        .find(|&name| name == icon)
        .unwrap_or("FileText")
}

pub fn theme_name(id: &str) -> &str {
    THEMES
        .into_iter()
        .find(|&(theme, _)| theme == id)
        .map_or(id, |(_, name)| name)
}

pub fn card_title(preset: &ReportPreset) -> String {
    format!(
        "{}. {} design.",
        preset.description,
        theme_name(&preset.theme)
    )
}

pub fn chip_label(preset: &ReportPreset) -> String {
    format!("{} report", preset.name)
}

pub fn remove_chip_label(preset: &ReportPreset) -> String {
    format!("Don't make a {} report", preset.name)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GalleryIntent<'a> {
    FocusCard(&'a str),
    Close,
}

/// Describes the first card in display order; does not focus anything.
pub fn opening_intent(custom: &[ReportPreset]) -> Option<GalleryIntent<'_>> {
    custom
        .first()
        .or_else(|| REPORT_PRESETS.first())
        .map(|preset| GalleryIntent::FocusCard(preset.id.as_ref()))
}

/// The original open gallery handles Escape, but no other keys itself.
pub fn keyboard_intent(key: &str) -> Option<GalleryIntent<'static>> {
    (key == "Escape").then_some(GalleryIntent::Close)
}

fn append_cards(out: &mut String, presets: &[ReportPreset], wide: bool) {
    let columns = if wide {
        "grid-cols-[repeat(auto-fill,minmax(200px,1fr))]"
    } else {
        "grid-cols-2"
    };
    let _ = write!(out, r#"<div class="grid gap-1.5 {columns}">"#);
    for preset in presets {
        let id = escape_html(&preset.id);
        let title = escape_html(&card_title(preset));
        let name = escape_html(&preset.name);
        let description = escape_html(&preset.description);
        let icon = preset_icon(preset);
        let _ = write!(
            out,
            concat!(
                r#"<div class="group relative flex min-w-0"><button type="button" data-preset="{0}" title="{1}" "#,
                r#"class="flex min-w-0 flex-1 flex-col items-start gap-1.5 rounded-md border border-border p-2.5 text-left transition-colors hover:border-border-strong hover:bg-surface-hover focus-visible:outline-2 focus-visible:outline-focus-ring">"#,
                r#"<span aria-hidden="true" data-icon="{2}" class="flex size-7 items-center justify-center rounded-md border border-border bg-surface text-text-muted"></span>"#,
                r#"<span class="w-full truncate pr-5 text-xs font-medium">{3}</span>"#,
                r#"<span class="line-clamp-2 text-2xs leading-snug text-text-faint">{4}</span></button></div>"#,
            ),
            id, title, icon, name, description
        );
    }
    out.push_str("</div>");
}

/// Builds presentation only. Icon markers are resolved to actual artwork by
/// a renderer, and no callbacks or delete controls are included.
pub fn render_gallery(custom: &[ReportPreset], wide: bool) -> String {
    let mut out = format!(
        concat!(
            r#"<div role="dialog" aria-label="{0}" class="flex max-h-[min(440px,60vh)] flex-col overflow-hidden rounded-lg bg-surface shadow-2">"#,
            r#"<div class="flex h-10 shrink-0 items-center gap-2 border-b border-border pr-1.5 pl-3">"#,
            r#"<span data-icon="FileText" aria-hidden="true" class="text-text-muted"></span>"#,
            r#"<span class="min-w-0 flex-1 font-medium">Make a report</span>"#,
            r#"<button type="button" aria-label="{1}"><span data-icon="X" aria-hidden="true"></span></button></div>"#,
            r#"<div class="sc-scroll-quiet flex min-h-0 flex-col gap-2 overflow-y-auto p-2">"#,
        ),
        GALLERY_LABEL, CLOSE_LABEL
    );
    if !custom.is_empty() {
        out.push_str(concat!(
            r#"<section aria-label="Your templates" class="flex flex-col gap-1.5">"#,
            r#"<h3 class="px-1 text-2xs font-semibold tracking-[0.06em] text-text-muted uppercase">Yours</h3>"#,
        ));
        append_cards(&mut out, custom, wide);
        out.push_str(
            r#"<h3 class="px-1 pt-1 text-2xs font-semibold tracking-[0.06em] text-text-muted uppercase">Built in</h3></section>"#,
        );
    }
    append_cards(&mut out, REPORT_PRESETS, wide);
    out.push_str("</div></div>");
    out
}
