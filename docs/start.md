# Get started

Install Mermarch, draw a first diagram from a few lines of text, then add kinds, labels and checks as you need them.

Mermarch turns a text file into architecture diagrams. You write one model of a system, and the drawings, data lineage, checks and tables all come from it. This is a complete file and what it draws:

```mermarch
direction right
customer -> web -> api -> db
api -> queue "order placed"
```

## Install

### Linux and macOS

```sh
curl -fsSL https://thomasteoh.github.io/mermarch/install.sh | sh
```

That downloads the latest [release](https://github.com/thomasteoh/mermarch/releases), checks its checksum and puts `mermarch` in `~/.local/bin`. Two variables change what it does.

| Variable | What it does |
|---|---|
| `MERMARCH_VERSION` | The version to install, such as `0.2.0`. The latest if you leave it out |
| `MERMARCH_DIR` | The folder to install into |

If your shell can't find `mermarch` afterwards, add `~/.local/bin` to your `PATH`.

### Windows

Download the zip from the [releases page](https://github.com/thomasteoh/mermarch/releases), unpack it, and put `mermarch.exe` in a folder on your `PATH`.

### From source

With Rust 1.101 or later:

```sh
cargo install --locked --git https://github.com/thomasteoh/mermarch mermarch
```

### Without installing {#portable}

There are three ways, from least to most.

**The playground.** The [playground](../play/index.html) runs in your browser. Most drawings in these pages have a link that opens them there.

**The portable page.** This is the playground as one HTML file. Get `mermarch-VERSION-portable.html` from the [releases page](https://github.com/thomasteoh/mermarch/releases), or [the newest one](../mermarch-portable.html) from here with your browser's Save. Double-click it. It works with no network, opens and saves `.mermarch` files, and writes SVG, PNG and interactive pages. It has no PDF and can't follow an `include`.

**The portable program.** Mermarch is a single file that needs nothing else on the computer, so you can run it from any folder or a USB stick. On Linux or macOS, this puts it in the current folder:

```sh
curl -fsSL https://thomasteoh.github.io/mermarch/install.sh | MERMARCH_DIR=. sh
./mermarch version
```

On Windows, unpack the zip and run `.\mermarch.exe` from there. To remove it, delete the file. It keeps no settings or cache anywhere.

The Linux program carries its own C library, so it runs on any distribution, old or new, and in an empty container.

## Draw something

Save this as `orders.mermarch`:

```{.mermarch .source file="orders.mermarch"}
title "Orders"
direction right
customer -> web -> api -> db
api -> queue "order placed"
```

Then draw it:

```{.run}
mermarch render orders.mermarch -o orders.svg
```

No message means it worked. There's nothing to declare first: a name you use in an arrow becomes a box. The words in quotes after an arrow are its label.

## Choose a format

The ending of the output file picks the format. `--format` picks it when you write to standard output.

| Ending | Good for |
|---|---|
| `.svg` | Web pages and wikis. Stays sharp at any size |
| `.png` | Chat, slides and tools that don't take SVG |
| `.pdf` | Print, and documents made with LaTeX |
| `.html` | One offline page you can search, trace and click through |
| `.mmd` | A Mermaid flowchart, for places that draw Mermaid themselves |

```{.run}
mermarch render orders.mermarch -o orders.png
mermarch render orders.mermarch -o orders.pdf
```

The same source always gives the same drawing, so you can commit the output beside the source and see a real change in a pull request.

## Say what things are

Boxes are fine for a sketch. When the drawing has to last, say what each thing is. A kind gives an element its icon, its layer and the settings it can have.

```{.mermarch file="shop.mermarch"}
title "Order service"
direction right

customer = person "Customer"
web = app "Web shop" "Linux, 2 instances"
core = group "Order service" {
  api = service "Orders API"
  db = database "Orders" { meta "orders-prod" }
}
finance = report "Sales report" { status planned }

customer -> web -> core.api
core.api -[writes]-> core.db
core.db -[data]-> finance "Nightly"
```

Reading it from the top:

- `web = app "Web shop" "Linux, 2 instances"` declares an element. It has a name you use in the file, a kind, a label, and a second line of detail.
- `core = group "Order service" { ... }` is a container. From outside it, `api` is called `core.api`.
- `meta` holds a resource name or ID, drawn in a fixed-width font.
- `status planned` gives the card a dashed edge and adds an entry to the legend.
- `-[writes]->` and `-[data]->` say what a line means. Data lines are thicker and coloured, so a reader can tell a request from a flow of data.

[Elements](elements.md) and [connections](connections.md) go through every setting. [Kinds](kinds.md) lists what comes with the tool.

## Read the messages

Mermarch checks what you write. A message gives the line, what's wrong and often the fix. This file has two spelling mistakes, and each is an error:

```{.mermarch .fails}
web = app "Web shop"
orders = databse "Orders"
web -[wrties]-> orders
```

The code in brackets is for looking up in [problems](problems.md). A code starting with E is an error and stops the drawing. One starting with W is a warning, and you still get a drawing.

`mermarch check` looks for problems without writing a file. It also tells you when a drawing is too big to read on an A4 page.

```{.run}
mermarch check shop.mermarch
```

## See it as you type

```sh
mermarch serve shop.mermarch
```

This prints an address to open in your browser. The preview redraws each time you save, and clicking an element shows the line that made it. Your own editor can show errors as you type too, see [editors](editors.md).

Tidy the source with `mermarch fmt shop.mermarch`. It lays every file out the same way, so nobody argues about spacing.

## Get more from the same file

The model holds more than one picture. Add `view layers`, and the same elements are sorted into business, application and data bands.

```{.mermarch .drawing caption="The order service again, with view layers added."}
include "shop.mermarch"
view layers
```

Ask it a question instead:

```{.run}
mermarch trace shop.mermarch finance up
```

Or write a table for a document:

```{.run .result}
mermarch table elements shop.mermarch
```

## A few settings to know early

| Write | To |
|---|---|
| `title "Orders"` | Name the drawing. The name isn't drawn: screen readers, the interactive page and tables use it |
| `direction right` or `direction down` | Set which way arrows run |
| `theme dark` | Change the colours. The others are `clean`, `print`, `blueprint` and `soft` |
| `row a, b` or `column a, b` | Line elements up |
| `depth 1` | Close the containers and show only the top level |
| `# words` | Leave a comment |

## See also

- [Tutorial](tutorial.md) builds one system from three arrows to a checked design.
- [How it thinks](ideas.md) explains models, layers and lineage.
- [Coming from Mermaid](from-mermaid.md) sets the two side by side.
- [The language on one page](language.md) is the cheat sheet.
- [In your documents](documents.md) puts diagrams in Markdown, Word and PDF.
