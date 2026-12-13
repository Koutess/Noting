# Noting

A tiny offline notepad with tabs. Free, open-source, no accounts, no telemetry, **no network calls**.

## Features

- Tabs, session restore, recent files
- Find & replace, bookmarks, case transforms, sort/dedupe/trim lines
- Auto-indent, auto-close brackets, typewriter mode
- Dark / light theme, five accent presets, adjustable font size
- Welcome screen with recent file cards
- Portable mode: drop `portable.txt` next to the exe → settings go to `./data/`

## Build

```bash
cargo build --release
