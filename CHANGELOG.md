# Changelog

Mermarch follows semantic versioning. Until 1.0, a minor version can change the language or how drawings look, and the notes say when.

## Unreleased

- Programs and the browser package no longer carry the folder paths of the machine that built them. Building from source now needs Rust 1.101.

## 0.2.0, 2026-12-29

- Mermarch is now under the MIT licence.
- `embed.js` draws the `mermarch` blocks of any web page with one script tag, still or interactive.
- A portable page: the editor as one HTML file that works offline. The playground also opens files, and saves PNG and interactive pages.
- The Linux programs run on any distribution, with nothing else installed.
- `mermarch guide` prints the language on one page for AI agents, and `mermarch mcp` has it as a tool.
- The browser package can make the interactive page, with `page()`.
- Windows is tested like the other systems, and is no longer experimental.
- On Windows, editors now match a file that isn't saved yet to its folder, and messages write paths with `/`.

## 0.1.0

The first release.

- One text model, drawn nine ways: flow, board, layers, map, focus, entities, matrix, transit and meaning.
- SVG, PNG, PDF, Mermaid and an interactive offline page.
- Diagrams in Markdown, through a pandoc filter or `mermarch md`.
- Loops, modules, typed kinds and environments.
- Column lineage, personal data tracking, business terms and metrics.
- Requirements, patterns, decisions, rules, waivers, controls and access.
- Themes and styles as code.
- Live preview, a formatter, a language server and a read-only server for AI agents.
- A browser and Node package.

Known limits: Windows is experimental, and macOS programs aren't signed.
