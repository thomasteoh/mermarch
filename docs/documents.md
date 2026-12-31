# Diagrams in documents

Write a drawing as a block in a Markdown file, and it's drawn when the document builds, as a PDF, a web page, Word, slides or plain Markdown.

This is a drawing in a Markdown file:

````markdown
The web shop keeps every order.

```mermarch
direction right
shop = app "Web shop"
orders = database "Orders"
shop -[writes]-> orders
```
````

Build the document, and the reader sees this:

```{.mermarch .drawing}
direction right
shop = app "Web shop"
orders = database "Orders"
shop -[writes]-> orders
```

The source of the drawing stays in the document. There's no picture to export, paste and forget to update. If the drawing has a mistake, the document doesn't build.

There are two ways to build. Choose by what you do with the document now:

| You want | Use |
|---|---|
| A PDF, a web page, a Word file or slides from Markdown | The pandoc filter |
| Markdown with pictures in it, for a wiki, a static site or a repository | `mermarch md`, which needs nothing else |

## Keep the design in its own file

You can write a whole design inside the block. Once two documents need it, put it in a file and include it. This page uses one small design for a bakery chain:

```{.mermarch .wide file="orders.mermarch"}
title "Online orders"
direction right
ref dough "Oven handbook, chapter 4" "https://example.com/oven"

shop = app "Web shop" { owner "Shop team" }
orders = database "Orders" { owner "Data team" }
planner = service "Oven planner[^dough]" { owner "Kitchen systems" }
shop -[writes]-> orders "each order"
orders -[data]-> planner "tomorrow's bake"

term order "Order" { means "One basket, paid for"; owner "Sales" }

view shop_only "What the shop does" { only shop, orders }
```

A block then holds one line, `include "orders.mermarch"`, and any settings for this copy of the drawing. Paths start from the folder the document is in.

## With pandoc

[Pandoc](https://pandoc.org) turns Markdown into most kinds of document. Every Mermarch release includes `mermarch.lua`, a filter that gives pandoc the drawings. Put it beside your document, or anywhere you can name a path to:

```sh
pandoc report.md --lua-filter mermarch.lua -o report.pdf
```

The filter chooses the kind of picture that suits the output.

| You're making | The drawing is | Command |
|---|---|---|
| PDF | Vector PDF, sharp at any size | `-o report.pdf` |
| PDF slides | Vector PDF | `-t beamer -o slides.pdf` |
| A web page or EPUB | SVG | `-s -o report.html` |
| Web slides | SVG | `-t revealjs -s -o slides.html` |
| Word, PowerPoint or OpenDocument | PNG at 288 dots an inch | `-o report.docx` |
| Markdown for GitHub | Mermaid source, which GitHub draws itself | `-t gfm -o report.md` |

A web page keeps its drawings in a folder unless you add `--embed-resources`, which puts everything into one file you can email.

The filter looks for `mermarch` on your `PATH`. If it's somewhere else, say where:

```sh
MERMARCH=./tools/mermarch pandoc report.md --lua-filter mermarch.lua -o report.pdf
```

Two keys at the top of the document change every block in it:

| Key | What it does |
|---|---|
| `mermarch-format: png` | Uses this format instead of the one in the table. It can be `pdf`, `svg`, `png` or `mermaid` |
| `mermarch-interactive: true` | Makes every drawing interactive in a web page. A block with `interactive=false` stays still |

## Without pandoc

`mermarch md` reads a Markdown file, draws the blocks, and writes the same file with pictures in their place. Everything else is left exactly as it was.

````{.markdown file="page.md"}
# Order system

```mermarch {#fig-orders caption="How an order reaches the oven"}
include "orders.mermarch"
```

```mermarch {table=glossary}
include "orders.mermarch"
```
````

```{.run}
mermarch md page.md -o built/page.md
cat built/page.md
```

The picture is in `diagrams`, beside the file it wrote. A block with an ID gives its name to the picture. Without one, the name comes from what's in the block. Use `--assets` for another folder.

Nothing is written unless every block is right, so a mistake never leaves you with half a document.

`--format` chooses what to make: `svg`, `png`, `pdf`, `html`, or `mermaid`, which writes no files at all:

```{.run}
mermarch md page.md --format mermaid
```

Use that for a README on a site that draws Mermaid. You lose some things: icons, grids, numbered steps and the exact placing are Mermarch's own, and Mermaid lays the drawing out again.

An `{#fig-orders}` after a picture is Markdown that pandoc and many site builders read as an ID. GitHub shows it as text, so leave IDs off blocks in a file that goes straight there, or use `--format mermaid`.

## What a block can say

Attributes go in braces after `mermarch`, with spaces between them. Quote a value that has a space in it.

| Attribute | What it does | pandoc | `md` |
|---|---|---|---|
| `caption="Words"` | Writes a caption. It can hold Markdown and citations | Yes | Yes |
| `#fig-orders` | An ID to link to | Yes | Yes |
| `view=NAME` | Draws a [named view](views.md). For a type of view, write `view map` in the block | Yes | Yes |
| `table=NAME` | Writes a [table](tables.md) instead of a drawing | Yes | Yes |
| `interactive=true` | Lets the reader explore the drawing | In a web page | Adds a link |
| `width=50%` | How wide it's shown | In a web page, slides and Word | Passed on |
| `height=600` | How tall it's shown | Yes | With `--format html` |
| `dir=FOLDER` | Where includes are read from | Yes | Use `--dir` |

The rest of this section takes them one at a time.

### Captions and cross-references

Give a drawing a caption and it becomes a figure. A PDF numbers it for you. Give it an ID as well, and you can link to it like any heading:

````markdown
[The order path](#fig-orders) has one queue.

```mermarch {#fig-orders caption="How an order reaches the oven"}
include "orders.mermarch"
```
````

Write a caption that says what to see, not what kind of drawing it is. "The oven planner never talks to the shop" beats "Architecture diagram".

The caption is also what a screen reader says for the picture, so it's worth having even when the text around it seems clear. An ID needs a caption beside it: a drawing without one isn't a figure and pandoc drops the ID. Mermaid output has nowhere to put an ID either.

### One view of a bigger design

`view=shop_only` draws part of the design, so a chapter can show the piece it's about:

````markdown
```mermarch {view=shop_only caption="The shop writes each order once"}
include "orders.mermarch"
```
````

```{.mermarch .drawing view=shop_only caption="The shop writes each order once"}
include "orders.mermarch"
```

You can also add settings under the `include`. This does the same without needing a named view:

````markdown
```mermarch
include "orders.mermarch"
only shop, orders
```
````

Prefer a named view when more than one document wants that drawing.

### Tables

A table comes from the same source as the drawings, so the two can't disagree:

````markdown
```mermarch {table=elements #tbl-parts caption="Who looks after what"}
include "orders.mermarch"
```
````

```{.run .result}
mermarch table elements orders.mermarch
```

In the document it's an ordinary table and takes the document's own style. [Tables](tables.md) lists the names you can use.

### Interactive drawings

`interactive=true` puts the [interactive page](interactive.md) inside a web page, in a frame of its own. Readers can search, follow lines and switch views. In a PDF or a Word file the same block is a still picture, so one document serves both.

````markdown
```mermarch {interactive=true height=500 caption="Select a part to see what it touches"}
include "orders.mermarch"
```
````

`height` is in pixels here, and it's 620 if you leave it out. The frame has no access to the page around it and asks the network for nothing. Leave `interactive` off for an EPUB, because most readers don't run scripts.

With `mermarch md`, you get the still picture and a link to the interactive page beside it, because most places that show Markdown don't allow frames.

### References and citations

A drawing can [cite its sources](labels.md). In a document, they're moved out of the picture and into the caption, where their links work. The bakery design cites a handbook, so its caption becomes "How an order reaches the oven. ^a^ Oven handbook, chapter 4."

A reference can also name an entry in your bibliography, with the same `[@key]` you use in the text:

````markdown
---
bibliography: books.bib
---

```mermarch {caption="How an order reaches the oven"}
ref dough "[@ovens, chapter 4]"
planner = service "Oven planner[^dough]"
```
````

Add `--citeproc` to the pandoc command. The citation is then written in the document's own style, and the book joins the list at the end. Without `--citeproc`, or with `mermarch md`, the key stays as you typed it.

### Sizes on the page

A PDF makes a drawing as wide as the text, up to 85% of the page height, or 65% of a slide. That leaves room for the caption. For something smaller, set `height`:

````markdown
```mermarch {height=4cm}
till -> sales -> stock
```
````

`height=30%` works too, and is a share of the page. The drawing keeps its shape.

**Don't use `width` for a PDF.** It sets the width and leaves the height at 85%, so the drawing comes out stretched. `width=50%` is fine in web pages, Word and slides made for the web.

A drawing that has to shrink to fit takes its words down with it. Mermarch checks for this, and it's an error when anything would print under 6 points on A4:

```{.mermarch .fails}
direction right
a -> b -> c -> d -> e -> f -> g -> h -> i -> j
```

Don't fix that with a smaller limit. Split it into two views, hide a level with `depth`, or try `direction down`. [Showing less](showing-less.md) goes through the choices.

## A whole document

Here's a report with a drawing, a view, a table and a citation. Save it as `report.md` beside `orders.mermarch`.

````markdown
---
title: How online orders work
bibliography: books.bib
---

# What happens to an order

The shop writes each order once. Overnight, the planner reads them and
decides what to bake. [Figure 1](#fig-orders) has the whole path.

```mermarch {#fig-orders interactive=true caption="How an order reaches the oven"}
include "orders.mermarch"
```

# Who to call

```mermarch {table=elements #tbl-parts caption="Who looks after what"}
include "orders.mermarch"
```

# If the planner stops

The shop keeps working, because it only talks to the order database.
@ovens has more on planning by hand.

```mermarch {view=shop_only caption="What still works without the planner"}
include "orders.mermarch"
```

# Words

```mermarch {table=glossary}
include "orders.mermarch"
```
````

Build a PDF to print and a page to explore from the one source:

```sh
pandoc report.md --citeproc --lua-filter mermarch.lua -o report.pdf
pandoc report.md --citeproc --lua-filter mermarch.lua -s --embed-resources -o report.html
```

There's a [longer sample](https://github.com/thomasteoh/mermarch/blob/main/examples/report.md) in the repository, and you can see it [built as a web page](../examples/report.html).

## What goes wrong

**A mistake in a drawing** stops the build and gives the line to fix. `mermarch md` counts from the top of the document:

````{.markdown .part file="broken.md"}
# Order system

```mermarch
shop = app "Web shop"
shop -[wrtes]-> orders
```
````

```{.run status=1}
mermarch md broken.md -o built/broken.md
```

The pandoc filter counts from the top of the block and gives the block's ID, because pandoc doesn't pass on the line number. IDs help here even if nothing links to them.

**A block that's never closed** swallows the rest of the page, so `mermarch md` stops:

````{.markdown file="open.md"}
# Order system

```mermarch
shop = app "Web shop"
````

```{.run status=1}
mermarch md open.md
```

**"mermarch couldn't start"** from the filter means pandoc can't find the program. Set `MERMARCH` to its path.

**A PDF won't build at all.** Pandoc needs a LaTeX program for PDF, such as `xelatex`, whether or not you have drawings. If a document without drawings fails too, that's the reason.

**Old pictures in the folder.** `mermarch md` doesn't delete pictures from blocks you've removed. Clear the folder before a release build.

## See also

- [Pictures that stand alone](standalone.md), for a slide, a poster or an email.
- [Tables](tables.md), for every table a block can write.
- [Interactive drawings](interactive.md), for what readers can do with one.
- [Checking designs in CI](ci.md), to build documents on every change.
