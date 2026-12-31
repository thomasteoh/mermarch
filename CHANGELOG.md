# Changelog

Mermarch follows semantic versioning. Until 1.0, a minor version can change the language or how drawings look, and the notes say when.

## Unreleased

### New

- `mermarch render --standalone` makes a picture for a slide, a poster or an email, with the title above it, a caption and footer below, and a border. `caption`, `footer` and `border` go in the file beside `title`.
- `legend right` moves the legend to the `top`, `left` or `right`, or takes it out with `none`. `--legend` does it for one picture.
- `render` takes `--size` (`a4`, `1600x900`, `160mm`), `--density` for the dots per inch of a PNG, `--background` for a see-through or coloured page, and `--text outlines` for a PDF whose letters are shapes.
- A theme can set `background none`, and a `frame` with the colour, width, corners and margin of a standalone picture.
- A PDF's properties give its title and caption.
- 381 more built-in icons, 401 in all, for cloud, networks, data, AI, security, delivery, equipment, transport, business systems and people's roles. Use one by name, as in `icon vault`. The docs have a page of them, and `mermarch icons` lists the names.
- `look icon` draws the icon without a box, for overviews and network drawings.
- `product "PostgreSQL"` says what something is made with, on an element or on a kind of your own. It shows before the detail. A property of your own kind can no longer be called `product`.
- A tenth view, `concepts`, draws what the business deals with, for people who don't read tables. `customer -[places "one to many"]-> order` says how two entities relate, `entity trade : customer` makes one a kind of another, and `domain` groups them.
- `check` compares those ideas with the tables. It warns about an entity no table holds, and about "many" where a table only has room for one.
- Rules can list entities with `every entity`, and ask a dataset for its `entities`.
- `mermarch table relationships` is new, `diff` covers relationships, and editors complete, find and rename entities in arrows.
- A new worked example draws how Mermarch is tested and released.
- `depth all`, `only all`, `show none` and `follow none` undo what a file or an included file asks for. A view with `use` can name elements its environment adds.
- An arrow can start or end a line, so a long chain fits over several.
- An option of a decision can be one word in quotes, such as `choose "Snowflake"`.

- On the interactive page, each column in the details opens to show its definition and owner, its class, what it comes from and what uses it. Picking one lights up its path and names the column on each card. The address keeps it, and Find takes `clean.amount`.
- A data line's tooltip lists the columns that go along it, as in `email → buyer, sha256`.
- `note "Rounded to cents"` on a column says what it holds. It's in the details, the table of columns, `diff` and rules.
- `-o -` writes to standard output. It used to make a file called `-`.

### Files that may now fail or draw differently

- `trace daily.total up` with `show columns` now lists only the columns on the way, with lines from column to column. It used to list every column of each table.
- `caption`, `footer`, `border` and `legend` are settings of a drawing now, so a plain `box` can no longer have a property with one of those names. A kind of your own still can.
- Some files that used to pass now fail, because they gave a wrong answer without saying so:
  - A setting written twice in one block is an error. The last one used to win.
  - A property of your own kind can't be called `name`, `path`, `kind`, `parent`, `inside`, `tags` or `columns`.
  - Comparing a status, tone, layer or `one_of` property with a word it can never be is an error.
- More mistakes are now errors, because the result was wrong or a line did nothing:
  - A drawing's setting, a connection's or a rule's given twice in one block. The file you draw still wins over the files it includes.
  - Text that looks like a value, such as `owner web.owner`, `n-1`, `l[0]`, or a `let` used above the line that sets it.
  - `site -> office` when only `site[north]` exists, a file included into two containers, and `given` inside a loop or test.
- These are errors now, because one of the lines did nothing: a setting twice in a `style`, `theme`, `interact` or `view` block, a style for a status, tone or layer that doesn't exist, `use` inside an environment, `as board` in a file without `columns`, and a needed property given as `""`.
- More files that used to pass now fail, because they said something other than what they seemed to:
  - A setting written with a colon, as in `owner: finance`, was read as a column. It's an error, unless the word after the colon is a type of data.
  - A comma before another setting, as in `tag web, owner "Shop team"`, made the setting's name a value.
  - A record with the same field twice is an error, and `let`, `for` and `given` refuse names such as `yes`, `not` and `2x`.
- An arrow between two entities used to draw two plain boxes. It's now a relationship, and an arrow from an entity to anything else is an error.
- `{order-id}`, `{ n }` and names in any script are filled in when they're in text. `{n + 1}` and `{count(x)}` still show as typed, and now there's a warning.
- Names in rules and patterns mean elements. `for w in [web, api]`, `d != core.trips`, `web.owner` and `d governed_by policy1` used to be read as plain text, so the rule failed or quietly passed.
- Rules are checked before they run. A left-off variable (`where tone == gold`), a name that isn't there and a setting that can't exist are errors, even when nothing matches yet. A class or tag that nothing has is a warning.
- A setting that nobody gave equals `""`, `has` sees every setting, and `No` and `TRUE` mean `no` and `true`.
- A variable that holds an element's name works in arrows and wherever an element is needed. It used to draw a new box named after the variable.
- Data and classes:
  - A class on an element now covers every column that doesn't mask it. Putting a class on one column used to take the element's class off the others.
  - A type's classes add to the column's own. The column's used to replace them. A class on a column that also masks it is an error.
  - `null no` means a column is never empty. It used to draw as one that can be.
  - An environment can change a column: write it again inside `extend` with what differs.
  - A column that comes from itself is an error, often because its dataset has the same name as the source. Listing a name twice in `from`, `grain` or `class` is one too, and so are a column and an element with one name.
  - Formulas match the whole path of a table, or its `meta`, and know quoted names, casts, and columns called `day` or `order`. `check` warns about an unknown table, and about a column that two sources have.
  - A metric whose formula names all its columns no longer gets the classes of the others.
  - `trace` and `impact` list columns that might be touched after `perhaps`, and as `maybe` in JSON. They used to be left out.
  - The table of columns also says which are keys, balances and watermarks, and a metric is built only from data, not from people or rules.
  - An entity with a key such as `id` is found in a table only when one table has it. `grain` can name an entity whose key is in the table.
  - Mistakes in a `type` nobody uses are reported, and so is a type name close to one of yours.
  - `-["one to many"]->` between entities says how many, and asks for a verb.
  - `check` warns about `<->` on a relation that goes one way, and about a property with the name of a relation, such as `stores`.
- Named views and environments keep to themselves:
  - `layout` in a named view arranges that view only. It used to change every drawing in the file.
  - `theme` in a view starts without the changes the file makes to its own theme.
  - An environment that removes everything in `only` is an error. It used to draw the whole design. One that removes what a view is about no longer stops the other views.
  - `focus` beside `view flow` or `as flow` is a focus view. It used to do nothing.
- 43 built-in kinds have a better icon, so drawings that use them change a little. `secret` is hidden characters, not a key, and `firewall` is a wall, not a shield. To keep an old one, set it for the kind, as in `style secret { icon key }`.
- `mermarch fmt` takes only `.mermarch` files. It used to rewrite any file you named, and could wreck a Markdown one. `-o` now writes the result there and leaves the original alone.

### Rules, data and access

- Rules see roles inside roles. `granted_to`, `grants`, `members` and `member_of` used to stop after one step, so a rule could miss someone who got in through a second role. People inside a team's braces count as its members too.
- A waiver on a container covers only problems about something inside it. It used to excuse anything the rule had matched alongside.
- A rule whose first `for` line matches nothing gets a warning, `W814`.
- Rules read more of the design correctly. `true` equals `yes`, an element with no status is `live`, `has` sees ordinary settings and columns, a line to a container counts for what's in it, versions compare part by part, and negative numbers and units such as `0.7s` and `700ms` compare as they should.
- A second `class`, `values` or `masks` line on a column adds to the first.
- `diff` reports changes to rules, waivers, controls and patterns.
- A requirement stays open until a decision is about it. A decision about something else on the same database used to hide it.
- An environment can replace what a decision chose, and `check` warns when an environment leaves out a column's source.
- Access lists every way a person gets in, not only the shortest.

### Messages and commands

- `check` looks at every named view, and at environments that aren't in use, for wrong names, settings and themes. It used to read only the file's own drawing.
- A short name such as `db` gets a warning when it's new and the same name is in a container, or differs only in capitals. A module that uses a name from outside it is told how to pass it in.
- New warnings for a style that nothing uses, `focus` beside another type of view, settings that leave nothing to draw, `layout` on an element that holds nothing, and a `depth` that hides tables or terms.
- Problems with a style, an icon or a theme point at the line that set it.
- Signs and words from Mermaid and other tools, such as `-->`, `subgraph`, `&&` and curly quotes, get a message that says what to write.
- Problems come in reading order, one mistake sets off fewer of them, and short names no longer get far-fetched suggestions.
- `check` judges a theme file as a theme, and passes a file that holds only kinds, types or modules.
- `mermarch md` warns about a misspelt block attribute, and the pandoc filter now follows `view`.
- `explain` and `diff` show an arrow as it's written, and `diff` writes volumes the way people do.
- `eject` writes out the entities, terms and classes a pattern made. It used to leave them out without saying so.

### Drawing

- `style status live` also matches elements with no status, as rules do.
- An `only` in an environment, or in a file that includes others, replaces the earlier one. They used to add up.
- PNG export is about three times as fast, takes a tenth of the memory for a large drawing, and makes files about a quarter smaller.
- In the entities and meaning views, the cards for entities and terms no longer copy the colours of the first table. `style entity` and `style term` set them.
- `style containers` also colours a container that `depth` or `focus` draws as a card, and an `icon` in a style takes the place of one from a kind of your own.
- `owner ""` and `domain ""` on an element clear what its container hands down.
- `view meaning` draws a file that holds only terms.
- Arrows treat a kind built on `group` as they do a group, so they don't guess a relation or warn about its ends.

### Safety and building

- Files from other people are safer to open:
  - Containers nested 20 deep or more no longer take minutes. Fonts, pictures, views and lines that would use up memory or time are left out or refused, with a message.
  - `mermarch md` replaces a link in its pictures folder and doesn't write through it. A `diagrams` folder that's a link has to be named with `--assets`.
  - In the pandoc filter, drawings can't add raw TeX or HTML to a document, and `dir` has to be a folder below the document's.
  - The language server reads included files only from the drawing's folder, as the other commands do.
  - `embed.js` asks only the page's own folder for files.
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
