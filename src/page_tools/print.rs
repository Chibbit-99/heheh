use crate::print::{
    MAX_COPIES, MAX_DESTINATION_UNITS, MAX_PAGE_RANGE_UNITS, PageRange, PrintChoice, PrinterChoice,
    parse_page_ranges,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Duplex {
    Simplex,
    ShortEdge,
    LongEdge,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PrintPlan {
    SystemDialog,
    Pdf {
        file_name: String,
        landscape: bool,
        ranges: Option<String>,
    },
    Printer {
        name: String,
        copies: u8,
        landscape: bool,
        color: bool,
        duplex: Duplex,
        zero_based_ranges: Vec<PageRange>,
    },
}

pub fn print_plan(
    choice: Option<&PrintChoice>,
    printers: &[PrinterChoice],
    title: &str,
    page_count: u32,
) -> Result<PrintPlan, String> {
    let Some(choice) = choice else {
        return Ok(PrintPlan::SystemDialog);
    };
    if choice.destination.encode_utf16().count() > MAX_DESTINATION_UNITS
        || choice.pages.encode_utf16().count() > MAX_PAGE_RANGE_UNITS
        || !(1..=MAX_COPIES).contains(&choice.copies)
    {
        return Err("Invalid print options.".into());
    }
    let ranges = parse_page_ranges(&choice.pages, page_count.max(1))
        .ok_or_else(|| format!("Pages must be numbers from 1 to {page_count}, like 1-3, 5."))?;
    if choice.destination == "pdf" {
        let title = title
            .get(title.len().saturating_sub(4)..)
            .filter(|suffix| suffix.eq_ignore_ascii_case(".pdf"))
            .map_or(title, |_| &title[..title.len() - 4]);
        let name: String = title
            .split(['\\', '/', ':', '*', '?', '"', '<', '>', '|'])
            .filter(|part| !part.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
            .trim()
            .chars()
            .take(120)
            .collect();
        let file_name = if name.is_empty() {
            "Document.pdf".into()
        } else {
            format!("{name}.pdf")
        };
        let ranges = (!choice.pages.trim().is_empty()).then(|| {
            ranges
                .iter()
                .map(|range| {
                    if range.from == range.to {
                        range.from.to_string()
                    } else {
                        format!("{}-{}", range.from, range.to)
                    }
                })
                .collect::<Vec<_>>()
                .join(",")
        });
        return Ok(PrintPlan::Pdf {
            file_name,
            landscape: choice.landscape,
            ranges,
        });
    }
    if !printers
        .iter()
        .any(|printer| printer.name == choice.destination)
    {
        return Err("That printer isn’t available any more.".into());
    }
    let duplex = match (choice.two_sided, choice.landscape) {
        (false, _) => Duplex::Simplex,
        (true, true) => Duplex::ShortEdge,
        (true, false) => Duplex::LongEdge,
    };
    let zero_based_ranges = if choice.pages.trim().is_empty() {
        Vec::new()
    } else {
        ranges
            .iter()
            .map(|range| PageRange {
                from: range.from - 1,
                to: range.to - 1,
            })
            .collect()
    };
    Ok(PrintPlan::Printer {
        name: choice.destination.clone(),
        copies: choice.copies,
        landscape: choice.landscape,
        color: choice.color,
        duplex,
        zero_based_ranges,
    })
}
