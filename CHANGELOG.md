# Changelog

Mermarch follows semantic versioning. Until 1.0, a minor version can change the language or how drawings look, and the notes say when.

## Unreleased

- 381 more built-in icons, 401 in all, for cloud, networks, data, AI, security, delivery, equipment, transport, business systems and people's roles. Use one by name, as in `icon vault`. The docs have a page of them, and `mermarch icons` lists the names.
- A new worked example draws how Mermarch is tested and released.
- 43 built-in kinds have a better icon, so drawings that use them change a little. `secret` is hidden characters, not a key, and `firewall` is a wall, not a shield. To keep an old one, set it for the kind, as in `style secret { icon key }`.
- `look icon` draws the icon without a box, for overviews and network drawings.
- `product "PostgreSQL"` says what something is made with, on an element or on a kind of your own. It shows before the detail. A property of your own kind can no longer be called `product`.
- A tenth view, `concepts`, draws what the business deals with, for people who don't read tables. `customer -[places "one to many"]-> order` says how two entities relate, `entity trade : customer` makes one a kind of another, and `domain` groups them.
- `check` compares those ideas with the tables. It warns about an entity no table holds, and about "many" where a table only has room for one.
- Rules can list entities with `every entity`, and ask a dataset for its `entities`.
- `mermarch table relationships` is new, `diff` covers relationships, and editors complete, find and rename entities in arrows.
- An arrow between two entities used to draw two plain boxes. It's now a relationship, and an arrow from an entity to anything else is an error.
- `eject` writes out the entities, terms and classes a pattern made. It used to leave them out without saying so.
- Programs and the browser package no longer carry the folder paths of the machine that built them. Building from source now needs Rust 1.101.
- Some files that used to pass now fail, because they gave a wrong answer without saying so:
  - A setting written twice in one block is an error. The last one used to win.
  - A property of your own kind can't be called `name`, `path`, `kind`, `parent`, `inside`, `tags` or `columns`.
  - Comparing a status, tone, layer or `one_of` property with a word it can never be is an error.
- Rules read more of the design correctly. `true` equals `yes`, an element with no status is `live`, `has` sees ordinary settings and columns, a line to a container counts for what's in it, versions compare part by part, and negative numbers and units such as `0.7s` and `700ms` compare as they should.
- A second `class`, `values` or `masks` line on a column adds to the first.
- `diff` reports changes to rules, waivers, controls and patterns.
- A requirement stays open until a decision is about it. A decision about something else on the same database used to hide it.
- An environment can replace what a decision chose, and `check` warns when an environment leaves out a column's source.
- Files from other people are safer to open:
  - Containers nested 20 deep or more no longer take minutes. Fonts, pictures, views and lines that would use up memory or time are left out or refused, with a message.
  - `mermarch md` replaces a link in its pictures folder and doesn't write through it. A `diagrams` folder that's a link has to be named with `--assets`.
  - In the pandoc filter, drawings can't add raw TeX or HTML to a document, and `dir` has to be a folder below the document's.
  - The language server reads included files only from the drawing's folder, as the other commands do.
  - `embed.js` asks only the page's own folder for files.
- PNG export is about three times as fast, takes a tenth of the memory for a large drawing, and makes files about a quarter smaller.
- Access lists every way a person gets in, not only the shortest.
- `mermarch fmt` takes only `.mermarch` files. It used to rewrite any file you named, and could wreck a Markdown one. `-o` now writes the result there and leaves the original alone.
- More files that used to pass now fail, because they said something other than what they seemed to:
  - A setting written with a colon, as in `owner: finance`, was read as a column. It's an error, unless the word after the colon is a type of data.
  - A comma before another setting, as in `tag web, owner "Shop team"`, made the setting's name a value.
  - A record with the same field twice is an error, and `let`, `for` and `given` refuse names such as `yes`, `not` and `2x`.
- `{order-id}`, `{ n }` and names in any script are filled in when they're in text. `{n + 1}` and `{count(x)}` still show as typed, and now there's a warning.
- An arrow can start or end a line, so a long chain fits over several.
- Signs and words from Mermaid and other tools, such as `-->`, `subgraph`, `&&` and curly quotes, get a message that says what to write.
- Problems come in reading order, one mistake sets off fewer of them, and short names no longer get far-fetched suggestions.
- `check` judges a theme file as a theme, and passes a file that holds only kinds, types or modules.
- `mermarch md` warns about a misspelt block attribute, and the pandoc filter now follows `view`.
- `explain` and `diff` show an arrow as it's written, and `diff` writes volumes the way people do.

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
