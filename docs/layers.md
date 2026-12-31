# Layers view

Bands for intent, business, application, data, platform and governance, with a column for each domain.

This view answers "what holds this up, and why is it here?" Read down a column and you go from the reason something exists to the machine it runs on. Read across a band and you see how each part of the business does the same job.

```mermarch
view layers
bake = capability "Bake to order"
kitchen = app "Kitchen screen"
orders = dataset "Orders"
host = compute "App hosting"
bake -> kitchen
kitchen -[reads]-> orders
kitchen -[runs_on]-> host
```

You didn't place anything there. Each kind already has a layer.

## How it decides what goes where

**The band comes from the kind.** The order is fixed, and a band with nothing in it isn't drawn.

| Band | The question it answers | Kinds that land there |
|---|---|---|
| Intent | Why it exists | `goal`, `requirement`, `constraint`, `risk`, `decision` |
| Business | Who needs it | `capability`, `process`, `person`, `team`, `role` |
| Application | What does the work | `app`, `service`, `system`, `source`, `report`, `job`, `interface` |
| Data | What is known | `dataset`, `database`, `metric`, `pipeline`, `queue`, `product`, `contract` |
| Platform | What it runs on | `compute`, `storage`, `network`, `gateway`, `firewall`, `identity`, `secret`, `monitor` |
| Governance | What rules apply | `policy`, `control` |

Cloud kinds follow the plain kind they're based on, so `azure.key_vault` sits with `secret`. A kind of your own takes the layer of the kind it extends. [Kinds](kinds.md) lists every one.

**The column comes from the domain.** An element's `domain` is its own, or its container's. A top-level container with no `domain` lends its label. Anything left over goes in a column called Shared. Columns come in the order they first appear in the file.

**Inside a cell**, cards sit two side by side and wrap below, in the order declared. With more than four domains it's one, to save width.

Containers aren't drawn as boxes, since the column says the same thing. The exception is a container that a line ends at. If its cards sit together it gets an outline.

## Put something in another layer

`layer` overrides the kind. A spreadsheet that people treat as a table is one case, and a report that's really a control is another.

```{.mermarch .wide}
view layers
shop = group "Shop" {
  site = app "Web shop"
  prices = app "Price list" "A shared spreadsheet" { layer data }
  site -[reads]-> prices
}
office = group "Office" {
  till = app "Till check" "Two people sign it" { layer governance }
  books = dataset "Ledger"
  till -> books
}
```

`layer` belongs to one element. A container passes down its domain and owner, but its layer stays with it. The word has to be one of the six, and anything else is an error:

```{.mermarch .fails}
view layers
prices = app "Price list" { layer information }
```

## Set the domains

Here's what happens without them. Everything is Shared, so there's one column and the view has little to add:

```{.mermarch .wide}
view layers
oven = app "Oven timer"
till = app "Till"
recipes = dataset "Recipes"
sales = dataset "Sales"
oven -[reads]-> recipes
till -[writes]-> sales
```

The same four with a domain each. Now the drawing says the kitchen and the shop share nothing, which is worth knowing.

```{.mermarch .wide}
view layers
oven = app "Oven timer" { domain "Kitchen" }
till = app "Till" { domain "Shop" }
recipes = dataset "Recipes" { domain "Kitchen" }
sales = dataset "Sales" { domain "Shop" }
oven -[reads]-> recipes
till -[writes]-> sales
```

## A realistic one: a bakery chain, top to bottom

Three domains, all six bands and thirteen elements. The groups give the columns, because each group's label is its domain.

```{.mermarch .wide file="chain.mermarch"}
title "Bakery chain, from goals to platform"
view layers

selling = group "Selling" {
  owner "Shops"
  quick = goal "Nobody waits over five minutes"
  sell = capability "Sell over the counter"
  ahead = capability "Take orders ahead"
  till = app "Till" "One in each bakery"
  site = app "Web shop"
  orders = dataset "Orders" "One row per order"
}
baking = group "Baking" {
  owner "Kitchens"
  plan = capability "Plan the bake"
  screen = app "Kitchen screen"
  recipes = dataset "Recipes" { status planned }
}
platform = group "Platform" {
  owner "Technology"
  db = storage "Database server"
  host = compute "App hosting"
  signin = identity "Sign-in"
  keep = policy "Keep orders two years"
}

selling.quick -[applies_to]-> selling.ahead
selling.sell -> selling.till
selling.ahead -> selling.site
selling.till -[writes]-> selling.orders
selling.site -[writes]-> selling.orders
baking.plan -> baking.screen
selling.orders -[data]-> baking.screen
baking.recipes -[data]-> baking.screen
selling.orders -[stored_in]-> platform.db
selling.site -[runs_on]-> platform.host
selling.site -[access]-> platform.signin
platform.keep -[access]-> selling.orders
```

Three things stand out that a flow wouldn't show. Selling carries most of the weight. Baking has one screen between its capability and its data. And the retention policy reaches a single table.

### The data and what it feeds

`only` and `lines` work here as they do in a flow. Bands with nothing left in them disappear.

```{.mermarch .wide}
include "chain.mermarch"
lines data
```

### Coloured by a rule

A style on an owner, a tag or a layer makes a second reading of the same page. This one marks what the technology team answers for:

```{.mermarch .wide}
include "chain.mermarch"
only selling.site, selling.orders, platform
style owner "Technology" { fill "#FFF1CC"; border "#C08A00"; key "Run by technology" }
```

The colours of the bands themselves come from the theme, with lines such as `layer data "#E7F0F7"`. See [themes](themes.md).

### The larger one in the examples folder

Harbour Freight is an invented freight firm with three domains and 19 elements. On screen it's comfortable. On A4 its titles print at 5.4 points, a little under the limit, so a printed report would split it in two.

```{.mermarch .wide}
include "company.mermarch"
view layers
```

## Read a layers drawing

- A line going down is the usual case: something leans on what's below it.
- A long line back up often marks a report or a screen that reads data. That's fine. An app in one domain writing to a table in another is the kind worth asking about.
- Lines between neighbours in a row run straight. All others travel in the gaps between bands and columns, never behind a card.
- Labels don't appear, to leave room for the lines. They're still there as tooltips on the interactive page.
- Marks for tone, status and line style are the same as in a [flow](flow.md#read-a-flow).

## Settings

| Setting | Where | What it does |
|---|---|---|
| `view layers` | Top. In a named view, `as layers` | Draws this view |
| `layer` | Element | `intent`, `business`, `application`, `data`, `platform` or `governance` |
| `domain` | Element or container | Which column |
| `only`, `lines`, `depth` | Top, or in a view | [Show less](showing-less.md) |
| `follow` | Top, or in a view | Numbers a [trace](traces.md) |
| `density compact` | A theme block | Smaller cards |
| `layer data "#E7F0F7"` | A theme block | The colour of a band |

`direction`, `layout` and `labels` have no effect, because the bands and domains settle the places. `row` and `column` don't line anything up here, but they do bring the names they list together in the order.

## When it gets crowded

Width is the limit. Each domain takes a card's width or two, and past four or five cards across, titles on A4 drop under 6 points. `mermarch check` gives that as an error:

```{.mermarch .fails}
view layers
for d in ["Shop", "Kitchen", "Stock", "Delivery", "Finance", "People", "Property"] {
  g[d] = group "{d}" {
    a = app "{d} app"
    t = dataset "{d} table"
    a -[writes]-> t
  }
}
```

- Draw two or three domains at a time with `only`.
- Drop a style of line. Operations lines to the platform band are usually the noisiest.
- Use the [map](map.md), whose places are about half as wide as cards.

A model with no `domain` and no containers isn't an error, but you get the single Shared column. A plain name with no kind counts as application, so `x -> y` lands in a band you may not have meant. Give it a kind.

## When to use another view

- You want to know the order things happen in: [flow](flow.md).
- Your bands aren't these six: name your own on a [board](board.md).
- You want the shape of the business and not the cards: [map](map.md).

Mermarch also falls back to this view when a flow would be too tangled to draw, and says so in a warning.

## See also

- [Elements](elements.md), for `domain`, `owner` and `layer`
- [Governance](governance.md), for what goes in the top and bottom bands
- [Views](views.md), to compare all ten
