//! Browse pages of rows, compare distant columns and check column names.
//! Choose commands and their settings here, and arrange the screen around the
//! table at the end of this file. Tenko labels and runs every command locally.
mod reading;

use std::sync::atomic::{AtomicBool, Ordering};

/// "Reading bar" in this plug-in's settings. presentation() notes it on each
/// render, before Tenko asks for the reading screen, so screen() can follow it.
static BAR_BELOW: AtomicBool = AtomicBool::new(false);

/// A visual preference only. The reader keeps all document data local.
fn presentation(settings: &serde_json::Value) -> serde_json::Value {
    let dock = reading::dock(settings);
    BAR_BELOW.store(dock == "bottom", Ordering::Relaxed);
    serde_json::json!({
        "dock": dock,
        "rows": settings["rows-per-window"].as_u64().unwrap_or(500).clamp(50, 2000),
        "columns": if settings["column-order"] == "name" { "name" } else { "source" },
        "numbers": if settings["numbers"] == "exact" { "exact" } else { "compact" },
        "empty": if settings["empty-cells"] == "null" { "null" } else { "blank" },
    })
}

/// Run only on a click. Use two or three display steps, or &[] for no combined view.
fn view(layout: &str) -> &'static [&'static str] {
    if layout == "compare" { &["mark", "right"] }
    else { &["mark", "top", "left"] }
}

fn tools(layout: &str) -> &'static [&'static str] {
    match layout {
        "compare" => &["left", "right", "mark", "back", "columns"],
        _ => &["top", "page-up", "page-down", "end", "columns"],
    }
}

fn parameter(tool: &str, settings: &tenko_layout_sdk::Settings<'_>) -> Option<u32> {
    match tool {
        "page-up" | "page-down" => Some(settings.number("page-percent", 90)),
        "columns" => Some(settings.number("column-count", 24)),
        _ => None,
    }
}

// The reading screen: Tenko's buttons and readouts in bands above and below the
// table, each band left to right, and how the table looks. Tenko fills every
// readout and labels and runs every button. Where Tenko draws this screen, the
// bands decide where the reading tools sit, so screen() follows the Reading bar
// setting. Customize… and messages end the last tools-only band on that side.
//
// Buttons: the reading tools top, page-up, page-down, end, left, right, mark,
// back and columns, with the values parameter() gives them; view-1, the
// combined view from view(); window-first, window-previous, window-next and
// window-last, which change the rows shown; and standard, which opens the full
// table. Readouts: range (Rows 1–500 of 2,000), status and hint.
// Every screen shows status, window-previous and window-next. A screen with
// mark, alone or in view-1, also shows back. With an empty view(), the screen
// builder skips view-1 and any band it leaves empty.
// Table: row-numbers (the # column), filter-row, and striped for alternating
// rows. Leaving striped out does not turn stripes off: rows then follow the
// Alternating row color setting in Appearance, as in Tenko's own table.
// compact tightens the bands. Appearance sets the table's row height.
// Captions: ("range", "Window") shows "· Window" after the row range.

// Read by page: its reading tools, and the row window with its readouts.
const READ_TOOLS: &[&str] = &["top", "page-up", "page-down", "end", "columns", "view-1", "back"];
const READ_ROWS: &[&str] = &["window-first", "window-previous", "range", "window-next", "window-last", "status", "hint"];

/// The Reading bar above the document: the reading tools above the table and
/// the row window below it. Customize… and messages end the tools above.
const READ: reading::Screen = reading::Screen {
    above: &[READ_TOOLS],
    below: &[READ_ROWS],
    captions: &[],
    document: &["row-numbers", "filter-row"],
    compact: false,
};

/// The Reading bar below the document: the row window, then the reading tools
/// with Customize… and messages, all below the table, as Tenko arranges them.
const READ_BELOW: reading::Screen = reading::Screen { above: &[], below: &[READ_ROWS, READ_TOOLS], ..READ };

// Compare columns: its comparison tools, and the row window with the full table.
const COMPARE_TOOLS: &[&str] = &["view-1", "back", "left", "right", "mark", "columns"];
const COMPARE_ROWS: &[&str] = &["window-first", "window-previous", "range", "window-next", "window-last", "status", "hint", "standard"];

/// Comparison tools above the table, the row window and the full table below
/// it, with compact bands and striped rows to follow a row across columns.
const COMPARE: reading::Screen = reading::Screen {
    above: &[COMPARE_TOOLS],
    below: &[COMPARE_ROWS],
    captions: &[],
    document: &["row-numbers", "filter-row", "striped"],
    compact: true,
};

/// The same with the comparison tools below the row window.
const COMPARE_BELOW: reading::Screen = reading::Screen { above: &[], below: &[COMPARE_ROWS, COMPARE_TOOLS], ..COMPARE };

impl reading::Screens {
    /// One screen for each choice of reading tools in the manifest. "Below the
    /// document" puts the tools under the row window.
    fn screen(&self, layout: &str) -> Option<&'static reading::Screen> {
        let below = BAR_BELOW.load(Ordering::Relaxed);
        Some(match layout {
            "compare" => if below { &COMPARE_BELOW } else { &COMPARE },
            _ => if below { &READ_BELOW } else { &READ },
        })
    }
}
