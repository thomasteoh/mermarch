# Flow view

The default view, where arrows set the order and containers hold what belongs together.

Use a flow to answer "what happens, and in what order?" It follows connections from where they start to where they end, so a reader can run a finger along the drawing. You write elements and arrows, and never a position.

```mermarch
till = app "Till"
orders = service "Orders"
kitchen = report "Kitchen screen"
till -> orders -> kitchen
```

## How it decides what goes where

1. An element goes one step past whatever leads to it. If several lines arrive, the longest path wins.
2. Containers stay in one piece, and lines route around them rather than through them.
3. Elements with no order between them follow the order you declared them in.
4. Elements with no lines at all pack into a grid.
5. Cards in one drawing share a width, so rows and columns line up.

A loop can't be in order, so one of its lines points back. Here it's the baker asking for more flour.

```mermarch
direction right
orders = service "Orders"
bake = process "Bake"
stock = service "Stock"
supplier = person "Mill"
orders -> bake -> stock -> supplier
supplier -> bake "Delivers flour"
```

## Right or down

With no `direction`, Mermarch lays the drawing out both ways and keeps the one that prints larger on A4. Set it when a figure has to match its neighbours, or a slide is wide and a page is tall.

```mermarch
direction down
shop = app "Web shop"
pay = service "Payments"
bank = system "Bank"
ledger = database "Ledger"
shop -> pay "Card details"
pay -> bank "Charges"
pay -[writes]-> ledger
```

```mermarch
direction right
shop = app "Web shop"
pay = service "Payments"
bank = system "Bank"
ledger = database "Ledger"
shop -> pay "Card details"
pay -> bank "Charges"
pay -[writes]-> ledger
```

`LR`, `TB` and `TD` work too, for anyone arriving [from Mermaid](from-mermaid.md). Anything else is an error:

```{.mermarch .fails}
direction left
shop = app "Web shop"
pay = service "Payments"
shop -> pay
```

To swap left and right, turn the arrows around, since the order comes from them. `a <- b` puts `b` first.

## Containers

A line can end at something inside a container, or at the container itself. The first says "this one". The second says "all of it", and saves drawing the same line several times.

```mermarch
direction right
shop = app "Web shop"
bakery = group "Bakery" {
  oven = service "Oven schedule"
  shelf = service "Shelf count"
}
alarm = monitor "Alerts"
shop -> bakery.shelf "Is there any left?"
bakery -[logs_to]-> alarm
```

A container whose contents have no lines between them lays them out as a grid. Choose the number of columns with `layout grid`, or put it at the top level for the whole drawing.

```mermarch
stores = group "Bakeries" {
  layout grid 3
  for s in ["Harbour St", "Station", "Market", "Hilltop", "Riverside", "Airport"] {
    store[s] = app "{s}"
  }
}
orders = service "Orders"
stores -> orders "Sends each sale"
```

Lines win over a grid. If elements inside it are joined and aren't neighbours, the container goes back to a flow, with a warning:

```{.mermarch .fails}
bakery = group "Bakery" {
  layout grid 3
  mix = process "Mix"
  prove = process "Prove"
  bake = process "Bake"
  cool = process "Cool"
}
bakery.mix -> bakery.bake
```

`row` and `column` line up elements that arrows leave loose. [Positions](positions.md) covers those rules.

## Labels

Short labels sit on their lines. When there are more than six, or one is wider than about 16 characters, they all become numbers with a key underneath. That keeps long sentences from pushing cards apart.

```mermarch
direction down
customer = person "Customer"
shop = app "Web shop"
orders = service "Orders"
kitchen = report "Kitchen screen"
customer -> shop "Picks a cake and a collection time"
shop -> orders "Sends the order once the card clears"
orders -> kitchen "Shows it at the top of the list"
```

`labels inline` or `labels numbered` forces one or the other. Inline suits a drawing that runs down, because the words sit in the space between rows. In one that runs right, every long label pushes two cards apart.

```mermarch
direction down
labels inline
customer = person "Customer"
shop = app "Web shop"
orders = service "Orders"
kitchen = report "Kitchen screen"
customer -> shop "Picks a cake and a collection time"
shop -> orders "Sends the order once the card clears"
orders -> kitchen "Shows it at the top of the list"
```

There's more on wording and markup in [labels](labels.md).

## A realistic one: a bakery chain

Online orders, tills, a kitchen screen and nightly numbers for head office. The relation in brackets picks each line's style, so requests, data, access and operations stay apart without any styling.

```{.mermarch .wide file="bakery.mermarch"}
title "Bakery orders"

customer = person "Customer"
till = app "Till" "One in each bakery"
online = group "Online" {
  site = app "Web shop" "Order ahead"
  api = service "Orders API"
  db = database "Orders"
}
office = group "Head office" {
  load = pipeline "Nightly load"
  sales = dataset "Daily sales" "One row per bakery" { tone gold }
  pack = report "Morning report"
}
screen = report "Kitchen screen" "What to bake next"
pay = system "Card payments"
signin = identity "Sign-in"

customer -> online.site "Orders"
customer -> till "Buys"
online.site -> online.api
till -> online.api
online.site -[access]-> signin
online.api -> pay "Charges"
online.api -[writes]-> online.db
online.db -[data]-> screen
online.db -[data]-> office.load
office.load -[writes]-> office.sales
office.sales -[data]-> office.pack
```

### The same model, one style of line

`lines data` drops the other styles, and any card that had only those. What's left is the data path, in the same order.

```mermarch
include "bakery.mermarch"
lines data
```

### The same model, with widths and a style

`volume` sets how wide a line is, on a scale shared by the drawing. `status planned` draws a line hollow and a card with a dashed edge. A `style` rule picks out one thing without touching the elements.

```{.mermarch .wide}
direction right
tills = source "Tills" "42 bakeries"
site = source "Web shop"
stock = source "Stock counts" { status planned }
load = pipeline "Nightly load"
sales = dataset "Daily sales" { tag "critical" }
pack = report "Morning report"
tills -[data]-> load { volume "18 GB/day" }
site -[data]-> load { volume "2 GB/day" }
stock -[data]-> load { status planned }
load -[writes]-> sales { volume "3 GB/day" }
sales -[data]-> pack { volume "200 MB/day" }
style tag "critical" { look solid; accent "#8A3B12"; key "Must be ready by 6am" }
```

## Read a flow

| Mark | Meaning |
|---|---|
| Solid grey line | A request, one thing asks another |
| Solid blue line | Data moves |
| Dashed purple line | Access: sign-in, grants, permission |
| Dotted grey line, hollow arrow | Operations: runs on, logs to, deploys |
| Little arrow partway along a line | Which way a long line runs |
| A bump where two lines cross | They pass each other and don't join |
| Lines that merge before an arrowhead | They end at the same element, and have the same style |
| A shaded box with a title | A container |
| A dashed card or a hollow line | `status planned` |
| Small dot on a card | Its `tone`, such as bronze, silver or gold |
| A numbered disc | A label, spelt out in the key |

The legend under the drawing lists only what the drawing uses. Colours come from the [theme](themes.md).

## Settings

| Setting | Choices | What it changes |
|---|---|---|
| `direction` | `right`, `down` | Which way lines run. Unset, it takes the one that prints larger |
| `labels` | `inline`, `numbered` | Words on the lines, or in a key |
| `layout` | `flow`, `grid`, `grid 3` | How the drawing or one container arranges what's inside |
| `row a, b`, `column a, b` | Two or more elements in one container | Lines them up |
| `depth` | A number | Closes containers below that level |
| `only` | Elements | Keeps those and everything in them |
| `lines` | `requests`, `data`, `access`, `operations`, `all` | Keeps those styles |
| `show` | `columns`, `keys`, `formulas` | Lists them on cards |
| `follow` | A trace | Numbers its steps and fades the rest |
| `weight`, `volume` | On a connection | Line width |
| `density` | `normal`, `compact` | Smaller cards, set in a theme block |

`depth`, `only` and `lines` have a page of their own, [show less](showing-less.md).

## When it gets crowded

A flow is comfortable up to about 25 cards. Past that, lines get long and titles get small. `mermarch check` measures it and fails when titles would print under 6 points on A4.

This one has 40 services that each call one shared service, and it's an error because nobody could read it on paper:

```{.mermarch .fails}
direction right
hub = service "Hub"
for i in range(1, 40) {
  s[i] = service "Service {i}"
  s[i] -> hub
}
```

In the order I'd try them:

1. Look for a line that runs back against the rest. Often a container holds both the start and the end of a story, such as a till and a kitchen screen in one box called "Bakery", and splitting it straightens everything.
2. `lines data` or `lines requests`. Two kinds of story in one drawing is the usual cause.
3. `depth 1`, to close the containers.
4. `only` with one part of the system, and a second figure for the next part.
5. A different view. A [matrix](matrix.md) stays readable with hundreds of lines.

There's a hard stop as well. When lines pass too many other cards, a flow would take too long to arrange and nobody could follow it, so Mermarch draws [layers](layers.md) and tells you. Sixty services that all call each other get this warning:

```{.mermarch .fails}
min_text 1
for i in range(1, 60) { s[i] = service "Service {i}" }
for i in range(1, 60) {
  for j in range(1, 60) where j > i { s[i] -> s[j] }
}
```

One more message you may meet. Joining an element to itself, or to a container it's in, is an error:

```{.mermarch .fails}
orders = service "Orders"
orders -> orders "Tries again"
```

Put the retry in the element's detail, or give the queue it goes through an element of its own.

## When to use another view

- You want fixed positions that don't move as the model grows: [board](board.md).
- The question is about ownership or layers, not order: [layers](layers.md) or [map](map.md).
- You only care about one element: [focus](focus.md).
- Every line is data, and there are many sources: [transit](transit.md).

## See also

- [Connections](connections.md), for relations and line ends
- [Positions](positions.md), for `row`, `column` and grids
- [Traces](traces.md), to number the steps of one path
- [Views](views.md), to compare all ten
