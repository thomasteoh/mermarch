# Focus view

The system redrawn around one element, with what leads to it on one side and what follows on the other.

Reach for this one before you change something. It answers "what does this touch, and what touches it?", and leaves out everything that has nothing to do with it.

```{.mermarch .wide}
shop = app "Web shop"
api = service "Orders API"
db = database "Orders"
report = report "Daily sales"
help = app "Help centre"
articles = database "Articles"
shop -> api
api -[writes]-> db
db -[data]-> report
help -> articles
focus db
```

The orders database has a heavy border because it's the focus. The help centre and its articles aren't joined to it, so they're gone.

Write `focus` and a name at the top level. The full form, `view focus` with a `focus` line, does the same.

## How it decides what goes where

1. It starts at the focus and walks back along the lines that arrive, then along the lines that arrive there, for three steps.
2. It walks forward the same way.
3. What it found going back goes on the left. What it found going forward goes on the right. The further away something is, the further out it sits.
4. Containers disappear, so their contents sit in the open. The question is about reach, and boxes would get in the way.
5. An element on the edge of the walk says how much lies beyond it, such as "+4 further on", in place of its second line. The end of the drawing isn't the end of the system.

It goes one direction at a time. Two reports fed by the same table don't appear in each other's focus, because neither leads to the other.

## Set how far it goes

`hops` counts steps each way. One step is the immediate neighbours, and it's the setting for a review of an interface.

```{.mermarch .wide file="shop.mermarch"}
title "Web shop"

front = group "Shop front" {
  web = app "Web shop"
  mobile = app "Mobile app"
  search = service "Search"
}
core = group "Order handling" {
  api = service "Orders API" "Takes and changes orders"
  pay = service "Payments"
  stock = service "Stock"
  db = database "Orders"
  events = queue "Order events"
}
after = group "After the sale" {
  owner "Fulfilment"
  pick = app "Warehouse app"
  mail = service "Emails"
  load = pipeline "Nightly load"
  sales = dataset "Daily sales" { tone gold }
  board = report "Sales dashboard"
}
bank = system "Card network"

front.web -> front.search
front.web -> core.api "Places an order"
front.mobile -> core.api "Places an order"
core.api -> core.pay "Charges"
core.api -> core.stock "Holds the items"
core.pay -> bank
core.api -[writes]-> core.db
core.api -[data]-> core.events
core.events -[data]-> after.pick
core.events -[data]-> after.mail
core.db -[data]-> after.load
after.load -[writes]-> after.sales
after.sales -[data]-> after.board

focus core.api
hops 1
```

The same file with the usual three hops shows where an order ends up:

```{.mermarch .wide}
include "shop.mermarch"
hops 3
```

Move the focus and the drawing turns around. From the sales dashboard, everything is on the left:

```{.mermarch .wide}
include "shop.mermarch"
focus after.board
hops 5
```

The last `focus` in a file wins, as with `view`.

## Focus on a container

A container stands as one card, and its insides are out of the way. Lines to or from anything inside it become lines to the card. When several join it to the same neighbour, they merge and the label says how many there are.

```{.mermarch .wide}
include "shop.mermarch"
focus core
hops 1
```

That's the interface list for Order handling. Two apps call it, it calls the card network, and three things take its data.

## One style of line

`lines` applies before the walk, so the steps only follow that style. Data lines from the Orders API leave payments and stock out:

```{.mermarch .wide}
include "shop.mermarch"
lines data
focus core.api
hops 4
```

Compare it with a [trace](traces.md#follow-data-up-or-down), which does a similar thing for data and keeps the containers.

## Styled, for a change request

A focus drawing suits a change request, with the change marked. Styles, `status` and tones carry over from the model.

```{.mermarch .wide}
include "shop.mermarch"
focus core.events
hops 2
extend after.mail { status planned }
extend core.events { style changing }
style changing { fill "#FFF1CC"; border "#C08A00"; key "Changes in this release" }
```

For the list of names and owners to tell, `mermarch impact` follows the same lines and prints it:

```run
mermarch impact shop.mermarch core.events
```

## A larger one

Harbour Freight has 19 elements. This is its revenue table with two steps each way. It's the same model that fills a page on [Layers](layers.md).

```{.mermarch .wide}
include "company.mermarch"
focus finance.revenue
hops 2
```

## Focus in the interactive page

You don't have to choose the element in advance. Double-click any element in the [interactive page](interactive.md) and it redraws around that one. Click another to move along, and Back returns. `--hops` sets how many steps those drawings show, for the page only:

```run
mermarch render shop.mermarch -o shop.html --hops 2
```

## Read a focus drawing

| Mark | Meaning |
|---|---|
| Heavy border | The focus |
| Left of it | What leads to it, nearest first |
| Right of it | What follows from it |
| "+2 further on" | Two more elements, past the last step shown |
| "3 connections" on a line | Several lines joined into one, because an end is a closed container |
| "5 elements inside" | A container standing as one card |

Everything else is as in a [flow](flow.md#read-a-flow).

An element can be on both sides at once if there's a loop. It's drawn once, and a line runs back to it.

## Settings

| Setting | Where | What it does |
|---|---|---|
| `focus x` | Top, or in a named view | The element, by its full name |
| `view focus`, `as focus` | Top, in a named view | The same, and needs a `focus` line as well |
| `hops 2` | Top, or in a view | Steps each way. 3 if you don't say |
| `lines` | Top, or in a view | Which styles to follow |
| `direction` | Top, or in a view | `right` unless you say `down` |
| `labels`, `show` | Top, or in a view | As in a flow |
| `--hops` | On the command line | Steps in the interactive page's own focus drawings |

`only`, `depth`, `trace` and `why` don't apply, because the focus and the hops already decide what's shown. Nor does a `layout` inside a container, as the containers are gone. `row` and `column` only change which names come first.

`focus` doesn't go with another type of view. Beside `view layers`, for example, it does nothing and you're warned. The exception is `view flow`, the usual type, which `focus` replaces.

## What goes wrong

More than one name is an error:

```{.mermarch .fails}
shop = app "Web shop"
api = service "Orders API"
shop -> api
focus shop, api
```

Put the two in a group and focus on that, or make two named views.

So is a name that doesn't exist. This error often means the element is inside a container and needs its full name:

```{.mermarch .fails}
core = group "Orders" { api = service "Orders API" }
shop = app "Web shop"
shop -> core.api
focus ap
```

An element with no lines gives you a drawing of one card. That isn't an error, but it usually means a connection is missing from the model.

A hub in the middle of everything fills the page even at one hop. Use `lines` to follow one style, or see the whole pattern in a [matrix](matrix.md).

## When to use another view

- You want the whole system, not one element's share: [flow](flow.md).
- You want lineage by column, or as a list you can copy: [traces](traces.md) and [lineage](lineage.md).
- You want the reason something exists, not what it touches: `why x`, in [show less](showing-less.md#why-something-is-there).

## See also

- [Named views](views.md#named-views), to keep a focus drawing for each part of a system
- [Migration](migration.md), which uses focus to plan what moves next
