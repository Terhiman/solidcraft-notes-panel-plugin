//! SolidCraft plugin: a docked "Notes" panel listing every note in the design.
//! Toolbar: Refresh, Show/hide all, Add, Delete. Pick a row to edit its
//! text and shown state in the form below the table. Multi-line notes show
//! their line breaks as " | " in the text field; type " | " for a new line.

wit_bindgen::generate!({ path: "wit", world: "panel-plugin" });

use craft::plugin::commands::run;
use craft::plugin::types::{CommandFailure, Datum, PluginError, Value};
use craft::plugin::ui::{self, *};
use craft::plugin::design_state;
use craft::plugin::user_storage;
use exports::craft::plugin::{entry, ui_provider};
use serde_json::{json, Value as Json};

const PANEL: &str = "notes";
const BREAK: &str = " | ";

struct NotesPanel;

// ---------- the panel's static declarations (must match plugin.json) ----------

/// Labels must be non-blank, so icon-only buttons use a zero-width space.
const NO_LABEL: &str = "\u{200B}";
/// Row marks: a filled dot for a shown note, a hollow ring for a hidden one
/// (an eye glyph is too small to read at table text size).
const EYE: &str = "●";
const HIDDEN: &str = "○";
/// Our own bold toolbar icons (icons/*.svg). SolidCraft registers a package SVG only
/// when an entry's schema names it (x-solidcraft-icon), under
/// "plugin:<id>:<path>:<hash>", the hash being std DefaultHasher over the file's text
/// (SolidCraft's plugin_images.rs). Rehash whenever a file changes; plugin.json too.
const REFRESH_ICON: &str = "plugin:notes-panel:icons/refresh.svg:4d1a9fd09264f703";
const EYE_ICON: &str = "plugin:notes-panel:icons/eye.svg:8dd70b5df3cf5854";
const ADD_ICON: &str = "plugin:notes-panel:icons/plus.svg:cbeabe45d52429ef";
const DELETE_ICON: &str = "plugin:notes-panel:icons/delete.svg:8d728f29747f995f";

fn icon_button(icon: &str, entry: &str) -> ButtonSpec {
    ButtonSpec { label: NO_LABEL.into(), icon: Some(icon.into()), entry: entry.into() }
}

fn declarations() -> Declarations {
    let nodes = vec![
        // 0: everything, top to bottom
        Node { widget: Widget::Group(vec![1, 2, 3, 4, 5]) },
        // 1: toolbar: refresh, show/hide all, add, delete
        Node {
            widget: Widget::Toolbar(vec![
                icon_button(REFRESH_ICON, "reload"),
                icon_button(EYE_ICON, "toggle-all"),
                icon_button(ADD_ICON, "add"),
                icon_button(DELETE_ICON, "delete"),
            ]),
        },
        // 2: the notes, one column: eye mark then the first line
        Node {
            widget: Widget::Table(TableSpec {
                bind: "/notes".into(),
                row_id: "id".into(),
                columns: vec![Column { key: "note".into(), label: "Notes".into(), unit: None }],
                select: SelectionMode::Single,
                on_select: Some("select".into()),
                on_edit: Some("toggle-row".into()),
            }),
        },
        // 3: hint
        Node {
            widget: Widget::Text("Click a note to edit it and select its feature; double-click to show or hide it. \" | \" is a line break.".into()),
        },
        // 4: the selected note's text
        Node {
            widget: Widget::Form(FormSpec {
                bind: "/sel".into(),
                fields: vec![Field {
                    key: "text".into(),
                    label: "Text".into(),
                    kind: FieldKind::Text,
                    choices: vec![],
                    on_change: Some("set-text".into()),
                }],
            }),
        },
        // 5: a blank line so the text field's bottom edge clears the panel edge
        Node { widget: Widget::Text(NO_LABEL.into()) },
    ];
    Declarations {
        ui_version: 1,
        panels: vec![PanelSpec {
            id: PANEL.into(),
            title: "Notes".into(),
            zones: vec![DockZone::Bottom, DockZone::Right, DockZone::Left],
            layout: Layout { root: 0, nodes },
        }],
        workspaces: vec![],
    }
}

// ---------- talking to the app ----------

fn call(command: &str, args: Json) -> Result<Json, PluginError> {
    let reply = run(command, &args.to_string())?;
    serde_json::from_str(&reply).map_err(|e| {
        PluginError::CommandFailed(CommandFailure {
            command: command.into(),
            reason: format!("unreadable reply: {e}"),
        })
    })
}

struct Note {
    id: i64,
    text: String,
    hidden: bool,
    anchor: [f64; 3],
}

fn notes() -> Result<Vec<Note>, PluginError> {
    let listed = call("note.list", json!({}))?;
    Ok(listed["notes"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|n| {
                    Some(Note {
                        id: n["id"].as_i64()?,
                        text: n["text"].as_str().unwrap_or("").to_string(),
                        hidden: n["hidden"].as_bool().unwrap_or(false),
                        anchor: [0, 1, 2].map(|i| n["anchor"][i].as_f64().unwrap_or(0.0)),
                    })
                })
                .collect()
        })
        .unwrap_or_default())
}

fn set_hidden(id: i64, hidden: bool) -> Result<(), PluginError> {
    call("note.update", json!({ "note": id, "hidden": hidden })).map(|_| ())
}

// ---------- note -> feature ----------

/// Every body name in the design (all components).
fn body_names() -> Result<Vec<String>, PluginError> {
    let listed = call("component.list", json!({ "compact": true, "bodies": true }))?;
    let mut names = Vec::new();
    for c in listed["components"].as_array().into_iter().flatten() {
        for b in c["bodies"].as_array().into_iter().flatten() {
            if let Some(s) = b.as_str() {
                names.push(s.to_string());
            }
        }
    }
    Ok(names)
}

/// The face at (or nearest along the axes to) the anchor, as a select.set item.
fn face_at(anchor: [f64; 3]) -> Result<Option<Json>, PluginError> {
    const DIRS: [[f64; 3]; 6] = [[1., 0., 0.], [-1., 0., 0.], [0., 1., 0.], [0., -1., 0.], [0., 0., 1.], [0., 0., -1.]];
    let first_hit = |h: &&Json| h["body"].is_string() && h["face"].is_i64();
    let depth = |h: &Json| h["depth"].as_f64().unwrap_or(f64::MAX);
    // 1. The face exactly at the anchor: rays starting half a millimetre short of it, along
    //    each axis, meet it at depth 0.5. Exact where two bodies' faces are a few mm apart.
    const BACK: f64 = 0.5;
    let rays: Vec<Json> = DIRS
        .iter()
        .map(|d| json!({ "origin": [anchor[0] - BACK * d[0], anchor[1] - BACK * d[1], anchor[2] - BACK * d[2]], "dir": d }))
        .collect();
    let picked = call("view.pick", json!({ "rays": rays }))?;
    let exact = picked["hits"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(first_hit)
        .filter(|h| (depth(h) - BACK).abs() < 0.25)
        .min_by(|a, b| (depth(a) - BACK).abs().total_cmp(&(depth(b) - BACK).abs()));
    if let Some(h) = exact {
        return Ok(Some(json!({ "type": "face", "body": h["body"], "index": h["face"] })));
    }
    // 2. Otherwise the nearest face met by a ray from the anchor along the axes and the
    //    diagonals: catches an anchor in a hole's mouth, on an edge, or left in space when
    //    the geometry under it changed (a shell, a cut). Only rays here: a command that
    //    fails (select.set at a point with no face) fails the whole run, even when the
    //    plugin carries on, so nothing below may fail for a missing face.
    let mut dirs: Vec<[f64; 3]> = Vec::new();
    for x in -1..=1 {
        for y in -1..=1 {
            for z in -1..=1 {
                if (x, y, z) != (0, 0, 0) {
                    let n = ((x * x + y * y + z * z) as f64).sqrt();
                    dirs.push([x as f64 / n, y as f64 / n, z as f64 / n]);
                }
            }
        }
    }
    let rays: Vec<Json> = dirs.iter().map(|d| json!({ "origin": anchor, "dir": d })).collect();
    let picked = call("view.pick", json!({ "rays": rays }))?;
    let nearest = picked["hits"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(first_hit)
        .min_by(|a, b| depth(a).total_cmp(&depth(b)));
    Ok(nearest.map(|h| json!({ "type": "face", "body": h["body"], "index": h["face"] })))
}

/// The feature a face name starts with: "F20:cbore:base" -> 20.
fn feature_of(face_name: &str) -> Option<i64> {
    let digits: String = face_name.strip_prefix('F')?.chars().take_while(|c| c.is_ascii_digit()).collect();
    digits.parse().ok()
}

/// Select the feature behind a note, replacing whatever was selected: the face at its
/// anchor names the feature ("F20:cbore:base"), and every face of every body whose name
/// starts with that feature is selected with it, so the whole feature lights up. When
/// the face's name carries no feature, the face alone is selected; with no face near the
/// anchor, the selection is just cleared.
fn select_feature(anchor: [f64; 3]) -> Result<(), PluginError> {
    call("select.set", json!({ "items": [] }))?;
    let Some(face) = face_at(anchor)? else { return Ok(()) };
    call("select.set", json!({ "items": [face.clone()] }))?;
    let sel = call("selection.get", json!({ "detail": true }))?;
    let Some(id) = sel["items"][0]["name"].as_str().and_then(feature_of) else { return Ok(()) };
    let mut items = vec![json!({ "type": "feature", "id": id })];
    for body in body_names()? {
        let Ok(listed) = call("model.faces", json!({ "body": body })) else { continue };
        for f in listed["faces"].as_array().into_iter().flatten() {
            if f["name"].as_str().and_then(feature_of) == Some(id) {
                if let Some(index) = f["index"].as_i64() {
                    items.push(json!({ "type": "face", "body": body, "index": index }));
                }
            }
        }
    }
    if items.len() == 1 {
        items.push(face); // no face lists the feature by name: keep the picked one lit
    }
    call("select.set", json!({ "items": items }))?;
    Ok(())
}

// ---------- remembered selection (per user, outside the design) ----------

/// The picked note, remembered between calls (each call is a fresh instance).
/// It is kept with the design's session identity and this build's id, so a
/// design opened again, another tab, or a newly installed build starts with
/// nothing picked.
fn selected() -> Option<i64> {
    // Stored as JSON (user storage only takes JSON): {"scope": "...", "note": 12}.
    // Anything else, such as an older build's bare number, counts as nothing picked.
    let saved: Json = serde_json::from_str(&user_storage::get("selected").ok().flatten()?).ok()?;
    (saved["scope"].as_str()? == selection_scope()).then(|| saved["note"].as_i64()).flatten()
}

fn remember(id: Option<i64>) -> Result<(), PluginError> {
    match id {
        Some(id) => user_storage::set("selected", &json!({ "scope": selection_scope(), "note": id }).to_string()),
        None => user_storage::remove("selected").map(|_| ()),
    }
}

fn selection_scope() -> String {
    let doc = design_state::get_token()
        .ok()
        .and_then(|token| serde_json::from_str::<Json>(&token).ok())
        .and_then(|token| token["document_id"].as_str().map(str::to_owned))
        .unwrap_or_default();
    format!("{}/{doc}", env!("NOTES_BUILD_ID"))
}

// ---------- filling the panel ----------

fn datum(path: String, value: Value) -> Datum {
    Datum { path, value }
}

fn publish(clear: bool) -> Result<(), PluginError> {
    let mut notes = notes()?;
    // A to Z by the first 10 characters, ignoring case; equal keys keep id order.
    notes.sort_by_cached_key(|n| (n.text.chars().take(10).collect::<String>().to_lowercase(), n.id));
    let sel = selected();
    let mut data = Vec::with_capacity(notes.len() * 3 + 2);
    for (i, n) in notes.iter().enumerate() {
        let mut lines = n.text.lines();
        let first = lines.next().unwrap_or("").to_string();
        let more = if lines.next().is_some() { " …" } else { "" };
        let mark = if n.hidden { HIDDEN } else { EYE };
        data.push(datum(format!("/notes/{i}/id"), Value::Text(n.id.to_string())));
        data.push(datum(format!("/notes/{i}/note"), Value::Text(format!("{mark}   {first}{more}"))));
    }
    match sel.and_then(|id| notes.iter().find(|n| n.id == id)) {
        Some(n) => {
            data.push(datum("/sel/text".into(), Value::Text(n.text.replace('\n', BREAK))));
        }
        None => {
            data.push(datum("/sel/text".into(), Value::Text(String::new())));
        }
    }
    // The design-change listener may not clear the panel (the host refuses
    // clear-data there); it just overwrites the rows. Button clicks can clear.
    if clear {
        ui::clear_data(PANEL)?;
    }
    ui::set_data(PANEL, &data)
}

// ---------- reading panel events ----------

/// The event's `row` (the picked table row's id), if any.
fn event_row(params: &Json) -> Option<i64> {
    let row = &params["row"];
    row.as_i64()
        .or_else(|| row.as_str().and_then(|s| s.split(',').next()?.trim().parse().ok()))
}

/// The event's new value, whatever shape the host sends it in.
fn event_value(params: &Json) -> Json {
    let v = &params["value"];
    if let Some(obj) = v.as_object() {
        for key in ["text", "flag", "number", "integer"] {
            if let Some(inner) = obj.get(key) {
                return inner.clone();
            }
        }
        if obj.len() == 1 {
            return obj.values().next().cloned().unwrap_or(Json::Null);
        }
    }
    v.clone()
}

fn invalid(field: &str, reason: &str) -> PluginError {
    PluginError::InvalidInput(craft::plugin::types::FieldFailure {
        field: field.into(),
        reason: reason.into(),
    })
}

// ---------- entries ----------

impl entry::Guest for NotesPanel {
    fn execute(entry: String, params: String) -> Result<String, PluginError> {
        let params: Json = serde_json::from_str(&params).unwrap_or(Json::Null);
        match entry.as_str() {
            "open-panel" => {
                ui::show_panel(PANEL, true)?;
                remember(None)?; // open with nothing picked and an empty text field
            }
            // design-change listener (read-only): refill without clearing
            "refresh" => {
                publish(false)?;
                return Ok(json!({ "ok": true }).to_string());
            }
            "reload" => {}
            // single click on a row: remember it and select its feature in the design
            "select" => {
                let id = event_row(&params);
                remember(id)?;
                if let Some(note) = id.and_then(|id| notes().ok()?.into_iter().find(|n| n.id == id)) {
                    select_feature(note.anchor)?;
                }
            }
            // toolbar eye: hide everything if anything shows, else show everything
            "toggle-all" => {
                let all = notes()?;
                let hide = all.iter().any(|n| !n.hidden);
                for n in all.iter().filter(|n| n.hidden != hide) {
                    set_hidden(n.id, hide)?;
                }
            }
            // double-click on a row: flip that note
            "toggle-row" => {
                let id = event_row(&params)
                    .or_else(selected)
                    .ok_or_else(|| invalid("row", "double-click a note in the table"))?;
                let note = notes()?
                    .into_iter()
                    .find(|n| n.id == id)
                    .ok_or_else(|| invalid("row", "that note no longer exists"))?;
                set_hidden(id, !note.hidden)?;
                remember(Some(id))?;
            }
            "add" => {
                let reply = call("note.add", json!({ "text": "New note" }))?;
                remember(reply["note"].as_i64())?;
            }
            "delete" => {
                let id = event_row(&params)
                    .or_else(selected)
                    .ok_or_else(|| invalid("row", "pick a note in the table first"))?;
                call("note.delete", json!({ "note": id }))?;
                remember(None)?;
            }
            "set-text" => {
                let id = selected().ok_or_else(|| invalid("text", "pick a note in the table first"))?;
                let text = event_value(&params).as_str().unwrap_or("").replace(BREAK, "\n");
                let text = if text.trim().is_empty() { "(empty)".to_string() } else { text };
                call("note.update", json!({ "note": id, "text": text }))?;
            }
            other => return Err(invalid("entry", &format!("unknown entry {other}"))),
        }
        publish(true)?;
        Ok(json!({ "ok": true }).to_string())
    }
}

impl ui_provider::Guest for NotesPanel {
    fn describe() -> Declarations {
        declarations()
    }
    fn on_event(_event: UiEvent) -> Result<(), PluginError> {
        Ok(()) // the named entry does the work
    }
    fn on_enter(_workspace: String) -> Result<(), PluginError> {
        Ok(())
    }
    fn on_exit(_workspace: String) -> Result<(), PluginError> {
        Ok(())
    }
}

export!(NotesPanel);
