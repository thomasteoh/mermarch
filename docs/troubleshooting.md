# Troubleshooting

What to do when a drawing looks wrong, a file won't open, or the program won't start, and what Mermarch can't do yet.

Start with `check`. It finds most problems and names the line. This file has an error:

```{.mermarch .fails}
till = app "Till"
till -> pricse.api
prices = group "Prices" { api = service "Price list" }
```

The code in brackets has its own entry in [errors and warnings](problems.md). This page is for the rest: things that work but look wrong, and things outside your file.

## The words are too small

Titles that would print too small are an error:

```{.mermarch .fails}
direction right
order -> check -> price -> pay -> bake -> pack -> load -> drive -> deliver
```

Mermarch works out how big the titles would be if the drawing were shrunk to fit on A4. Under 6 points, people can't read them. Try these in order:

1. **Turn it.** A long chain that goes `right` may fit going `down`, and the other way round. Leave `direction` out and Mermarch picks the one that prints larger.
2. **Fold it.** `depth 1` draws each container as one box.
3. **Cut it.** `only`, `lines` and named [views](views.md) each show a part. Two readable drawings beat one that needs a magnifying glass.
4. **Use another view.** A [board](board.md) or a [matrix](matrix.md) holds far more than a flow does.

If the drawing will only ever be on a screen, `min_text 4` accepts smaller words. Better still, share the [interactive page](interactive.md), where readers can zoom.

If a PDF or a page shows small words with no warning, the drawing was made smaller after Mermarch drew it. Look at the size your [document](documents.md#sizes-on-the-page) gives it.

## The lines are tangled

Here's a drawing with twelve lines between three groups. Nothing's wrong with it, and it's hard work to read:

```{.mermarch .wide file="chain.mermarch"}
title "Bakery chain, everything at once"
shops = group "Shops" {
  till = app "Till"
  site = app "Web shop"
  signs = app "Menu screens"
}
core = group "Head office" {
  prices = service "Prices"
  stock = service "Stock"
  staff = service "Rosters"
}
plant = group "Bakehouse" {
  plan = service "Oven planner"
  ovens = compute "Ovens"
  store = database "Batch records"
}
shops.till -> core.prices
shops.site -> core.prices
shops.signs -> core.prices
shops.till -> core.stock
shops.site -> core.stock
shops.till -> core.staff
core.stock -> plant.plan
core.staff -> plant.plan
plant.plan -> plant.ovens
plant.ovens -[writes]-> plant.store
plant.store -[data]-> core.stock
plant.store -[data]-> core.prices
```

The tangle is in the design as much as in the drawing: each shop system talks to several services on its own. Most often the reader only needs to know that the groups talk. One more line says so:

```{.mermarch .wide}
include "chain.mermarch"
depth 1
```

Other ways to untangle one:

- **Join lines to the container.** If everything in `shops` calls `prices`, write `shops -> core.prices` once instead of three times.
- **Show one style of line.** `lines data` leaves the requests out. Make a second view for those.
- **Focus.** `focus core.stock` with `view focus` draws one element and its neighbours. See [focus](focus.md).
- **Drop what everything uses.** A log server or a sign-in service with a line from every box hides the rest. Say it in a sentence, or give it a view of its own.
- **Look for a loop.** A line that runs all the way round the outside goes against the flow. Sometimes the arrow is backwards.

If a flow has so many lines that they'd run over other cards, Mermarch draws it in layers instead and warns you with a `W401`.

## Things aren't where I expected

A flow puts an element after the ones that point at it. So the arrows decide the order, not the order of lines in your file.

| You see | Why | What to do |
|---|---|---|
| Everything on its side after a small change | The other direction now prints larger | Set `direction` |
| A box at the far end from its friends | Nothing connects it, or an arrow points the other way | Check the arrow |
| A row isn't straight | The lines pull its members apart, and there's a warning | Give each container its own `layout`, or drop the row |
| A grid drawn as a flow | Lines reach inside its cells, and there's a warning | Join the lines to the cells themselves |
| The whole drawing moved after an edit | Mermarch works out the layout again each time | Use a [board](board.md), where columns and bands stay put |

You can't move a box by a few pixels or give it coordinates. That's on purpose: positions set by hand are wrong again after the next change. `row`, `column`, `layout` and `at` are the tools you have, and [positions](positions.md) covers them. When lines get in the way of a grid, you get a warning:

```{.mermarch .fails}
layout grid 2
shops = group "Shops" { till = app "Till" }
office = group "Head office" { prices = service "Prices" }
shops.till -> office.prices
```

In that one, `shops -> office` keeps the grid.

## Characters look wrong or missing

A character no bundled font has gets a warning:

```{.mermarch .fails}
door = app "Shop door ☃"
```

Mermarch comes with its own font so that every machine draws the same thing. It has Latin letters with accents, and common marks such as € and →. It has no emoji, and no Chinese, Japanese or Korean characters, among others.

In an SVG the reader's machine fills in from its own fonts, so the words show but may not fit their box. In a PNG or a PDF, it depends on the fonts of the machine that drew it. To fix it, name a font that has the characters in your [theme](themes.md). For a tick or a snowflake, use an [icon](icons.md).

## An icon is missing

An icon that can't be found gets a warning:

```{.mermarch .fails}
oven = compute "Oven" { icon "bakery/oven" }
```

- **A plain icon and a warning** means that Mermarch looked for the file and didn't find it. `bakery/oven` is a pack called `bakery`, and the [project file](project-file.md) says which folder that is. `./oven.svg` is a file beside your source.
- **A gap and no warning** means a name with no slash, such as `icon ovn`, that isn't one of the built-in ones. Check it against the list in [icons](icons.md).
- **The right icon without its words** means that the SVG has text in it, in a font it doesn't carry. Open it in a drawing program and convert the text to outlines.
- **An icon from a vendor's pack doesn't match.** Long names get shortened, so use `mermarch icons FOLDER` to see the names as Mermarch reads them.

A picture can be up to 1 MB as SVG, or 4 MB as PNG, JPEG or WebP, and nothing more than 40 times as long as it's wide.

## PDFs and documents

| You see | Do this |
|---|---|
| Pandoc says it can't find `pdflatex` or `xelatex` | Pandoc needs LaTeX to make a PDF. `mermarch render -o out.pdf` doesn't, so a drawing on its own works |
| A stretched drawing in a PDF made with pandoc | Use `height` on the block and not `width` |
| "couldn't start" from the filter | Set `MERMARCH` to the program's path |
| An `include` that isn't found | Paths start from the document's folder. Put `dir=FOLDER` on the block |
| A figure on the next page | LaTeX moves figures to where they fit. Use a smaller `height` |

[Diagrams in documents](documents.md) has the detail.

## Large systems

Mermarch reads and draws big models. People can't read big drawings, so this is mostly about choosing what to show.

| Limit | What happens |
|---|---|
| 600 elements in one container | Mermarch uses a simpler layout, because the careful one would take too long |
| 1,000 elements on an interactive page | It leaves out the ready-made focus views and says so |
| 20,000 elements or 60,000 connections | An error. A loop that makes this many is probably a mistake |

Put each part of the system in a file, include them in one overview with `depth 1`, and give each team a view of its own part. [Showing less](showing-less.md) and [modules](modules.md) show how.

If a command is slow, `mermarch bench FILE` says which step takes the time.

## Includes and paths

An include starts from the folder of the file it's written in. It can't leave the folder of the file you're drawing, so this is an error:

```{.mermarch .fails}
include "../shared/network.mermarch"
```

`--dir ..` lets it look higher. Paths in the file you're drawing then start from that folder instead, so write `include "shared/network.mermarch"`. [The project file](project-file.md) has folder layouts that avoid the problem.

## macOS says it can't check the program

The macOS programs aren't signed with an Apple certificate. If you download one in a browser, macOS blocks it with a message that it can't be opened, or that the developer can't be verified.

The install script avoids this, because macOS marks files that come through a browser and not ones that `curl` fetches:

```sh
curl -fsSL https://thomasteoh.github.io/mermarch/install.sh | sh
```

The script checks the download against the release's checksums. If you've already downloaded the file by hand, check it against `SHA256SUMS` from the same release, unpack it, then take the mark off the program:

```sh
shasum -a 256 mermarch-*.tar.gz
xattr -d com.apple.quarantine ./mermarch
```

Or try to open it once, then go to System Settings, Privacy & Security, and choose Open Anyway. Only do either for a file whose checksum matches.

## Windows

Every change is tested on Windows, and draws the same as on the other systems.

- Download the zip, unpack it, and put `mermarch.exe` in a folder on your `PATH`. The install script doesn't cover Windows.
- Windows may warn that it doesn't know the publisher, because the program isn't signed.
- Write paths in your source with `/`, as everywhere else. The same file then works for people on other systems.
- The Linux program also runs under WSL.

## The preview doesn't change

- `mermarch serve` watches files on disk, so save first.
- Look at the bar along the bottom. A mistake keeps the last good drawing up.
- A change to only a comment does nothing you can see.
- The address holds a new key each time you start it. A tab from yesterday won't connect.

## The command isn't found

The install script puts the program in `~/.local/bin`. If your shell can't find it, that folder isn't on your `PATH`:

```sh
export PATH="$HOME/.local/bin:$PATH"
```

Put that line in your shell's start-up file to keep it. An editor started from a desktop icon may not read that file, so give it the full path.

## What Mermarch can't do yet

- **Place things by hand.** See above.
- **Connect an element to itself.** You get an `E220`. Say it in a `tip`, or use a second element.
- **Draw left or up.** Directions are `right` and `down`.
- **Draw sequence diagrams, state machines, timelines or charts.** A [trace](traces.md) covers a numbered story through a system. For the others, use another tool.
- **Read your cloud.** It draws what you write, and doesn't look at what's running.
- **Colour its source in an editor.** There's a [language server](editors.md) and no VS Code extension.
- **Keep every drawing the same between versions.** Until version 1.0 a new release may move things. [Changes](changes.md) says when. Fix the version you use in [CI](ci.md).

## Report a problem

If none of this helps, [open an issue](https://github.com/thomasteoh/mermarch/issues) with the smallest source that shows it, the command you ran, and this:

```{.run}
mermarch version
```

Issues are public, so change the names first.

## See also

- [Errors and warnings](problems.md), by code.
- [Showing less](showing-less.md), for drawings that have grown too big.
- [Commands](commands.md), for every option.
