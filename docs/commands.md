# Commands

What each `mermarch` command does, the options that matter for it, a real run and its exit codes.

```{.run}
mermarch version
```

Every command has the form `mermarch COMMAND FILE`, and options can go before or after the file. Use `-` as the file to read from standard input.

| To do this | Use |
|---|---|
| Make a drawing | [render](#render), [md](#md), [serve](#serve) |
| Judge a design | [check](#check), [fmt](#fmt), [diff](#diff) |
| Ask about a design | [trace](#trace), [impact](#impact), [why](#why), [explain](#explain), [access](#access), [table](#table) |
| Change what a pattern made | [eject](#eject) |
| Feed another tool | [model](#model), [scene](#scene), [refs](#refs) |
| Look after icons and speed | [icons](#icons), [bench](#bench) |
| Connect an editor or an agent | [lsp](#lsp), [mcp](#mcp), [guide](#guide) |

## The file these runs use

A bakery chain collects orders from its shops and reports on them each morning. Everything below runs on this file.

```{.mermarch .wide file="bakery.mermarch"}
title "Bakery sales"

class pii "Personal data" { owner "Privacy officer" }

tills = source "Shop tills" {
  owner "Shops team"
  orders = dataset "Orders" {
    order_id: string key
    email: string { class pii }
    total: decimal(10, 2) { unit AUD }
  }
}
raw = dataset "Raw orders" {
  tone bronze; owner "Data team"
  order_id: string key { from tills.orders.order_id }
  email: string { from tills.orders.email }
  total: decimal(10, 2) { unit AUD; from tills.orders.total }
}
daily = dataset "Daily sales" {
  tone gold; owner "Data team"
  customer: string { from raw.email; how "sha256"; masks pii }
  total: decimal(10, 2) { unit AUD; from raw.total }
}
board = report "Morning report" { owner "Shops team" }

tills.orders -[data]-> raw "Hourly"
raw -[data]-> daily "Nightly"
daily -[serves]-> board

sam = person "Shop manager"
managers = role "Managers"
sam -[member_of]-> managers
managers -[grants]-> daily "read only"

recover = requirement "Lose at most an hour of sales" { rpo 1h }
recover -[applies_to]-> daily
pattern copy "Copy in a second region" {
  for r in every requirement where r.rpo <= 1h
  for d in r.applies_to where d is dataset
  cost medium
  make {
    spare[d] = dataset "Copy of {d.label}"
    d -[data]-> spare[d]
    spare[d] -[satisfies]-> r
  }
}
adr1 = decision "Keep a second copy" {
  addresses recover
  choose copy
  because "A rebuild from the tills takes six hours"
}

view lineage "Where daily sales comes from" { trace daily up; show columns }
environment test "Test" { without board }
```

## Making drawings

### render

`mermarch render FILE [-o OUT]` draws the file. The ending of `OUT` picks the format, and `--format` overrides it. With neither, it writes SVG to standard output.

| Format | Ending | What you get |
|---|---|---|
| `svg` | `.svg` | The drawing with its fonts inside, so it looks the same everywhere |
| `png` | `.png` | Three pixels for every unit of the drawing, once it's shrunk to fit A4 |
| `pdf` | `.pdf` | One page the size of the drawing, shrunk to fit A4 when it's larger |
| `html` | `.html`, `.htm` | One [interactive page](interactive.md) that works offline |
| `mermaid` | `.mmd` | Text for tools that draw Mermaid, without icons, grids or steps |

```{.run}
mermarch render bakery.mermarch -o sales.svg
mermarch render bakery.mermarch --view lineage --theme dark -o lineage.png
mermarch render bakery.mermarch --env test --format mermaid -o test.mmd
cat test.mmd
```

| Option | Use it to |
|---|---|
| `--view NAME` | Draw one of the file's named views |
| `--env NAME` | Draw one environment |
| `--theme T` | Use another theme, by name or file |
| `--hops N` | Set how many steps a Focus view on an HTML page shows each way |
| `--no-refs` | Leave out the list of references, when the document around it has its own |
| `--standalone` | Add the file's title, caption and footer, and a border |
| `--border off` | Leave the border out |
| `--legend PLACE` | Put the legend at the `bottom`, `top`, `left` or `right`, or leave it out with `none` |
| `--background B` | Leave the page out with `none`, or give it a colour |
| `--size S` | Set the size, such as `a4`, `1600x900` or `160mm` |
| `--density N` | Set a PNG's dots per inch |
| `--text outlines` | Draw a PDF's letters as shapes |

[Pictures that stand alone](standalone.md) covers the last seven.

An open decision or a broken rule doesn't stop a drawing. It prints one line that says where to read more. If there's an error in the source, `render` ends with 1 and leaves the old output file as it was.

### md

`mermarch md FILE [-o OUT]` replaces every ```` ```mermarch ```` block of a Markdown file with a picture, and leaves the rest alone.

````{.markdown file="notes.md"}
# Sales notes

```mermarch {#fig-sales caption="Orders arrive each hour."}
tills -> raw "Hourly"
raw -> daily "Nightly"
```
````

```{.run}
mermarch md notes.md -o built.md
cat built.md
```

Pictures go in a `diagrams` folder beside the output, or where `--assets` says. `--format` takes the same formats as `render`. Nothing is written unless every block is right. [In your documents](documents.md) covers the block's attributes.

### serve

`mermarch serve FILE [--port N]` shows a live preview in your browser and draws again when you save.

```sh
mermarch serve bakery.mermarch
```

It prints an address to open, and runs until you press Ctrl+C. It only listens on your own machine. It takes `--view`, `--env`, `--theme`, `--hops` and `--today` too. [Editors](editors.md) describes the preview.

## Judging a design

### check

`mermarch check FILE` reports everything Mermarch can tell is wrong. That's more than `render` says: it also looks at terms and formulas, schedules, contracts, rules, waivers, decisions and whether titles would print too small.

```{.run}
mermarch check bakery.mermarch
```

No output means no problems. Here's a file that has some:

```{.mermarch .part file="stock.mermarch"}
stock = dataset "Stock" { on_hand: int { balance yes } }
held = metric "Stock held" { formula "sum(on_hand)" }
stock -[data]-> held
stock -> warehouse
```

```{.run status=1}
mermarch check stock.mermarch
mermarch check stock.mermarch --strict
```

| Option | Use it to |
|---|---|
| `--strict` | Make every warning an error, and ask for a kind on every element |
| `--env NAME`, `--view NAME` | Check that environment or view |
| `--today DATE` | Judge waivers by that date |
| `--problems json` | Get the problems as one JSON list, on standard error |
| `--json` | Get `{"ok": ..., "problems": [...]}` on standard output |

`check` reads every named view and environment for wrong names, settings and themes. Rules and the size on paper are checked for one view and one environment at a time. [CI](ci.md) shows how to cover them all, and [problems](problems.md) lists every code.

### fmt

`mermarch fmt FILE...` lays out source the one way, in place. It only moves spaces: words, comments and lines stay where they are, and the drawing doesn't change. It takes only `.mermarch` files, so a Markdown file is safe from it. With `-o OUT` it writes one file somewhere else.

```{.text file="messy.mermarch"}
web=app "Web shop"{owner "Shop team"}
core=group "Core"{
api=service "Orders API"
}
web->core.api   "places orders"
```

```{.run}
mermarch fmt messy.mermarch
cat messy.mermarch
```

`--check` changes nothing. It names the files that need work, and ends with 1 if there are any.

```{.text file="messy.mermarch"}
web->api
```

```{.run status=1}
mermarch fmt --check bakery.mermarch messy.mermarch
```

With `-` it reads standard input and prints the result, which suits editors. A file with an open string or bracket isn't touched. A file that's already right keeps its modification time.

### diff

`mermarch diff OLD NEW` compares two models, not two texts. Moving a line or adding a comment changes nothing. It covers elements, columns, lines, terms, entities and their relationships, and classes, and also rules, waivers, controls and patterns, because loosening a rule changes what passes. Kinds, environments, views and traces aren't compared.

```{.mermarch .part file="old.mermarch"}
class pii "Personal data"
orders = dataset "Orders" {
  order_id: string key
  email: string { class pii }
  total: decimal(10, 2)
}
daily = dataset "Daily sales" {
  total: decimal(10, 2) { from orders.total }
}
board = report "Morning report"
daily -[serves]-> board
```

```{.mermarch .part file="new.mermarch"}
class pii "Personal data"
orders = dataset "Orders" {
  order_id: string key
  email: string { class pii }
  amount: decimal(10, 2)
}
daily = dataset "Daily sales" {
  total: decimal(10, 2) { from orders.total }
  email: string { from orders.email }
}
board = report "Morning report"
daily -[serves]-> board
```

```{.run status=1}
mermarch diff old.mermarch new.mermarch
```

| Mark | Meaning |
|---|---|
| `+` and `-` | Added and removed |
| `>` | Renamed, because the new file says `moved old to new` |
| `~` | Changed, with each setting that differs |
| `*` | A class of data reaches somewhere it didn't before |
| `!` | Something is broken: it still needs what's gone |

It ends with 1 when something breaks or either file has an error, and 0 when things only changed. New reach for personal data doesn't fail it, so read the `*` lines.

To compare environments, name one or two with `--env`. With one, the other side is the design as it's written.

```{.run}
mermarch diff bakery.mermarch --env test
```

[CI](ci.md) uses `diff` to comment on a change against the main branch.

## Asking about a design

These commands take an element's id. That's its name, with the names of what it's in before it, such as `tills.orders`. Add a column's name where a column makes sense, such as `daily.total`. Something a loop or pattern made has its key in brackets. Quote those in a shell, because brackets mean something there.

### trace

`mermarch trace FILE ID up` lists everything that feeds an element or column, nearest first. `down` lists everything it feeds.

```{.run}
mermarch trace bakery.mermarch daily.total up
mermarch trace bakery.mermarch tills.orders.email down
```

The number is how many steps away it is. `coarse` means Mermarch only knows that data goes from one dataset to the other, not which columns. `perhaps` lists columns that could be reached too, because they don't say where they come from. With `--json` those are in `maybe`. [Lineage](lineage.md) shows how to get rid of it.

### impact

`mermarch impact FILE ID` lists what a change could touch, and which owners to tell.

```{.run}
mermarch impact bakery.mermarch raw.total
```

It follows data like `trace ... down`, and also what runs on the element or is stored in it.

### why

`mermarch why FILE ID` lists the requirements, capabilities and decisions behind an element.

```{.run}
mermarch why bakery.mermarch "spare[daily]"
mermarch why bakery.mermarch raw
```

### explain

`mermarch explain FILE ID` says what made an element and each of its connections: a line someone wrote, a module or a pattern, back to the requirement. It also says where each class of data came from.

```{.run}
mermarch explain bakery.mermarch "spare[daily]"
mermarch explain bakery.mermarch raw
```

`why` answers with reasons from the design. `explain` answers with lines in files.

### access

`mermarch access FILE ID` lists who can read an element, and through which role.

```{.run}
mermarch access bakery.mermarch daily
mermarch access bakery.mermarch raw
```

This is what the file says. Mermarch never looks at the real permissions.

### table

`mermarch table NAME FILE` writes a Markdown table of what the file holds. The name comes first here.

```{.run .result}
mermarch table connections bakery.mermarch
```

| Name | One row for each |
|---|---|
| `glossary` | Term, with what holds it and which metrics mean it |
| `entities` | Entity |
| `relationships` | Relationship between two entities |
| `columns` | Column |
| `metrics` | Metric |
| `elements` | Element |
| `connections` | Connection |
| `requirements` | Requirement, with what meets it |
| `controls` | Control, with its evidence |
| `access` | Element that someone can read |
| `unconfirmed` | Thing with `status unconfirmed` |

A table always covers the whole file. `only`, `depth` and `lines` don't cut it down. [Tables](tables.md) shows each one.

## Changing what a pattern made

### eject

`mermarch eject FILE PATTERN` writes what a pattern made as ordinary source. Use it when one result has to differ from the rest.

```{.run}
mermarch eject bakery.mermarch copy
```

It prints the source and doesn't edit your file. Paste it in, then follow the comment at the top.

## For other tools

### model

`mermarch model FILE` writes the whole model as JSON: elements, columns, connections, terms, rules and the rest, each with its file and line. It writes what it can even when there are errors, and ends with 1 then.

```{.mermarch .part file="tiny.mermarch"}
web = app "Web shop"
```

```{.run}
mermarch model tiny.mermarch
```

### scene

`mermarch scene FILE` writes the finished layout as JSON: every box, line and piece of text with its position. Use it to draw with your own renderer, or to compare layouts in a test. It takes `--view`, `--env` and `--theme`.

```sh
mermarch scene bakery.mermarch -o bakery.scene.json
```

Both start with a `format` number, which goes up when the shape of the JSON changes.

### refs

`mermarch refs FILE` lists the references a drawing cites, in the order of their letters. The pandoc filter uses it to put them in the document.

```{.mermarch .part file="cited.mermarch"}
ref runbook "Oven runbook" "https://example.com/runbook"
ovens = compute "Oven controllers" { ref runbook }
```

```{.run}
mermarch refs cited.mermarch
```

## Icons and speed

### icons

`mermarch icons` lists the [built-in icons](icon-list.md). `mermarch icons FOLDER` lists the names in an icon pack. With files after it, it reports the icons they use that the pack lacks. It downloads nothing.

```{.svg file="icons/shop/till.svg"}
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 48 24"><rect width="48" height="24" rx="4" fill="#0b7a75"/></svg>
```

```{.mermarch .part file="counter.mermarch"}
till = app "Till" { icon "shop/till" }
oven = app "Oven" { icon "shop/oven" }
till -> oven
```

```{.run status=1}
mermarch icons icons/shop
mermarch icons icons/shop counter.mermarch
```

The pack's name comes from `mermarch.json`, or from the folder's own name. Use `--name` when it's neither. [Icons and pictures](icons.md) covers packs.

### bench

`mermarch bench FILE` times each step of drawing a file, in milliseconds. The steps are `compile`, `view`, `arrange`, `svg`, `html`, `pdf` and `png`.

```sh
mermarch bench bakery.mermarch
mermarch bench bakery.mermarch --json > before.json
mermarch bench bakery.mermarch --against before.json
```

`--against` compares with a saved run and ends with 2 if any step is more than 10% slower. Times only compare on one machine.

## Editors and agents

### lsp

`mermarch lsp` is a language server over standard input and output. Your editor starts it. See [Editors](editors.md).

### mcp

`mermarch mcp` is a read-only server that lets AI agents check and query the models in the folder it starts in. See [AI agents](agents.md).

### guide

`mermarch guide` prints the whole language on one page of Markdown, short enough for an AI agent to read before it writes anything. `-o` saves it. [AI agents](agents.md) has more.

### version and help

`mermarch version` prints the version. `mermarch help`, or `--help` after any command, prints the list of commands and options.

## Every option

Any command accepts any of these, and ignores those that don't apply to it. `--name value` and `--name=value` both work, and so does one dash. Put `--` before a file whose name starts with a dash.

```{.help}
```

`--line` and `--name` help when another tool cuts the source out of a larger file. Messages then point at the right place:

```{.text file="block.txt"}
web -> api%
```

```{.run status=1}
mermarch check - --name handbook.md --line 40 < block.txt
```

`--today` changes how waivers are judged. Without it, today's date in UTC counts.

## What goes where

A command's answer goes to standard output, or to the file after `-o`. Problems go to standard error, so you can pipe an answer without losing them. `--problems json` changes only the problems, and `--json` changes both.

```{.run}
mermarch trace bakery.mermarch daily.total up --json 2>/dev/null
```

An output file is replaced in one step. Another program never sees half of it.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | Fine. There may be warnings |
| 1 | The source has errors, `check` or `fmt --check` found something, `icons` found some missing, or `diff` found a break |
| 2 | The command, an option, an id or a file was wrong. For `bench --against`, a step was slower |

## See also

- [Problems](problems.md) for every error and warning code
- [Checking designs in CI](ci.md)
- [The project file](project-file.md) for defaults that save typing options
- [Settings](settings.md) for what goes in a file
