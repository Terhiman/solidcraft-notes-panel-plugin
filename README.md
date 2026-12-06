# Notes Manager for SolidCraft

A docked **Notes** panel for [SolidCraft](https://github.com/tangency-labs/solidcraft) that lists every note in the open design and lets you show, hide, add, edit and delete them without hunting for them in the viewport.

![The Notes panel docked in SolidCraft over a design, with a note picked and its text in the edit box](img/NotesPanel2.png)

## Features

- **One list of all notes,** sorted A to Z by their first 10 characters (case ignored). Each row shows the note's first line, with ● for a shown note and ○ for a hidden one.
- **Click a note** to edit its text in the box below the list. SolidCraft also selects the feature the note points at. When that feature has several faces (a hole, a pocket, a groove), they are all highlighted. If the note's anchor isn't on a face, the nearest face is used.
- **Double-click a note** to show or hide it.
- **Toolbar:** refresh the list, show or hide every note, add a note, delete the picked note.
- **Multi-line notes:** a line break shows as ` | ` in the text box. Type ` | ` to start a new line.
- The list follows the design: edits, undo and redo, and switching tabs refresh it.

## Requirements

SolidCraft **0.54.1** or later.

## Install

1. Download `notes-panel.zip` from this repository's **Releases** page.
2. In SolidCraft, open **File › Plugins…** and install the zip. If an older copy is installed, choose to replace it.
3. Click **Notes Manager** in the Plugins group on the Model ribbon tab, then **Run**. The Notes panel opens docked. You can move it to the left, right or bottom.

Plugin entries in SolidCraft always open a dialog first. For this plugin, Run just opens the panel. Once it's docked, it stays open.

## Known limitations

These come from SolidCraft's plugin system, not this plugin:

- **Empty list after installing.** If the panel was open when you installed or updated the plugin, SolidCraft redraws it empty and doesn't run any plugin code. Click the refresh button, make any edit, or switch tabs to fill it.
- **Panel height.** Plugin panels size to their content, so the panel may not resize vertically.
- **Row highlight after reinstalling.** SolidCraft remembers the highlighted row. Until SolidCraft restarts, a row may stay highlighted after a reinstall, even though nothing is picked.
- **Off-centre icons.** SolidCraft leaves room for a label next to each toolbar icon, so the icons sit slightly left of centre.
- **Notes aren't attached to features.** A note's anchor is a fixed point in the design. Clicking a note selects the face found at that point. If the geometry under a note changes (a shell, a cut, a moved feature), clicking the note selects the nearest face instead, which may belong to a different feature.

## Building from source

You need:

- Rust, with the `wasm32-unknown-unknown` target (`rustup target add wasm32-unknown-unknown`)
- [`wasm-tools`](https://github.com/bytecodealliance/wasm-tools) (`cargo install wasm-tools`)

Then on Windows:

```powershell
.\build.ps1
```

This writes `dist\notes-panel.zip`. To check the package, run `solidcraft-cli plugin check dist\notes-panel.zip`.

`wit/plugin.wit` is SolidCraft's plugin interface (`craft:plugin@0.2.0`), copied from the SolidCraft repository at tag `v0.54.1` (MIT or Apache-2.0).

### Toolbar icons

The toolbar uses the plugin's own SVGs in `icons/`. A toolbar button can only use an icon SolidCraft has already loaded. SolidCraft loads a plugin's SVG only when an entry names it with `x-solidcraft-icon`, and stores it under the name:

```
plugin:<plugin id>:<path>:<16-hex hash of the file's exact text>
```

If you change an SVG, work out its new name with `tools/iconhash.rs` and update it in both `plugin.json` and `src/lib.rs`:

```powershell
rustc -O tools/iconhash.rs -o target/iconhash.exe
target/iconhash.exe notes-panel icons/plus.svg icons/plus.svg
```

`.gitattributes` keeps the SVGs byte-for-byte, so a checkout on Windows doesn't change their line endings, and with them their names.

## Licence

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT licence ([LICENSE-MIT](LICENSE-MIT))

at your option.

Notes Manager is an independent plugin and isn't affiliated with the SolidCraft project.
