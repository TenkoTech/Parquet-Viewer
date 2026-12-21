//! Combine existing document controls without sharing a document or extending
//! the widget interface. Older hosts receive the original controls unchanged.
//!
//! A reading screen arranges the reader around the document: bands of Tenko's
//! commands and parts above and below it, short captions after Tenko's own
//! labels, the body options and the density. Tenko fills every part, labels and
//! runs every command and reads the document.
//!
//! Tenko asks for a screen only where its reader draws one: the Excel,
//! Parquet, PDF and HTML reader tabs. Elsewhere a screen here changes nothing,
//! and every editor keeps the bar: arrange the bar with `tools()` and `view()`.
//! Compose a screen by adding this to src/lib.rs. Without it the reader keeps
//! its own arrangement with the bar:
//!
//! ```ignore
//! impl reading::Screens {
//!     fn screen(&self, layout: &str) -> Option<&'static reading::Screen> {
//!         Some(if layout == "compare" { &COMPARE } else { &MOVE })
//!     }
//! }
//! ```
//!
//! Describe each screen with the Reading bar above the document. With the bar
//! below it, Tenko moves every band of commands only below the document, after
//! the bands placed there, so no second screen is needed for that setting.
//! Bands with a part stay where they are, and a screen that already puts its
//! command bands below is drawn as it is. Tenko ends the last band of commands
//! only on the bar's side with Customize… and the status line. Without a
//! combined view from `view()`, "view-1" is left out of the screen, and so is
//! a band it leaves empty.
//!
//! A caption is at most 36 UTF-16 units: a letter or digit, then letters,
//! digits, spaces and . , ' ’ ( ) & + / -, where a letter or digit is what
//! `char::is_alphanumeric` accepts. Tenko checks the same rule.
use serde_json::{json, Value};
use tenko_layout_sdk::{bindings, render_with};
use super::{parameter, presentation, tools, view};

pub(super) fn dock(settings: &Value) -> &'static str {
    if settings["bar-position"] == "bottom" { "bottom" } else { "top" }
}

/// One reading screen, with the Reading bar above the document. Use the names
/// in this reader's entry below.
#[allow(dead_code)]
pub(super) struct Screen {
    /// Bands above the document, top first. Each lists commands and parts, left
    /// to right. With the bar below the document, a band of commands only moves below it.
    pub(super) above: &'static [&'static [&'static str]],
    /// Bands below the document, top first. One to four bands in all, each with one to twelve items.
    pub(super) below: &'static [&'static [&'static str]],
    /// Parts that show a short caption after Tenko's own label.
    pub(super) captions: &'static [(&'static str, &'static str)],
    /// Body options the reader draws. An option left out is off, unless Tenko's
    /// own reader leaves it to a user setting: then it keeps that Tenko default,
    /// as Parquet's stripes follow Appearance's Alternating row color.
    pub(super) document: &'static [&'static str],
    /// Denser bands. Table rows keep the Row Height set in Appearance.
    pub(super) compact: bool,
}

/// This package's reading screens. See the notes at the top of this file.
pub(super) struct Screens;

/// A package without its own `screen` keeps the reader's arrangement.
#[allow(dead_code)]
trait Arrangement {
    fn screen(&self, _layout: &str) -> Option<&'static Screen> { None }
}

impl Arrangement for Screens {}

/// What each reader can place. Tenko checks the same lists.
struct Vocabulary {
    format: &'static str,
    /// Reading tools, as on the bar. A band keeps each tool's action and value.
    tools: &'static [&'static str],
    /// Commands for bands only. "edit" and "standard" open the editor.
    commands: &'static [&'static str],
    /// Tenko's own controls and readouts.
    parts: &'static [&'static str],
    /// Parts and commands that every screen places.
    required: &'static [&'static str],
    /// Body options.
    options: &'static [&'static str],
}

const TABLE_TOOLS: &[&str] = &["top", "page-up", "page-down", "end", "columns", "left", "right", "mark", "back"];
const WINDOW: &[&str] = &["window-previous", "window-next", "window-first", "window-last", "standard"];
const TABLE: &[&str] = &["row-numbers", "filter-row", "striped"];

const VOCABULARIES: &[Vocabulary] = &[
    Vocabulary { format: "html", tools: &["html-page", "html-source", "reader", "full", "zoom-out", "zoom-in", "reset",
        "tablet", "phone", "html-reload", "html-details"], commands: &["standard"], parts: &[], required: &[],
        options: &["split", "wrap"] },
    Vocabulary { format: "pdf", tools: &["first", "back-ten", "forward-ten", "last", "fit-width", "continuous",
        "one-page", "zoom-out", "zoom-in"], commands: &["edit"], parts: &["mode", "page"], required: &["page"],
        options: &[] },
    Vocabulary { format: "xlsx", tools: &["sheet-home", "sheet-top", "sheet-left", "active-cell", "mark", "back"],
        commands: &["previous-sheet", "next-sheet", "edit"], parts: &["worksheet", "summary"],
        required: &["worksheet", "summary"], options: &["headers", "row-numbers", "filter-row"] },
    Vocabulary { format: "parquet", tools: TABLE_TOOLS, commands: WINDOW, parts: &["range", "status", "hint"],
        required: &["status", "window-previous", "window-next"], options: TABLE },
    // Mail's parts and commands come from Mail's reader (MailWidget.readerParts).
    Vocabulary { format: "mail", tools: &["reader", "full", "zoom-out", "zoom-in", "reset", "phone", "tablet"],
        commands: &["reply", "reply-all", "forward"], parts: &["title", "tags"], required: &[],
        options: &["heading", "tag-bar"] },
];

/// This package's reader, from its crate name.
fn known() -> Option<&'static Vocabulary> {
    let format = env!("CARGO_PKG_NAME").strip_prefix("tenko-layout-")?;
    VOCABULARIES.iter().find(|entry| entry.format == format)
}

/// Every reading tool of this reader, so a band command gets its bar action.
fn every_tool(_layout: &str) -> &'static [&'static str] {
    match known() {
        Some(entry) => entry.tools,
        None => &[],
    }
}

/// The caption rule in the notes at the top of this file.
fn caption(text: &str) -> bool {
    let mut chars = text.chars();
    text.encode_utf16().count() <= 36 && text.trim() == text
        && chars.next().is_some_and(char::is_alphanumeric)
        && chars.all(|c| c.is_alphanumeric() || " .,'’()&+/-".contains(c))
}

/// The screen after the bar. Each command keeps the action and value of its
/// button on the bar. A misspelt, misplaced or repeated name fails the render.
/// Without a combined view, "view-1" is left out, a band it leaves empty is
/// dropped, and with no band left the reader keeps its bar.
fn screen_nodes(props: &str, screen: &Screen, combined: Option<&str>) -> Result<Vec<Value>, String> {
    let known = known().ok_or("Unknown reading format")?;
    let bar: Value = serde_json::from_str(&render_with(props, every_tool, parameter)?)
        .map_err(|_| "Invalid reading tools".to_owned())?;
    let action_of = |id: &str| -> Option<String> {
        if known.commands.contains(&id) {
            return Some(id.to_owned());
        }
        let node = bar["nodes"].as_array()?.iter().find(|node| node["id"] == id)?;
        node["props"]["action"].as_str().map(str::to_owned)
    };
    let declared = screen.above.len() + screen.below.len();
    if declared == 0 || declared > 4 {
        return Err("Use one to four bands of one to twelve items".to_owned());
    }
    let mut placed: Vec<&str> = Vec::new();
    let mut marks = false;
    // Each band that shows something: whether it sits above the document, and
    // its slots as id, kind and props.
    let mut bands: Vec<(bool, Vec<(&str, &str, Value)>)> = Vec::new();
    for (index, slots) in screen.above.iter().chain(screen.below).enumerate() {
        if slots.is_empty() || slots.len() > 12 {
            return Err("Use one to four bands of one to twelve items".to_owned());
        }
        let mut cells = Vec::new();
        for &id in slots.iter() {
            if placed.contains(&id) {
                return Err(format!("{id} appears twice on the reading screen"));
            }
            placed.push(id);
            if known.parts.contains(&id) {
                let text = screen.captions.iter().find(|entry| entry.0 == id).map_or("", |entry| entry.1);
                cells.push((id, "text", json!({"text": text})));
                continue;
            }
            let action = if id == "view-1" {
                // No combined view in this layout: the slot is left out.
                let Some(action) = combined else { continue };
                action.to_owned()
            } else {
                action_of(id).ok_or_else(|| format!("{id} is not a command or part of this reader"))?
            };
            marks |= action.split('.').any(|step| step == "mark");
            cells.push((id, "button", json!({"action": action, "label": id, "size": "compact"})));
        }
        if !cells.is_empty() {
            bands.push((index < screen.above.len(), cells));
        }
    }
    let mut options: Vec<&str> = Vec::new();
    for &option in screen.document {
        if !known.options.contains(&option) || options.contains(&option) {
            return Err(format!("{option} is not a body option of this reader, or repeats"));
        }
        options.push(option);
    }
    for &(part, text) in screen.captions {
        if !placed.contains(&part) || !known.parts.contains(&part) || !caption(text)
            || screen.captions.iter().filter(|entry| entry.0 == part).count() > 1 {
            return Err(format!("Place {part} and give it one caption of up to 36 letters, digits or spaces"));
        }
    }
    if let Some(missing) = known.required.iter().find(|&&id| !placed.contains(&id)) {
        return Err(format!("The reading screen needs {missing}"));
    }
    if marks && !placed.contains(&"back") {
        return Err("A screen that marks a position needs back".to_owned());
    }
    // Every band held only a combined view that this layout does not have.
    if bands.is_empty() {
        return Ok(Vec::new());
    }
    let mut nodes = vec![json!({"id": "screen", "parent": null, "kind": "column",
        "props": if screen.compact { json!({"token": "compact"}) } else { json!({}) }})];
    let mut document = vec![json!({"id": "document", "parent": "screen", "kind": "column", "props": {}})];
    document.extend(options.iter().map(|option| json!({"id": format!("document.{option}"), "parent": "document",
        "kind": "text", "props": {"text": ""}})));
    let mut document = Some(document);
    // Bands are numbered as they show, the document between those above and below it.
    for (number, (above, cells)) in bands.into_iter().enumerate() {
        if !above {
            nodes.extend(document.take().into_iter().flatten());
        }
        let band = format!("band-{}", number + 1);
        nodes.push(json!({"id": band, "parent": "screen", "kind": "row", "props": {}}));
        nodes.extend(cells.into_iter().map(|(id, kind, props)| json!({"id": format!("{band}.{id}"),
            "parent": band, "kind": kind, "props": props})));
    }
    nodes.extend(document.into_iter().flatten());
    if nodes.len() > 48 {
        return Err("A reading screen holds at most 48 items".to_owned());
    }
    Ok(nodes)
}

struct Reader;

impl bindings::exports::nucleus::public_widget::widget::Guest for Reader {
    fn init(version: String) -> Result<(), String> {
        if version == "1.0.0" { Ok(()) } else { Err("Unsupported widget interface".into()) }
    }

    fn render(_id: String, props: String) -> Result<String, String> {
        let default = render_with(&props, tools, parameter)?;
        let input: Value = serde_json::from_str(&props).map_err(|_| "Invalid settings".to_owned())?;
        if input["viewVersion"].as_u64() != Some(1) {
            return Ok(default);
        }

        // Resolve the same per-tool settings for the combined view. Button
        // text and gestures are generated by the host from the decoded actions.
        let tree = |text: &str| serde_json::from_str::<Value>(text).map_err(|_| "Invalid reading tools".to_owned());
        let steps = tree(&render_with(&props, view, parameter)?)?;
        let actions = steps["nodes"].as_array().ok_or("Missing view")?.iter().skip(1)
            .map(|node| node["props"]["action"].as_str().ok_or("Missing step"))
            .collect::<Result<Vec<_>, _>>()?;
        let mut result = tree(&default)?;
        let nodes = result["nodes"].as_array_mut().ok_or("Missing toolbar")?;
        // Keep the v1 commands usable on older hosts. Only a reader
        // advertising this capability can consume a presentation record.
        if input["presentationVersion"].as_u64() == Some(1) {
            let mut plan = presentation(&input["settings"]);
            if input["openingVersion"].as_u64() != Some(1) {
                if let Some(row) = plan.as_object_mut() { row.remove("opening"); }
            }
            nodes.push(json!({"id":"presentation", "parent":"tools", "kind":"text",
                "props":{"text":plan.to_string()}}));
        }
        let combined = (!actions.is_empty()).then(|| format!("view-1.{}", actions.join(".")));
        if let Some(action) = &combined {
            let button = |id: &str, action: &str| json!({"id":id, "parent":"tools", "kind":"button",
                "props":{"action":action, "label":id, "size":"compact"}});
            nodes.push(button("view-1", action));
            if actions.contains(&"mark") && !nodes.iter().any(|node| node["id"] == "back") {
                nodes.push(button("back", "back"));
            }
        }
        // A host whose reader draws screens receives this package's after the bar.
        if input["screenVersion"].as_u64().is_some_and(|version| version >= 1) {
            let layout = input["settings"]["layout"].as_str().unwrap_or_default();
            if let Some(screen) = Screens.screen(layout) {
                nodes.extend(screen_nodes(&props, screen, combined.as_deref())?);
            }
        }
        Ok(result.to_string())
    }

    fn on_event(_id: String, _event: String) -> Result<Option<String>, String> {
        Ok(None)
    }
}

bindings::export!(Reader with_types_in bindings);
