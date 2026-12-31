# Views

Ten ways to draw one model, how to choose between them, and how to keep several drawings of a system in a single file.

A model says what exists and how it's joined. A view decides how that's drawn. You change the view with one line, and nothing else in the file has to move.

```mermarch
app = app "Shop"
api = service "Orders API"
db = database "Orders"
app -> api "Places an order"
api -[writes]-> db
```

Add `view layers` and the same three elements land in bands:

```mermarch
app = app "Shop"
api = service "Orders API"
db = database "Orders"
app -> api "Places an order"
api -[writes]-> db
view layers
```

## Choose a view

Start from the question someone is asking you.

| Question | View | Who it suits | What it needs from the model |
|---|---|---|---|
| What happens, in what order? | [Flow](flow.md) | Engineers, anyone new to the system | Connections |
| How does the whole platform fit on a page? | [Board](board.md) | Sponsors, steering groups, posters | `columns`, and `at` on elements |
| What supports what, from purpose to platform? | [Layers](layers.md) | Architects, reviewers | Kinds, which carry a layer |
| Who owns which ground, and where do they meet? | [Map](map.md) | Leaders, new starters | `domain`, or top-level containers |
| What touches this one thing? | [Focus](focus.md) | Whoever is about to change it | Connections |
| What does the business deal with? | [Concepts](concepts.md) | Anyone in the business | Entities, and arrows between them |
| How do the tables join up? | [Entities](entities.md) | Analysts, data modellers | Columns with keys |
| Is there a line from A to B at all? | [Matrix](matrix.md) | Reviewers, integration teams | Connections |
| Which sources end up in this report? | [Transit](transit.md) | Data owners, report users | Data lines |
| Do two reports mean the same thing by one word? | [Meaning](meaning.md) | Business owners, analysts | Terms, and `means` |

If you can't decide, leave the view out. You get a flow, which works with any model that has connections in it.

## One model, ten drawings

Here's a bike hire scheme: riders, docks, a ride service, two tables and two reports. It has a little of everything a view could use, so it's longer than most files start out. The sections below draw it ten times without changing it.

```{.mermarch .source file="bikes.mermarch"}
title "Bike hire"
columns "Collect", "Store", "Shape", "Use"
bands "Rides", "Money", "Shared"

term ride "Ride" { means "A bike taken from one dock and returned to another"; owner "Operations" }
term takings "Takings" { means "Fares charged, less refunds"; owner "Finance" }
entity rider "Rider" { means "Anyone who has hired a bike"; key rider_id; owner "Operations" }
entity bike "Bike" { means "One bike, from purchase to scrap"; key bike_id; owner "Operations" }
rider -[hires "many to many"]-> bike

street = group "Street" {
  domain "Rides"; owner "Operations"; at "Rides", "Collect"
  phone = app "Rider app" "Unlock and pay"
  docks = source "Docks" "Lock and unlock events"
}
back = group "Ride service" {
  domain "Rides"; owner "Platform team"; at "Rides", "Store"
  api = service "Ride API" "Starts and ends rides"
  events = queue "Dock events"
}
store = group "Tables" {
  domain "Rides"; owner "Data team"; at "Rides", "Shape"
  rides = dataset "Rides" "One row per ride" {
    tone silver; grain ride_id; means ride
    ride_id: string key
    rider_id: string -> rider
    bike_id: string -> bike
    minutes: int
  }
}
pay = source "Card payments" "Settled nightly" { domain "Money"; owner "Finance"; at "Money", "Collect" }
fares = dataset "Fares" "One row per charge" {
  domain "Money"; owner "Finance"; at "Money", "Shape"; tone silver; grain charge_id
  charge_id: string key
  ride_id: string
  amount: decimal(9, 2) { unit AUD; means takings }
}
daily = report "Daily takings" "Ready at 7am" { domain "Money"; owner "Finance"; at "Money", "Use" }
usage = report "Dock usage" "Which docks run empty" { domain "Rides"; owner "Operations"; at "Rides", "Use" }
signin = identity "Sign-in" { domain "Shared"; owner "Platform team"; at "Shared", "Collect" }
host = compute "App hosting" { domain "Shared"; owner "Platform team"; at "Shared", "Store" }

street.phone -> back.api "Starts a ride"
street.phone -[access]-> signin
street.docks -[data]-> back.events
back.events -[data]-> store.rides
back.api -[writes]-> store.rides
pay -[data]-> fares "Nightly"
store.rides -[data]-> usage
store.rides -[data]-> daily
fares -[data]-> daily
back.api -[operations]-> host
```

### Flow

The order things happen in. It's the default, so `view flow` is only needed to override another choice.

```mermarch
include "bikes.mermarch"
```

### Board

Columns and bands that you name. Each `at` in the file says where an element sits.

```{.mermarch .wide}
include "bikes.mermarch"
view board
```

### Layers

Each kind has a layer, so apps, data and platform sort themselves into bands. Domains become columns.

```{.mermarch .wide}
include "bikes.mermarch"
view layers
```

### Map

The same bands and domains, drawn as territory. Labels and details drop away, which leaves the shape of the business.

```{.mermarch .wide}
include "bikes.mermarch"
view map
```

### Focus

One element in the middle, with what leads to it on the left and what follows on the right. It's written `focus` and a name.

```{.mermarch .wide}
include "bikes.mermarch"
focus store.rides
```

### Concepts

The things the business deals with, and a verb for how they relate. No systems or tables.

```mermarch
include "bikes.mermarch"
view concepts
```

### Entities

Tables and the business entities their columns point to. The line ends come from the keys, not from connections.

```{.mermarch .wide}
include "bikes.mermarch"
view entities
```

### Matrix

Sources down the side, targets across the top, and a mark for each line.

```mermarch
include "bikes.mermarch"
view matrix
```

### Transit

The data lines only, as a train map with a colour for each source.

```mermarch
include "bikes.mermarch"
view transit
```

### Meaning

Each business term, with the tables and metrics that say they mean it.

```mermarch
include "bikes.mermarch"
view meaning
```

## Set the view for a file

Write `view` and one of the ten words at the top level. The last one in the file wins, so a file can include another and change its view, which is what every drawing above does.

Three views need something first. Leaving out the `columns` of `view board` is an error:

```{.mermarch .fails}
app = app "Shop"
db = database "Orders"
app -> db
view board
```

Leaving out the element of `view focus` is an error too:

```{.mermarch .fails}
app = app "Shop"
db = database "Orders"
app -> db
view focus
```

`focus orders` on its own does the job of both lines. The third is transit, which needs at least one data line and warns you when there isn't one.

A typing mistake is an error, with a suggestion:

```{.mermarch .fails}
app = app "Shop"
view layer
```

## Named views

Most systems need more than one drawing. Give each a name, a title for people to read, and a block of settings. Inside the block the word is `as`, not `view`.

```{.mermarch .source file="scheme.mermarch"}
include "bikes.mermarch"

view overview "The scheme on a page" { as board; title "Bike hire on a page" }
view money "Where daily takings come from" {
  title "Where daily takings come from"
  trace daily up
  lines data
  direction right
}
view hosting "What the platform team looks after" {
  title "What the platform team looks after"
  only back, signin, host
}
view ride "Everything around the rides table" { focus store.rides; hops 1 }
```

`--view` picks one by name:

```run
mermarch render scheme.mermarch --view money -o money.svg
```

```{.mermarch .drawing view=money caption="The view called money"}
include "scheme.mermarch"
```

```{.mermarch .drawing view=hosting caption="The view called hosting"}
include "scheme.mermarch"
```

```{.mermarch .drawing view=ride caption="The view called ride, one step each way"}
include "scheme.mermarch"
```

A few rules are worth knowing.

- A named view starts from the file's own settings, then changes what you list. If the file says `lines data`, so does each view, until a view says `lines all`.
- `only` in a view replaces the file's `only`. It doesn't narrow it further. The same goes for an environment's `only`, and for the file you draw over the ones it includes.
- When a view asks for `as`, `focus`, `trace` or `why`, the file's own choice of those gives way.
- `depth all`, `only all`, `lines all`, `show none` and `follow none` undo what the file asks for.
- A `theme` named in a view starts clean, without the changes the file makes to its own theme.
- A view sets each thing once. Two lines of `as`, or two of `title`, are an error. `only` can take several lines, which add up.
- `focus` decides what's shown, so `only`, `trace` and `why` beside it do nothing, and neither does `focus` beside another type such as `as layers`. You're warned about either.
- `mermarch check` looks at every named view as well as the file's own drawing. The size on paper is checked for one drawing at a time.
- The view doesn't change the model. `mermarch trace`, `mermarch table` and every rule still see the whole file.
- Without `--view`, you get the file's own settings and no named view.

What a view can set:

| Setting | What it does |
|---|---|
| `as` | Which of the ten views to draw |
| `title` | Its own title |
| `layout` | How this view [arranges](positions.md) the top level |
| `only`, `depth`, `lines`, `show`, `labels`, `min_text` | [How much to show](showing-less.md) |
| `trace x up`, `trace x down`, `follow` | [Data paths](traces.md) |
| `why x` | Only the reasons for an element |
| `focus x`, `hops` | [One element's point of view](focus.md) |
| `direction` | `right` or `down` |
| `use` | An [environment](environments.md) |
| `theme`, `logo`, `interact`, `alt` | How it looks and behaves |

`columns`, `bands` and definitions such as terms belong to the file, because every view shares them. In a view they're an error:

```{.mermarch .fails}
app = app "Shop"
db = database "Orders"
app -> db
view poster "On a page" { as board; columns "Front", "Back" }
```

Elements can't go in a view either. A view picks from the model and never adds to it, so this is an error:

```{.mermarch .fails}
app = app "Shop"
view wide { db = database "Orders" }
```

A misspelt name on the command line gets a suggestion too:

```{.run status=1}
mermarch render scheme.mermarch --view mony -o money.svg
```

## Named views in the interactive page

`mermarch render scheme.mermarch -o scheme.html` writes one page that holds the whole model and every named view. The Show list picks between them. Add `--view` and the page opens on that one. [The interactive page](interactive.md) covers the rest.

```{.mermarch .interactive view=overview}
include "scheme.mermarch"
```

## Views inside a document

In a Markdown file each block is a drawing of its own, so the usual pattern is one model file and a block for each figure that includes it and sets a view. [Documents](documents.md) shows how that's built.

## See also

- [Show less](showing-less.md), for when any view gets crowded
- [Traces](traces.md), to follow data through a view
- [Environments](environments.md), to draw production and test from one file
- [Settings](settings.md), for every word in one table
