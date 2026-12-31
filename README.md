<picture>
  <source media="(prefers-color-scheme: dark)" srcset="brand/logo-dark.svg">
  <img src="brand/logo.svg" alt="Mermarch" height="56">
</picture>

Architecture diagrams as code. You describe a system once, as text. Mermarch draws it ten ways, follows its data from source to report, and checks the design against your rules.

**[Documentation](https://thomasteoh.github.io/mermarch/docs/start.html)** · **[Playground](https://thomasteoh.github.io/mermarch/play/index.html)** · **[Releases](https://github.com/thomasteoh/mermarch/releases)** · **[Worked examples](https://thomasteoh.github.io/mermarch/docs/examples.html)**

![A customer uses a web shop, whose orders feed a sales report](samples/readme.svg)

## Quickstart

**1. Get Mermarch.** On Linux or macOS:

```sh
curl -fsSL https://thomasteoh.github.io/mermarch/install.sh | sh
```

On Windows, download the zip from [Releases](https://github.com/thomasteoh/mermarch/releases). To try it with nothing to download, use the [playground](https://thomasteoh.github.io/mermarch/play/index.html).

**2. Save this as `orders.mermarch`.** It's the drawing above.

```mermarch
title "Orders"
direction right

customer = person "Customer"
shop = group "Shop" {
  web = app "Web shop"
  api = service "Orders API"
  db = database "Orders"
  web -> api -[writes]-> db
}
sales = report "Sales report"

customer -> shop.web
shop.db -[data]-> sales "Nightly"
```

**3. Draw it.**

```sh
mermarch render orders.mermarch -o orders.svg
```

Change `.svg` to `.png`, `.pdf` or `.html` for another format. The HTML is one offline page that people can search and click through.

For a slide or a poster, add `--standalone --size 1600x900` to get the title, caption, footer and a border. See [pictures that stand alone](https://thomasteoh.github.io/mermarch/docs/standalone.html).

**4. Keep it open while you edit.** This redraws in your browser each time you save:

```sh
mermarch serve orders.mermarch
```

The [tutorial](https://thomasteoh.github.io/mermarch/docs/tutorial.html) carries on from here.

## Run it without installing

| Way | What you get | Good for |
|---|---|---|
| [Playground](https://thomasteoh.github.io/mermarch/play/index.html) | The editor, in your browser | A quick try |
| Portable page | The same editor as one HTML file of about 3 MB. Double-click to open it. It works offline | A locked-down computer |
| Portable program | One file, with no installer and nothing else to download | A USB stick, a build server, a container |

The portable page and the programs are on the [Releases](https://github.com/thomasteoh/mermarch/releases) page. On Linux or macOS, this puts the program in the current folder and touches nothing else:

```sh
curl -fsSL https://thomasteoh.github.io/mermarch/install.sh | MERMARCH_DIR=. sh
./mermarch version
```

The Linux program carries its own C library, so it runs on any distribution, including Alpine.

## What it does

- **Ten views of one file.** Flow, layers, map, board, focus, concepts, entities, matrix, transit and meaning. You write no coordinates.
- **Real language features.** Loops, modules, includes, your own kinds, and environments such as dev and prod.
- **Data lineage by column.** Mark a column as personal data, and Mermarch reports every place it ends up.
- **Rules that fail a build.** Write "every dataset has an owner" as a rule, and `mermarch check` exits with an error when one doesn't.
- **Recorded decisions.** Link a requirement to the decision that met it and the parts that carry it out.
- **The same bytes every time.** A drawing only changes in Git when the design does.

This rule finds a table nobody owns:

```
$ mermarch check rules.mermarch
rules.mermarch:4: Stock has no owner, which breaks the rule `owned` [E810]
```

## Put drawings in a website

Add one script, and every `mermarch` block on the page is drawn in the reader's browser:

```html
<script type="module" src="https://thomasteoh.github.io/mermarch/js/embed.js"></script>

<pre class="mermarch">
shop = app "Web shop"
shop -> orders
</pre>

<mermarch-diagram src="platform.mermarch" view="layers" interactive></mermarch-diagram>
```

`interactive` gives readers the page with search, tracing and hover effects. See [drawings on your own site](https://thomasteoh.github.io/mermarch/docs/embed.html) for fixed versions and hosting it yourself.

## Put drawings in documents

Write a `mermarch` block in Markdown, and the pandoc filter draws it in PDF, Word and HTML. `mermarch md` does the same for plain Markdown, and `--format mermaid` writes a Mermaid flowchart. See [documents](https://thomasteoh.github.io/mermarch/docs/documents.html).

## Use it with an AI agent

`mermarch guide` prints the whole language on one page, about 3,500 tokens. Add this line to your agent's instructions, such as `AGENTS.md` or `CLAUDE.md`:

```
Before writing a .mermarch file, run `mermarch guide`. After each change, run `mermarch check FILE --json` and fix what it reports.
```

`mermarch mcp` is a server that lets an agent query and trace your designs. It can't write files. See [AI agents](https://thomasteoh.github.io/mermarch/docs/agents.html).

## In this repository

| Folder | What's there |
|---|---|
| `rust` | The program, the browser package and the pandoc filter |
| `docs` | The documentation |
| `examples` | Files to start from. `governed.mermarch` uses most of the language |
| `icons` | The built-in icons, one SVG file each |
| `samples` | The drawing at the top of this page |
| `site`, `ci`, `brand` | The website, the release scripts and the logo |

[CONTRIBUTING.md](CONTRIBUTING.md) covers building and testing. [RELEASING.md](RELEASING.md) covers releases.

## Licence

[MIT](LICENSE). The other software and fonts inside Mermarch keep their own licences, which each release lists in `THIRD-PARTY.html`. The ELK layout engine is under the Eclipse Public License 2.0.
