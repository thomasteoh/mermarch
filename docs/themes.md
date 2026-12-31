# Themes

A theme sets the colours, fonts, line styles and spacing of a whole drawing, and is written in the same language as the model.

Name one with `theme`. The rest of the file stays the same.

```mermarch
theme blueprint
direction right
shop = source "Web shop"
raw = dataset "Raw orders" { tone bronze }
gold = dataset "Daily sales" { tone gold }
shop -[data]-> raw -[data]-> gold
```

A theme is about the whole page. To make one kind of element stand out, or anything with a certain tag or owner, write a [style](styles.md) instead. A theme file can hold styles too, which is how a house look usually works.

## The built-in themes

There are five. They're drawn here from one file, so you can compare them.

```{.mermarch .source file="orders.mermarch"}
title "Online orders"
buyer = person "Customer"
shop = group "Web shop" {
  site = app "Storefront"
  api = service "Orders service" { meta "svc-orders" }
  site -> api "places an order"
}
db = database "Orders"
sales = dataset "Daily sales" { tone gold }
ops = monitor "Logs"
staff = role "Shop staff"
buyer -> shop.site
shop.api -[writes]-> db
db -[data]-> sales "Nightly"
staff -[access]-> sales
shop.api -[logs_to]-> ops
```

### Clean

The default. Dark text on white, with a quiet blue for icons.

```{.mermarch .drawing caption="theme clean"}
include "orders.mermarch"
```

### Dark

Light text on a dark page, for screens and dark slides.

```{.mermarch .drawing theme=dark caption="theme dark"}
include "orders.mermarch"
```

### Print

Black and white. Dash and weight tell the lines apart, so a photocopy still reads.

```{.mermarch .drawing theme=print caption="theme print"}
include "orders.mermarch"
```

### Blueprint

White lines on blue, with square corners and outlined cards.

```{.mermarch .drawing theme=blueprint caption="theme blueprint"}
include "orders.mermarch"
```

### Soft

Rounded cards with a stripe down the side. The stripe's colour shows the layer: business, application, data and so on.

```{.mermarch .drawing theme=soft caption="theme soft"}
include "orders.mermarch"
```

`clean` can also be written `default`. A name that isn't one of these is an error, with a suggestion when you're close:

```{.mermarch .fails}
theme drak
shop -> orders
```

## Change a few things in the drawing

`theme` takes a block. Anything in it changes that part of the theme and leaves the rest alone. Without a name, the block changes the clean theme, or the one in your [project file](project-file.md).

```mermarch
theme soft {
  radius 3
  glyph "#7A3E12"
  line data { colour "#B4540A"; width 2.4 }
}
direction right
oven = source "Oven sensors"
temps = dataset "Bake temperatures"
board = report "Morning board"
oven -[data]-> temps -[serves]-> board
```

This suits a one-off. Once a second drawing needs the same block, move it to a file.

## Write a theme file

A theme file holds the same settings as the block, one a line. This one is for an invented bakery chain.

```{.mermarch .theme file="bakery.mermarch"}
# Colours used in more than one place.
let crust = "#7A3E12"
let berry = "#9B2242"

ink "#2B211B"
muted "#665A52"
border "#D9CDBF"
surfaces "#FBF6EE", "#F3EADC"
glyph crust
badge crust
radius 8

line data { colour "#B4540A"; width 2.4 }
line access { colour berry }

style dataset { shape cylinder }
style tag "critical" { look solid; accent berry; key "Critical" }
```

Point a drawing at it by its file name. The path starts from the drawing's own folder.

```{.mermarch .wide}
theme "bakery.mermarch"
direction right
tills = source "Shop tills" { tag "critical" }
stores = group "Head office" {
  sales = dataset "Sales by store"
  plan = service "Baking plan"
  sales -[data]-> plan
}
bakers = role "Bakers"
tills -[data]-> stores.sales "Every hour"
bakers -[access]-> stores.plan
```

A name with a full stop in it is a file. A name without one is a built-in theme. A theme file can hold `let`, `for` and `if`, but no elements and no connections. `mermarch check bakery.mermarch` judges it as a theme.

```{.mermarch .theme}
paper "#FFFFFF"
for l in ["application", "data"] {
  layer l "#1C6245"
}
```

## Every setting

| Setting | What it takes | What it changes |
|---|---|---|
| `paper` | A colour | The page |
| `ink` | A colour | Main text |
| `muted` | A colour | Second lines and small labels |
| `border` | A colour | The edge of cards and containers |
| `card` | A colour | The fill of a card |
| `surfaces` | Two colours | The fill of containers, then of containers inside them. Deeper ones take turns |
| `glyph` | A colour | Icons, and the accent a style falls back on |
| `badge` | A colour | The numbered circles for steps. Their text turns black or white to suit |
| `layer` | A layer and a colour | The bands of a [layers view](layers.md). The pale fill is worked out from it |
| `regions` | 1 to 24 colours | The territories of a [map](map.md), used again when they run out |
| `line` | A line style and a block | See [line styles](#line-styles) |
| `radius` | 0 to 16 | How round corners are |
| `density` | `normal`, `compact` | How much space there is |
| `font` | See [fonts](#fonts) | The typefaces |
| `style` | See [styles](styles.md) | How some elements look |
| `background` | `paper`, `none` | Whether there's a page behind the drawing at all. See [pictures that stand alone](standalone.md#whats-behind-it) |
| `frame` | A block | The edge of a [standalone picture](standalone.md#the-frame-in-a-theme) |
| `interact` | A block | How an [interactive page](interactive.md) behaves |
| `extends` | A theme name or file | What this theme starts from |

A colour is six hex digits after a `#`, in quotes, or a name set with `let`. Colour words such as `red` don't work, and using one is an error:

```{.mermarch .fails}
theme { ink navy }
shop -> orders
```

The layers are `intent`, `business`, `application`, `data`, `platform` and `governance`. Here they are with three colours changed.

```{.mermarch .wide}
theme {
  layer business "#8A1C4A"
  layer application "#0F5C6E"
  layer data "#4B5D0B"
}
view layers
riders = team "Riders" { domain "Hire" }
app1 = app "Hire app" { domain "Hire" }
trips = dataset "Trips" { domain "Hire" }
crew = team "Repair crew" { domain "Workshop" }
jobs = app "Repair jobs" { domain "Workshop" }
faults = dataset "Bike faults" { domain "Workshop" }
riders -> app1
app1 -[writes]-> trips
crew -> jobs
jobs -[writes]-> faults
```

## Line styles

Every line belongs to one of four styles, picked by its relation. A reader who learns four lines can read any drawing, so a theme changes how the four look and can't add a fifth.

| Style | Used for | Clean theme |
|---|---|---|
| `requests` | `calls` and a plain `->` | Grey, solid, 1.5 wide |
| `data` | `reads`, `writes`, `data`, `derives`, `serves` | Blue, solid, 2 wide |
| `access` | `grants`, `member_of`, `governed_by` | Purple, dashed, 1.5 wide |
| `operations` | `runs_on`, `stored_in`, `logs_to` and others | Grey, dotted, 1.5 wide |

`line NAME { }` takes `colour`, `width` from 0.75 to 4 and `dash`, which is `solid`, `dashed`, `dotted` or `long`.

```mermarch
theme {
  line requests { dash long }
  line data { colour "#0B6B3A"; width 3 }
  line access { colour "#A3231A"; dash dotted; width 2.2 }
}
direction right
a = app "Loans desk"
b = service "Catalogue"
c = dataset "Loans"
d = role "Librarians"
a -> b "looks up"
b -[writes]-> c "saves"
d -[access]-> c "may read"
```

Two styles have to differ by more than colour, because some readers can't see the difference and some printers have no colour. Change the dash, or make the widths differ by 0.5. Two that are too alike are an error:

```{.mermarch .fails}
theme { line data { width 1.5 } }
shop -> orders
```

## Density

`density compact` gives smaller gaps and smaller cards. Use it when a drawing has to share a page with text.

```{.mermarch caption="density normal"}
direction right
a = app "Kiosk" "Self-service"
b = service "Hire service" "Bikes and docks"
c = database "Hires"
a -> b -[writes]-> c
```

```{.mermarch caption="density compact"}
theme { density compact }
direction right
a = app "Kiosk" "Self-service"
b = service "Hire service" "Bikes and docks"
c = database "Hires"
a -> b -[writes]-> c
```

## Build on another theme

`extends` starts from another theme, built in or a file. Everything after it changes that base. It has to come first, because later lines win.

```{.mermarch .theme file="bakery-print.mermarch"}
extends "bakery.mermarch"
paper "#FFFFFF"
surfaces "#F6F6F6", "#ECECEC"
density compact
```

```{.mermarch theme="bakery-print.mermarch"}
direction right
tills = source "Shop tills"
sales = dataset "Sales by store" { tag "critical" }
plan = service "Baking plan"
tills -[data]-> sales -[data]-> plan
```

A common arrangement is one theme for the brand, and small files that extend it for slides and print. A theme that extends itself is an error, however many files the loop goes through. `extends` works only in a theme file. In a drawing, write the base after `theme`, as in `theme dark { ... }`.

## Fonts

Source Sans 3 and JetBrains Mono are built in, and cover Latin, Greek and common symbols. For another typeface, put its files in the project and name them:

```{.mermarch .part}
font sans "Brand Sans" "fonts/regular.ttf" "fonts/semibold.ttf" "fonts/italic.ttf"
font mono "Brand Mono" "fonts/mono.ttf"
```

- The files are TTF or OTF, up to 8 MB each. Paths start from the theme file's folder and can't leave the project.
- `sans` takes a regular file and a semibold one, and an italic if you have it. `mono` takes one file.
- Letters are measured from these files, so boxes fit the words. The letters a drawing uses go inside the SVG, HTML and PDF, so it looks the same on a computer without the font.
- A font's licence has to allow embedding. That's yours to check.

You can also give a name with no files. The drawing then uses whatever font of that name the reader has, but the boxes are still measured with the built-in one, so text can sit loosely or tightly. Name the files whenever you have them.

A character that no font has is a warning, so you find out before your reader does:

```{.mermarch .fails}
shop = app "ร้านหนังสือ"
```

A font file that isn't there is an error, and stops the drawing:

```{.mermarch .fails}
theme { font sans "Brand" "fonts/regular.ttf" "fonts/semibold.ttf" }
shop -> orders
```

## Colours that can't be read

Mermarch works out the contrast between every text colour and what's behind it, using the WCAG formula. Text needs 4.5 to 1. Icons and lines need 3 to 1. A theme that falls short is an error, with the numbers, and nothing is drawn:

```{.mermarch .fails}
theme { ink "#9AA5AE"; line data { colour "#CFE3F2" } }
shop -> orders
```

It's an error because a pale grey that looks fine on your screen disappears on a projector. If brand colours don't pass, keep them for `badge`, or for a solid [style](styles.md), where the text colour is chosen for you.

## Choose a theme

A theme can come from three places. The first one that's there wins.

1. `--theme` on the command line, such as `mermarch render orders.mermarch --theme dark -o orders.png`.
2. `theme` in the drawing.
3. `theme` in the project file, `mermarch.json`.

Put the usual theme in the project file, so drawings needn't mention it. Mermarch looks for that file beside the drawing, then in each folder above.

```{.json file="mermarch.json"}
{ "theme": "bakery.mermarch" }
```

This drawing names no theme, and gets the bakery's:

```mermarch
direction right
flour = source "Flour supplier"
stock = dataset "Stock on hand"
flour -[data]-> stock "Weekly"
```

`--theme` replaces both the drawing's `theme` line and what's in its block, so one source can make a slide and a printed page. The drawing's own `style` rules and `interact` settings stay, because they carry meaning. This drawing asks for blueprint, and is drawn with `--theme print`:

```{.mermarch theme=print}
theme blueprint { radius 12 }
direction right
till = app "Till" { tag "critical" }
bank = system "Card payments"
till -> bank
style tag "critical" { look solid; accent "#9B2242" }
```

A theme file on the command line can be anywhere on your computer. One named in a drawing has to be inside the project's folder.

## The older JSON form

A theme can also be a `.json` file with `paper`, `ink`, `muted`, `border`, `card`, `glyph`, `badge`, `surfaces`, `sans`, `mono` and a colour for each of `request`, `data`, `access` and `operations`. It can't set widths, layers, styles or anything else, so use the form above for a new theme.

## See also

- [Styles](styles.md) change how some elements look, and add them to the legend.
- [Icons](icons.md) covers logos, pictures and icon packs.
- [Project file](project-file.md) lists everything `mermarch.json` can hold.
- [Documents](documents.md) covers drawings inside Markdown, Word and PDF.
