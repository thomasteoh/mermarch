# Transit view

Data lines drawn as a train map, with a colour for each source or each named trace.

A transit map answers "where does the data in this report come from?" for people who'd never read a pipeline diagram. Everybody has used one. You pick a colour, follow it across, and note where it changes trains.

```mermarch
view transit
tills = source "Tills"
site = source "Web shop"
orders = dataset "Orders"
sales = dataset "Daily sales" { tone gold }
report = report "Morning report"
tills -[data]-> orders
site -[data]-> orders
orders -[data]-> sales
sales -[data]-> report
```

Two sources, so two colours. They run together from Orders onwards, because that's where the data mixes.

## How it decides what goes where

- **Only data lines count.** Those are the relations `data`, `reads`, `writes`, `derives` and `serves`. Requests, access and operations are left out, along with anything that has no data line.
- **Every element on a data line is a station.** Its column is the most steps it can be from a start, so data always runs left to right.
- **A colour is a source.** Each station that nothing feeds starts a line in its own colour, and the colour goes everywhere its data can reach.
- **If the file has named traces, a colour is a trace instead.** Stations on no trace stay, on a grey line.
- **Lines run level**, turn once between two columns, and run side by side where they share a stretch.
- **A column gets a title** when its stations have something in common: the same `tone`, the same container, or the same kind.

Labels, details and containers aren't drawn. A station is a name and a mark, and the mark stretches when several lines stop there.

## Colour by trace

Colouring by source is right when the question is "what goes into this?" When the question is about a few particular journeys, name them. Each [trace](traces.md) becomes a line of its own.

```mermarch
view transit
tills = source "Tills"
site = source "Web shop"
orders = dataset "Orders"
sales = dataset "Daily sales" { tone gold }
stock = dataset "Stock plan" { tone gold }
report = report "Morning report"
bake = report "Bake list"
tills -[data]-> orders
site -[data]-> orders
orders -[data]-> sales -[data]-> report
orders -[data]-> stock -[data]-> bake
trace money "Takings" { tills -> orders -> sales -> report }
trace bread "What to bake" { site -> orders -> stock -> bake }
```

## Containers and loops

A line that ends at a container makes the container a station, joined on to what's inside. A loop can't run left to right all the way, so its return line carries an arrow.

```mermarch
view transit
shop = source "Web shop"
lake = group "Lake" {
  raw = dataset "Raw"
  clean = dataset "Clean"
  raw -[data]-> clean
}
forecast = pipeline "Forecast"
shop -[data]-> lake
lake.clean -[data]-> forecast
forecast -[data]-> lake.clean "Corrections"
```

## A realistic one: a bakery chain's lakehouse

Five sources, three quality levels and four reports. The tones give the columns their names.

```{.mermarch .wide file="lake.mermarch"}
title "Bakery data, from till to report"
view transit

tills = source "Tills"
site = source "Web shop"
vans = source "Delivery vans"
stock = source "Stock counts"
staff = source "Rosters"

raw = group "Raw" {
  sales = dataset "Raw sales" { tone bronze }
  drops = dataset "Raw drops" { tone bronze }
  counts = dataset "Raw counts" { tone bronze }
  shifts = dataset "Raw shifts" { tone bronze }
}
clean = group "Cleaned" {
  orders = dataset "Orders" { tone silver }
  stock = dataset "Stock" { tone silver }
  hours = dataset "Hours worked" { tone silver }
}
gold = group "Ready to use" {
  sales = dataset "Daily sales" { tone gold }
  waste = dataset "Waste" { tone gold }
  labour = dataset "Labour cost" { tone gold }
}
morning = report "Morning report"
bake = report "Bake list"
margin = report "Margin by shop"

tills -[data]-> raw.sales
site -[data]-> raw.sales
vans -[data]-> raw.drops
stock -[data]-> raw.counts
staff -[data]-> raw.shifts
raw.sales -[data]-> clean.orders
raw.drops -[data]-> clean.stock
raw.counts -[data]-> clean.stock
raw.shifts -[data]-> clean.hours
clean.orders -[data]-> gold.sales
clean.stock -[data]-> gold.waste
clean.hours -[data]-> gold.labour
gold.sales -[data]-> morning
gold.sales -[data]-> margin
gold.waste -[data]-> bake
gold.labour -[data]-> margin
```

Start at a report and read back. The margin report carries the colours of the tills, the web shop and the rosters. It has no stock in it, so a stock count that's late doesn't hold it up.

### What one report needs

`trace` with `up` keeps only what feeds an element. On a map, that's the network with the other lines switched off.

```{.mermarch .wide}
include "lake.mermarch"
trace margin up
```

### Named journeys

The same model with two traces. Stations that neither one calls at are still there on the grey line, so you can see what's being left out.

```{.mermarch .wide}
include "lake.mermarch"
trace takings "Takings, ready by 7am" { tills -> raw.sales -> clean.orders -> gold.sales -> morning }
trace waste "Yesterday's waste" { vans -> raw.drops -> clean.stock -> gold.waste -> bake }
```

### Numbered steps

Add `follow` to number one of them and put its notes in a key.

```{.mermarch .wide}
include "lake.mermarch"
only tills, site, raw.sales, clean.orders, gold.sales, morning, margin
trace takings "Takings" {
  tills -> raw.sales "Sent every 15 minutes" -> clean.orders "Refunds taken off" -> gold.sales "Added up at 5am" -> morning "Read at 7am"
}
follow takings
```

### Planned and unconfirmed

A new source that hasn't been built is a dashed line to a station with a dotted edge. A question mark says nobody has checked.

```{.mermarch .wide}
include "lake.mermarch"
only tills, stock, raw.sales, raw.counts, clean, gold.sales, gold.waste, bake, morning
app = source "Rider app" { status planned }
extend stock { status unconfirmed }
app -[data]-> raw.sales { status planned }
only app
```

## Read a transit map

| Mark | Meaning |
|---|---|
| A coloured line | The data of one source, or one trace |
| A white disc | A station: one table, file, job or report |
| A long white mark | A station where several lines stop |
| A coloured dot in a station | Its tone, such as bronze or gold |
| Two lines side by side | Data from both takes this step |
| Thin double lines | More colours, once the first six are used |
| Dashes | Planned |
| An arrow on a line | It runs right to left |
| Grey | On no trace, or one of too many sources |

One warning about reading it. A colour says that data *can* get there along these lines. It doesn't say which columns do. For that, ask `mermarch trace` about a column, as [lineage](lineage.md) explains.

## Settings

| Setting | Where | What it does |
|---|---|---|
| `view transit` | Top. In a named view, `as transit` | Draws this view |
| `trace name "Label" { a -> b }` | Top | Gives a journey its own colour |
| `trace x up`, `trace x down` | Top, or in a view | Keeps what feeds an element, or what it feeds |
| `follow name` | Top, or in a view | Numbers a trace |
| `only`, `depth` | Top, or in a view | Fewer stations |
| `tone` | Element | A dot, and the column's title when they all agree |
| `status` | Element or line | Planned or unconfirmed |

`direction` and `layout` do nothing. A transit map always runs left to right. Styles don't change a line's colour, since that says which source it is.

## What goes wrong

No data lines. A plain arrow is a request, and this view doesn't draw those, so there's a warning:

```{.mermarch .fails}
view transit
tills = source "Tills"
orders = dataset "Orders"
tills -> orders
```

Write `-[data]->` when data moves.

Too many sources. Twelve colours is the most that anyone can tell apart. Beyond that eleven get their own, the rest share a grey one, and there's a warning:

```{.mermarch .fails}
view transit
sales = dataset "Daily sales"
for i in range(1, 15) {
  till[i] = source "Till {i}"
  till[i] -[data]-> sales
}
```

Group the sources that behave alike and draw one line from the group, or trace up from one report, or name the few journeys that matter.

A long name. A station has three short lines, so the end is cut, with a warning:

```{.mermarch .fails}
view transit
tills = source "Every till in every bakery, including the two at the airport and the market stall on Saturdays"
sales = dataset "Daily sales"
tills -[data]-> sales
```

If every line reaches every report, the map is true and useless. It usually means one big table in the middle, and splitting that table in the model tells you more.

## When to use another view

- You need schedules, owners or details on the cards: [flow](flow.md) with `lines data`.
- Requests matter as much as data: [flow](flow.md) or [board](board.md).
- You want proof at column level: [lineage](lineage.md).

## See also

- [Traces](traces.md), for named journeys and step notes
- [Lakehouse](lakehouse.md), a worked example that uses this view
- [Views](views.md), to compare all ten
