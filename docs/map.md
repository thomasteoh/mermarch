# Map view

Each domain is a territory made of hexagons, with purpose in the north and platform in the south.

A map answers "what does the business look like, and where do its parts touch?" It trades detail for shape. You can see that one domain is large, another has no data of its own, and a third is joined to everybody.

```{.mermarch .wide}
view map
shop = group "Shop" {
  sell = capability "Sell"
  till = app "Till"
  sales = dataset "Sales"
}
kitchen = group "Kitchen" {
  bake = capability "Bake"
  screen = app "Screen"
}
shop.sell -> shop.till
shop.till -[writes]-> shop.sales
kitchen.bake -> kitchen.screen
shop.sales -[data]-> kitchen.screen
```

## How it decides what goes where

**Latitude comes from the layer.** Intent is at the top, then business, application, data, platform and governance, as in the [layers view](layers.md#how-it-decides-what-goes-where). A layer sits at the same height in every territory, so you can compare two by looking across. A layer nobody uses takes no room.

**Territory comes from the domain.** It's the element's own `domain`, its container's, or the label of its top-level container. Elements with none of those share a territory called Shared. Territories run left to right in the order they first appear in the file.

**Each element is one hexagon.** They fill a layer from the left in the order declared, wrap when a row is full, and centre when it isn't. A bigger domain covers more ground because it holds more, and for no other reason.

**Lines run from dot to dot.** They bend to keep clear of the dots of places they don't visit. Line labels aren't drawn.

## A gap means something

Hexagons in a territory don't have to touch. When a domain has a capability and a server but no application between them, there's open water in the middle.

```{.mermarch .wide}
view map
desk = group "Lending" {
  lend = capability "Lend books"
  app = app "Loans desk"
  data = dataset "Loans"
  box = compute "Server room"
}
rooms = group "Room hire" {
  hire = capability "Hire out rooms"
  disk = storage "Shared folder"
}
desk.lend -> desk.app
desk.app -[writes]-> desk.data
desk.data -[stored_in]-> desk.box
rooms.hire -> rooms.disk "A form, by email"
```

Room hire runs on a shared folder with no app and no table. That's the conversation the map starts.

## Lines to a whole territory

When a line ends at a container, and that container fills its territory, the line stops at the coast. It reads as "this goes to all of them". Below, sign-in serves the whole of Lending.

```{.mermarch .wide}
view map
desk = group "Lending" {
  site = app "Member site"
  app = app "Loans desk"
  data = dataset "Loans"
}
base = group "Platform" {
  signin = identity "Sign-in"
  logs = monitor "Monitoring"
}
desk -[access]-> base.signin
desk.app -[writes]-> desk.data
desk.app -[logs_to]-> base.logs
```

If the container shares its territory with something else, the line runs to the nearest place inside it.

## A realistic one: a library network

Four domains and seventeen elements. Lending is the mainland. Catalogue leans on it for data, Places keeps to itself, and Foundation holds up the south.

```{.mermarch .wide file="library.mermarch"}
title "Library network"
view map

lending = group "Lending" {
  owner "Branches"
  borrow = capability "Borrow a book"
  hold = capability "Reserve a book"
  desk = app "Loans desk"
  site = app "Member site"
  api = service "Loans API"
  loans = database "Loans"
  history = dataset "Loan history"
}
catalogue = group "Catalogue" {
  owner "Collections"
  choose = capability "Choose new books"
  match = app "Title matcher"
  titles = database "Titles"
  popular = dataset "Popular titles"
}
places = group "Places" {
  owner "Property"
  open = capability "Open the doors"
  rosters = report "Rosters"
  visits = dataset "Visits"
}
base = group "Foundation" {
  owner "Technology"
  host = compute "App hosting"
  signin = identity "Sign-in"
  keep = policy "Forget loans after a year"
}

lending.borrow -> lending.desk
lending.hold -> lending.site
lending.desk -> lending.api
lending.site -> lending.api
lending.api -[writes]-> lending.loans
lending.loans -[data]-> lending.history
catalogue.choose -> catalogue.match
catalogue.match -[writes]-> catalogue.titles
catalogue.titles -[data]-> catalogue.popular
lending.history -[derives]-> catalogue.popular
places.open -> places.rosters
places.visits -[data]-> places.rosters
lending.api -[runs_on]-> base.host
lending.site -[access]-> base.signin
base.keep -[access]-> lending.history
```

### Only the data

One style of line at a time makes a map much easier to read, especially from the back of a room.

```{.mermarch .wide}
include "library.mermarch"
lines data
```

### No lines at all

A map doesn't need connections. Without them it's a picture of who has what, and a list and a loop are enough to draw it.

```{.mermarch .wide}
view map
let owns = [
  { name: "Lending", apps: ["Loans desk", "Member site"], data: ["Loans", "Loan history"] },
  { name: "Catalogue", apps: ["Title matcher"], data: ["Titles", "Popular titles", "Suppliers"] },
  { name: "Places", apps: ["Rosters", "Room hire", "Door locks"], data: ["Visits"] },
  { name: "Members", apps: ["Sign-up"], data: ["Members"] },
]
for d in owns {
  area[d.name] = group "{d.name}" {
    for a in d.apps { app[a] = app "{a}" }
    for t in d.data { data[t] = dataset "{t}" }
  }
}
```

### Planned, unconfirmed, and your own colours

`status` shows on a map. A planned place has a dashed dot, and an unconfirmed one gets a question mark. Styles don't show, because a place always takes the colour of its territory. To change those colours, set `regions` in a theme block. They go to the territories in order, as the outline, with a pale tint inside. Give strong colours: one that would be hard to see on the paper is an error.

```{.mermarch .wide}
include "library.mermarch"
only lending, catalogue
lines data
extend lending.history { status unconfirmed }
extend catalogue.match { status planned }
theme clean { regions "#1F6F6B", "#A0430A" }
```

## Read a map

| Mark | Meaning |
|---|---|
| A coloured area with an outline | One domain |
| A hexagon | One element, with its kind's icon |
| A dot in a hexagon | Where its lines start and end |
| Height on the page | Its layer, named down the left |
| A line that stops at an outline | It's about the whole container |
| A dashed dot | `status planned` |
| A question mark | `status unconfirmed` |
| Lines | The same four styles as every other view |

Colours tell territories apart and mean nothing more. They repeat after a while if you have many domains.

## Settings

| Setting | Where | What it does |
|---|---|---|
| `view map` | Top. In a named view, `as map` | Draws this view |
| `domain` | Element or container | Which territory |
| `layer` | Element | How far north or south |
| `only`, `lines`, `depth` | Top, or in a view | [Show less](showing-less.md) |
| `follow` | Top, or in a view | Numbers a [trace](traces.md) |
| `regions` | A theme block | The colours of the territories |

`direction`, `layout` and `labels` do nothing here. `row` and `column` only bring the names they list together in the order.

## What goes wrong

One region. Nothing in the file says how to split it, and a warning tells you what would:

```{.mermarch .fails}
view map
till = app "Till"
sales = dataset "Sales"
till -[writes]-> sales
```

A name that's too long. A place has room for two short lines, so the end is cut and a warning says which one:

```{.mermarch .fails}
view map
shop = group "Shop" {
  till = app "Till and card reader for the front counter"
  sales = dataset "Sales"
}
office = group "Office" { books = app "Ledger" }
shop.till -[writes]-> shop.sales
```

Too many lines. Past about 25 the curves start to cross names. Draw one style with `lines`, or `depth 1` to keep only the top level, or use a [matrix](matrix.md) for the detail and the map for the story.

## When to use another view

- People will ask what each thing does: [layers](layers.md) has the same places with full cards.
- You need the reader to follow steps: [flow](flow.md) or [transit](transit.md).
- You want to choose the areas and their order yourself: [board](board.md).

## See also

- [Layers](layers.md), the same model with cards
- [Themes](themes.md), for `regions` and other colours
- [Views](views.md), to compare all ten
