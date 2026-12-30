# Pictures that stand alone

A drawing for a slide, a poster or an email has no document around it, so it needs a title, a caption and an edge of its own.

`mermarch render --standalone` adds them. The words come from the file, so they stay with the design, and the options on the command say how this one picture comes out.

```{.mermarch .wide file="orders.mermarch" as="--standalone"}
title "How an order is paid for"
caption "Every payment goes through the gateway, so card details never reach the shop."
footer "Payments team" "Version 3" "30 December 2026"
legend right

shop = app "Web shop"
gateway = service "Card gateway" { tag cards }
ledger = database "Ledger" { tag cards }
history = dataset "Payment history" { status planned }
style tag cards { look solid; key "Holds card data" }

shop -> gateway "card token"
gateway -[writes]-> ledger
ledger -[data]-> history "nightly"
```

```{.run}
mermarch render orders.mermarch --standalone -o orders.png
```

Without `--standalone` the same file draws the way it always has. A document, a web page or a slide usually has its own heading and caption, and you wouldn't want both.

## What goes in the file

| Setting | Values | If you leave it out |
|---|---|---|
| `title` | Text | No title |
| `caption` | Text, shown under the drawing | No caption |
| `footer` | 1 to 6 texts, such as a team, a version and a date | No footer |
| `border` | `on`, `off` | `on` |
| `legend` | `bottom`, `top`, `left`, `right`, `none` | `bottom` |
| `logo` | A picture | No logo |

`caption`, `footer` and `border` only show in a standalone picture. `legend` always applies.

A logo moves up beside the title. Text is shown as you type it, so `**bold**` keeps its stars. Long text wraps.

A [named view](views.md) can have its own words. What it doesn't set comes from the file:

```{.mermarch .wide view=money as="--standalone"}
title "Bakery"
footer "Data team"
tills = source "Tills"
sales = dataset "Daily sales"
board = report "Morning report"
rota = app "Staff rota"
tills -[data]-> sales
sales -[serves]-> board
rota -> tills

view money "Where the money goes" {
  title "From the till to the report"
  caption "The rota is left out, because it holds no sales."
  only tills, sales, board
  direction right
}
```

## Where the legend goes

The legend explains line styles, planned parts and any style with a `key`. It sits under the drawing unless you move it.

```mermarch
legend left
till = app "Till"
stock = database "Stock"
report = report "Low stock" { status planned }
till -[writes]-> stock
till -> report
stock -[data]-> report
```

```mermarch
legend top
till = app "Till"
stock = database "Stock"
report = report "Low stock" { status planned }
till -[writes]-> stock
till -> report
stock -[data]-> report
```

`left` and `right` suit a tall drawing, and `top` suits a wide one. `legend none` takes it out. Do that only when the text around the picture says what the lines mean.

Numbered labels and references stay under the drawing, because they can be long. An [interactive page](interactive.md) keeps its own legend at the foot of the window, wherever this one goes.

`--legend` on the command wins over the file:

```{.run}
mermarch render orders.mermarch --legend none -o plain.svg
```

A misspelt place is an error:

```{.mermarch .fails}
legend rihgt
a -> b
```

## How large it comes out

`--size` sets the size of a PNG, PDF or SVG.

| Write | You get |
|---|---|
| `--size a4` | An A4 page, upright or on its side, whichever shows the drawing larger |
| `--size a3-landscape` | That paper, that way round. `-portrait` works too |
| `--size 1600x900` | Exactly that many pixels, which suits a slide |
| `--size 1600` | 1600 pixels wide, as high as the drawing needs |
| `--size 160mm` | 160 mm wide on paper. `cm` and `in` work too |
| `--size 160x90mm` | That size on paper |

The paper sizes are `a0` to `a6`, `letter`, `legal` and `tabloid`. They keep 10 mm clear all round, because few printers reach the edge.

With a width and a height, the drawing is as large as it can be and centred, and the border goes round the whole page. It's never stretched. When the file doesn't set `direction`, Mermarch picks the one that fills the page best.

```{.mermarch .drawing as="--standalone --size 1600x900" caption="The first example again, at 1600 by 900"}
include "orders.mermarch"
```

With no `--size`, a drawing shrinks to fit A4 and is never enlarged.

A warning tells you when titles would come out under 6 points at the size you asked for. Pixels are counted at 96 to the inch, so that's 8 pixels.

## How sharp a PNG is

`--density` is the number of dots per inch, from 30 to 1200. It only makes sense for a PNG. An SVG or a PDF is sharp at any size.

| You set | What `--density` does |
|---|---|
| A size on paper, such as `a4` or `160mm` | Decides how many pixels it takes. 300 if you leave it out |
| A size in pixels | Changes no pixels. It's noted in the file, so a printed document knows how large to make it |
| No size | Draws at the usual size with that many dots per inch |

```{.run}
mermarch render orders.mermarch --size a4 --density 150 -o draft.png
mermarch render orders.mermarch --size 1920x1080 --standalone -o slide.png
```

With neither option you get 3 pixels for each unit of the drawing, which is at least 288 dots per inch.

A2 at 600 dots is over 100 million pixels, and many programs won't open that. Past 200 million, Mermarch stops and says so.

## What's behind it

The page takes the theme's `paper` colour. To put a drawing on a coloured slide, leave the page out:

```{.run}
mermarch render orders.mermarch --background none -o clear.png
```

This works in PNG, SVG and PDF. Cards and containers keep their fill. So does the small patch behind each line's label, which stops the line running through the words. Pick a theme whose paper is close to what's behind, such as `--theme dark` for a dark slide, and the patches won't show.

| Write | The page is |
|---|---|
| `--background none` | See-through |
| `--background paper` | The theme's colour, even if the theme leaves it out |
| `--background "#F4F6F8"` | That colour. It's an error if the text would be hard to read on it |

## The frame, in a theme

How the edge looks belongs to the [theme](themes.md), so every picture from a team can match. This goes in a theme file, or in a block in the drawing:

```{.mermarch .wide as="--standalone"}
title "Nightly load"
theme soft {
  frame { border "#2B6C62"; width 2; radius 10; margin 32 }
}
direction right
tills = source "Tills"
lake = dataset "Raw sales" { tone bronze }
mart = dataset "Sales by day" { tone gold }
tills -[data]-> lake -[data]-> mart
```

| Setting | Values | If you leave it out |
|---|---|---|
| `border` | A colour | The theme's `border` |
| `width` | 0.5 to 6 | 1 |
| `radius` | 0 to 24 | 0 |
| `margin` | 8 to 96, the space inside the edge | 24 |

`background none` in a theme leaves the page out of every drawing that uses it. An interactive page always has one.

## Text in a PDF

Text in a PDF is real text. People can select it, search for it and copy it, and the fonts go in the file. The title and caption go in the file's properties too.

Some print shops and older programs have trouble with fonts. `--text outlines` draws each letter as a shape:

```{.run}
mermarch render orders.mermarch --size a3 --standalone --text outlines -o poster.pdf
```

It looks the same, but nobody can search it or copy from it. Keep the usual `--text letters` unless someone asks.

## Every option

| Option | svg | png | pdf | html | mermaid |
|---|---|---|---|---|---|
| `--standalone` | Yes | Yes | Yes | No | No |
| `--border B`, with `--standalone` | Yes | Yes | Yes | No | No |
| `--legend PLACE` | Yes | Yes | Yes | No | No |
| `--background B` | Yes | Yes | Yes | No | No |
| `--size S` | Yes | Yes | Yes | No | No |
| `--density N` | No | Yes | No | No | No |
| `--text T` | No | No | Yes | No | No |

An option that can't do anything for a format is an error, so you never wonder why it had no effect:

```{.run status=2}
mermarch render orders.mermarch --density 300 -o orders.pdf
```

These options are for `render`. For drawings in a Markdown file, set `caption` on the block, as in [documents](documents.md), and put `background none` or `legend` in the theme or the source.

In a web page, [`draw`](browser.md) takes `standalone: true`.

## See also

- [Themes](themes.md), for colours, fonts and the rest of the look.
- [Showing less](showing-less.md), when the words come out too small.
- [Commands](commands.md), for every option `render` takes.
