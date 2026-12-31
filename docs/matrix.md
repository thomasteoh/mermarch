# Matrix view

Every connection as a mark in a grid, with sources down the side and targets across the top.

A matrix answers "is there a line from A to B?" in the time it takes to find a row and a column. It has no lines to follow, so it stays readable with hundreds of connections. An empty cell is an answer too, and no other view gives you that.

```mermarch
view matrix
till = app "Till"
site = app "Web shop"
orders = service "Orders"
stock = service "Stock"
db = database "Sales"
till -> orders
till -> stock
site -> orders
orders -> stock
orders -[writes]-> db
```

Read it as a sentence, from the side to the top: "Till" to "Stock", yes. "Web shop" to "Stock", no. That gap may be why the web shop sells things that have run out.

## How it decides what goes where

- An element with a line leaving it gets a row. An element with a line arriving gets a column. Many have both, and one with no lines has neither.
- Rows and columns follow the order in the file. Elements in the same container stay together under its name.
- Each style of line has its own mark, so a cell with two marks holds two kinds of connection. Several lines of one style between the same two elements share a mark.
- A line with an arrow at both ends counts twice, once in each direction.
- A line to a container marks the container's own row or column, which is the shaded one with its name.

With up to seven columns, the headings sit level and the cells are wide. With more, the headings tilt and the cells shrink, to fit the width of a page.

| Mark | Style |
|---|---|
| Grey square | Request |
| Blue circle | Data |
| Purple diamond | Access |
| Grey triangle | Operations |

The shapes differ as well as the colours, so it still reads in black and white.

## Containers

Elements in a container sit under its name. A line that ends at the container goes in the shaded row or column, since it's a fact about all of them.

```mermarch
view matrix
shops = group "Bakeries" {
  till = app "Till"
  screen = app "Kitchen screen"
}
back = group "Head office" {
  orders = service "Orders"
  sales = dataset "Daily sales"
}
signin = identity "Sign-in"
shops -[access]-> signin
shops.till -> back.orders
back.orders -[writes]-> back.sales
back.orders -> shops.screen
```

"Bakeries" to "Sign-in" is one connection for everything in the bakeries, so it's one mark and not two.

## Two styles in a cell, both ways, and doubt

```mermarch
view matrix
site = app "Web shop"
orders = service "Orders"
stock = service "Stock"
mill = system "Flour mill"
site -> orders
site -[reads]-> orders
orders <-> stock
stock -> mill "Weekly order" { status unconfirmed }
```

The web shop both calls Orders and reads data from it. Orders and Stock call each other, which puts a mark on each side of the diagonal. Nobody has confirmed how the mill gets its orders, so that one has a question mark.

## A realistic one: a bike hire scheme

Twenty elements in five containers. The same model as a flow would need a second look at every crossing.

```{.mermarch .wide file="bikes.mermarch"}
title "Bike hire, what talks to what"
view matrix

street = group "On the street" {
  phone = app "Rider app"
  docks = source "Docks"
  van = app "Van app"
}
rides = group "Rides" {
  api = service "Ride API"
  events = queue "Dock events"
  price = service "Pricing"
  db = database "Rides"
}
fleet = group "Fleet" {
  plan = service "Van planner"
  repair = app "Repairs"
  bikes = database "Bikes"
}
money = group "Money" {
  pay = service "Payments"
  refund = app "Refunds"
  ledger = database "Ledger"
}
insight = group "Reporting" {
  load = pipeline "Nightly load"
  facts = dataset "Ride facts"
  usage = report "Dock usage"
  takings = report "Takings"
}
signin = identity "Sign-in"
logs = monitor "Monitoring"
bank = system "Card network"

street.phone -> rides.api
street.phone -[access]-> signin
street.docks -[data]-> rides.events
street.van -> fleet.plan
street.van -[access]-> signin
rides.api -> rides.price
rides.api -> money.pay
rides.api -[writes]-> rides.db
rides.api -[logs_to]-> logs
rides.events -[data]-> rides.db
rides.events -[data]-> fleet.plan
fleet.plan -[reads]-> fleet.bikes
fleet.plan -[logs_to]-> logs
fleet.repair -[writes]-> fleet.bikes
fleet.repair -[access]-> signin
money.pay -> bank
money.pay -[writes]-> money.ledger
money.pay -[logs_to]-> logs
money.refund -> money.pay
money.refund -[access]-> signin
rides.db -[data]-> insight.load
fleet.bikes -[data]-> insight.load
money.ledger -[data]-> insight.load
insight.load -[writes]-> insight.facts
insight.facts -[data]-> insight.usage
insight.facts -[data]-> insight.takings
```

Now ask it things. Which systems skip sign-in? Read the Sign-in column and look for the apps that aren't there. What does the nightly load depend on? Three marks in its column. What happens if Payments stops? Its column says who calls it, and its row says what it needs.

### One style

`lines` makes a smaller grid for one question. Here's who signs in and who sends logs.

```mermarch
include "bikes.mermarch"
lines access, operations
```

### Groups instead of elements

`depth 1` closes the containers, so the grid shows which areas depend on which. Lines inside an area go, and the rest gather on the area.

```mermarch
include "bikes.mermarch"
depth 1
lines requests, data
```

Those marks have counts behind them. In the interactive page, point at one to see how many connections it stands for.

### A trace through the grid

`follow` puts the number of each step beside its mark, and fades the others.

```{.mermarch .wide}
include "bikes.mermarch"
lines data
trace night "Overnight" {
  street.docks -> rides.events "Every lock and unlock" -> rides.db "Saved as rides" -> insight.load "At 2am" -> insight.facts "One row per ride" -> insight.usage "By 6am"
}
follow night
```

## A big one

Twenty-four services with 38 calls between them, written as a list and a loop. As a flow, nearly every line would cross several others.

```{.mermarch .wide}
view matrix
let calls = [
  { from: 1, to: [4, 9, 12] }, { from: 2, to: [4, 7, 15] }, { from: 3, to: [4, 11] },
  { from: 4, to: [16, 17] }, { from: 5, to: [4, 16, 18] }, { from: 6, to: [13, 17, 19] },
  { from: 7, to: [16, 20] }, { from: 8, to: [4, 14, 21] }, { from: 9, to: [16, 22] },
  { from: 10, to: [4, 13, 17] }, { from: 11, to: [16, 23] }, { from: 12, to: [17, 24] },
  { from: 13, to: [16, 18] }, { from: 14, to: [16, 19, 20] }, { from: 15, to: [16, 21, 24] },
]
for i in range(1, 24) { s[i] = service "Service {i}" }
for c in calls { for t in c.to { s[c.from] -> s[t] } }
```

Two columns stand out, 4 and 16. That's how a matrix shows a hub: a full column is something everyone leans on, and a full row is something that leans on everyone.

## Settings

| Setting | Where | What it does |
|---|---|---|
| `view matrix` | Top. In a named view, `as matrix` | Draws this view |
| `lines` | Top, or in a view | Which styles get marks |
| `only`, `depth` | Top, or in a view | Fewer rows and columns |
| `follow` | Top, or in a view | Numbers a [trace](traces.md) |
| `status` | On a line | `planned` draws a hollow mark, `unconfirmed` adds a question mark |

`direction`, `layout`, `labels`, `row` and `column` have no effect. Change the order of rows by changing the order of the file. Labels aren't drawn. They're in the tooltips.

Widths and volumes don't show in a mark. If those matter, use a [flow](flow.md).

## What goes wrong

Nothing to put in it. A matrix is made of connections, so a model with none gives an empty drawing and a warning:

```{.mermarch .fails}
view matrix
till = app "Till"
orders = service "Orders"
```

Too many columns to print. The warning gives the size of the grid and what the words would come out at:

```{.mermarch .fails}
view matrix
for i in range(1, 60) {
  a[i] = app "App {i}"
  t[i] = dataset "Table {i}"
  a[i] -[writes]-> t[i]
}
```

`depth 1` is the best first try, as it usually cuts the grid to under ten a side. On a screen the size doesn't matter much, because the interactive page can zoom.

## When to use another view

- The order matters: [flow](flow.md) or a [trace](traces.md).
- You only need one row and one column of it: [focus](focus.md) with `hops 1`.
- You want it as text for a document: `mermarch table connections`, in [tables](tables.md).

## See also

- [Integration](integration.md) and [microservices](microservices.md), two worked examples with a matrix
- [Show less](showing-less.md), for `depth` and `lines`
- [Views](views.md), to compare all ten
