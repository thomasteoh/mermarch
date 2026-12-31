# Show less

Keep one full model and draw only the part each reader needs, so every figure stays readable.

A model wants everything in it. A figure wants one point. Don't keep two files for that, because one of them will go stale. Leave the model whole and give each figure a view that says what to leave out:

```mermarch
shop = group "Shop" {
  web = app "Web shop"
  orders = database "Orders"
  web -[writes]-> orders
}
bank = system "Bank"
lake = dataset "Sales history"
shop.web -[calls]-> bank "Take payment"
shop.orders -[data]-> lake "Nightly"

lines data
```

`lines data` drew the data lines and dropped the call to the bank. The bank had no other line, so it went too. Nothing was deleted: take the last line off and it all comes back.

## The settings at a glance

Each one works at the top of a file, where it applies to the whole drawing, or inside a `view`, where it applies to that view only.

| Setting | Answers | Example |
|---|---|---|
| `only` | Which parts? | `only shop, bank` |
| `lines` | Which kinds of connection? | `lines data, requests` |
| `depth` | How far in? | `depth 1` |
| `show` | How much of each table? | `show keys` |
| `hops` | How far from the one in the middle? | `hops 2` |
| `trace x up` | What feeds this? | `trace bills up` |
| `why x` | What asked for this? | `why pay` |

`depth all`, `only all`, `lines all` and `show none` take a setting back, for a view that shows more than its file does, or a file that shows more than one it includes.

They stack. Mermarch applies `trace` and `why` first, then `lines`, then `only`, then `depth`. So `lines data` with `depth 1` gives you the data between top-level groups.

## The whole model

The rest of this page cuts up one model, a bike hire scheme called Spokes. Riders unlock bikes from an app, docks report what's parked where, vans move bikes to where they're needed, and finance gets paid.

```{.mermarch .wide file="spokes.mermarch"}
title "Spokes bike hire"

rider = person "Rider"
driver = person "Van driver"

street = group "On the street" {
  docks = source "Docks" "Lock, unlock, count bikes"
  bikes = source "Bikes" "Position every minute"
}

hire = group "Hire" {
  owner "Hire team"
  app = app "Rider app"
  trips = service "Trips" "Starts and ends a hire"
  store = database "Trip records"
}

fleet = group "Fleet" {
  owner "Fleet team"
  planner = service "Van planner" "New plan each hour"
  jobs = app "Driver app"
  repairs = database "Repairs"
}

money = group "Money" {
  owner "Finance"
  pay = service "Payments"
  ledger = database "Ledger"
}

data = group "Data store" {
  owner "Data team"
  events = dataset "Dock events" "One row per lock or unlock" { tone bronze }
  hires = dataset "Hires" "One row per hire" { tone silver }
  demand = dataset "Demand by dock" "One row per dock per hour" { tone gold }
  income = dataset "Income by day" { tone gold }
}

board = report "Weekly report"
bank = system "Bank"

rider -[calls]-> hire.app "Unlock"
hire.app -[calls]-> hire.trips
hire.trips -[calls]-> street.docks "Release a bike"
hire.trips -[writes]-> hire.store
hire.trips -[calls]-> money.pay "Charge the hire"
money.pay -[calls]-> bank
money.pay -[writes]-> money.ledger
street.docks -[data]-> data.events "Each lock"
street.bikes -[data]-> data.events "Each minute"
hire.store -[data]-> data.hires "Hourly"
data.events -[data]-> data.demand
data.hires -[data]-> data.demand
data.hires -[data]-> data.income
money.ledger -[data]-> data.income "Nightly"
data.demand -[data]-> fleet.planner "Hourly"
fleet.planner -[calls]-> fleet.jobs "Next job"
driver -[calls]-> fleet.jobs
fleet.jobs -[writes]-> fleet.repairs
data.demand -[data]-> board
data.income -[data]-> board
```

You can follow it, with patience. It's a fine thing to have on a screen and a poor thing to put in front of the board.

## Close the groups with depth

`depth 1` draws the top level and shuts everything inside it. Each closed group becomes one card.

```{.mermarch}
include "spokes.mermarch"
depth 1
```

Five groups, with the people, the bank and the report around them. Three things happened on the way.

- **A closed group says how much is in it.** "4 elements inside" tells a reader there's more to ask for. A group with a detail line of its own shows that instead.
- **Lines moved up.** A line to the ledger now ends at Money, because the ledger isn't drawn.
- **Lines of one kind merged.** If they all said the same thing the label stays. If they differed you get a count: "2 connections".

Here's that merge on its own, open and closed:

```mermarch
a = group "Warehouse" {
  stock = app "Stock"
  picks = app "Picking"
}
b = group "Office" {
  buy = app "Buying"
  plan = app "Planning"
}
a.stock -[data]-> b.buy "Levels"
a.stock -[data]-> b.plan "Forecast"
a.picks -[data]-> b.plan "Pace"
```

```mermarch
a = group "Warehouse" {
  stock = app "Stock"
  picks = app "Picking"
}
b = group "Office" {
  buy = app "Buying"
  plan = app "Planning"
}
a.stock -[data]-> b.buy "Levels"
a.stock -[data]-> b.plan "Forecast"
a.picks -[data]-> b.plan "Pace"
depth 1
```

Different kinds never merge. A data line and a call between the same two groups stay as two lines, since they mean different things. Volumes on merged lines add up, so a [volume](values.md) you gave each feed becomes the total between the two groups. If one line in the bunch is planned and another is live, the merged one takes no status at all.

A closed group is still a container, so `style containers` colours it too.

The entities and meaning views draw no groups, so `depth` can only hide what's in them. You're warned when it does.

`depth 2` opens groups and shuts any groups inside those. A container deeper than the number is always a card, however little it holds.

## Keep some parts with only

`only` lists what stays. Naming a group keeps everything in it. Naming one element keeps the element and the boxes around it, so you still know where it lives.

```{.mermarch .wide}
include "spokes.mermarch"
only hire, money, rider, bank
```

Lines with an end outside the list go, because there's nothing for them to reach. That's worth remembering when you read somebody else's figure: a card with no line may have had one. Name both ends if the connection matters.

Mix groups and single elements as you like. This keeps one element from each of several groups, which gives a slice right across the scheme:

```{.mermarch}
include "spokes.mermarch"
only street.docks, data.events, data.demand, fleet.planner, fleet.jobs, driver
```

The list takes names, not kinds or tags. If you're after "everything that feeds the planner", a [trace](traces.md) finds the names for you and keeps up when the model changes.

A name that isn't in the model is an error, and it stops the drawing. That's how you find out that a figure still asks for something you renamed. This one does, so it fails:

```{.mermarch .fails}
shop = app "Shop"
till = app "Till"
shop -[calls]-> till
only shop, tills
```

## Keep some lines with lines

`lines` picks connection styles. Elements that lose all their lines leave with them, so asking for data gives you the data and nothing standing around it.

```{.mermarch .wide}
include "spokes.mermarch"
lines data
```

People, apps that only make calls, and the bank are gone. The driver app stays, because it writes to Repairs, and a write moves data.

The words are the four line styles: `requests`, `data`, `access` and `operations`. List as many as you want, as in `lines data, requests`. `lines all` puts everything back, which is useful in a view when the file at the top has already cut some. Each style covers a family of relations, and [connections](connections.md) lists which is which.

Together, `lines` and `depth` make a good first page:

```{.mermarch}
include "spokes.mermarch"
lines data
depth 1
```

If you ask for something with `only` and `lines` removes it, Mermarch says so, because one of the two is probably a mistake:

```{.mermarch .source file="clash.mermarch"}
shop = app "Shop"
till = app "Till"
stock = database "Stock"
shop -[calls]-> till
till -[data]-> stock
only shop, till, stock
lines data
```

```{.run}
mermarch render clash.mermarch -o clash.svg
```

## Show less of a table

A table with 30 columns is a tall card. `show` says how much to draw.

```mermarch
hires = dataset "Hires" {
  hire_id: string key
  rider_id: string
  started: timestamp
  minutes: integer
  price: decimal
}
riders = dataset "Riders" {
  rider_id: string key
  joined: date
  plan: string
}
show keys
```

| Value | A card shows |
|---|---|
| `show columns` | Every column |
| `show keys` | Keys, and columns that point to an entity |
| `show formulas` | How each value is worked out |

`show formulas` can join either of the others: `show columns, formulas`. [Data](data.md) covers columns, and the [entity view](entities.md) is made for them.

## Stay close with hops

In a [focus view](focus.md) the drawing starts at one element and walks outward. `hops` is how many steps it takes, 3 unless you say.

```{.mermarch}
include "spokes.mermarch"
focus money.pay
hops 1
```

One hop is "what do I touch?", which is the figure to have open when you change something. Two is usually enough for a design review. The count beside a card, "+2 further on", tells the reader where the walk stopped. `hops` does nothing outside focus.

## Why something is there

`why` turns the question round. It keeps an element with the requirements, capabilities and decisions behind it, and drops everything it only trades data with.

```{.mermarch file="why.mermarch"}
fair = goal "Nobody pays twice"
once = requirement "Charge each hire once" { rto 1h }
billing = capability "Billing"
pick = decision "Keep our own ledger" {
  decided 2026-05-20
  addresses once
  choose "Own ledger"
  because "The bank can take two days to say what it charged"
}
pay = service "Payments"
ledger = database "Ledger"
bank = system "Bank"
report = report "Income"

once -[satisfies]-> fair
pay -[satisfies]-> once
pay -[realises]-> billing
pay -[writes]-> ledger
pay -[calls]-> bank
ledger -[data]-> report

why pay
```

The ledger, the bank and the report aren't reasons, so they went. Use it when somebody asks if a thing can be switched off. On the command line you get a list:

```run
mermarch why why.mermarch pay
```

[Requirements](requirements.md) covers writing the reasons down in the first place.

## How big it prints

A drawing for a page shrinks until it fits, and its words shrink too. `mermarch check` works out the size titles would have on A4 and stops at 6 points, which is about the smallest anyone reads without holding the page up to their face.

Here's a chain that's too long for a page:

```{.mermarch .source file="long.mermarch"}
direction right
s1 = pipeline "Collect"
s2 = pipeline "Unpack"
s3 = pipeline "Check"
s4 = pipeline "Match"
s5 = pipeline "Price"
s6 = pipeline "Round"
s7 = pipeline "Approve"
s8 = pipeline "Send"
s9 = pipeline "File"
s1 -> s2 -> s3 -> s4 -> s5 -> s6 -> s7 -> s8 -> s9
```

```{.run status=1}
mermarch check long.mermarch
```

`render` says the same as a warning and still draws it, since you may only want it on a screen. There are four ways out, and it's worth trying them in this order.

1. **Take off `direction`.** Mermarch then lays the drawing out both ways and keeps the one that prints larger. Here that's enough.
2. **Close or cut.** Use `depth 1`, or `only` and `lines` for the point you're making.
3. **Split it.** Two or three figures, as in the next section.
4. **Lower the limit.** `min_text 4` says you've looked and small is fine, for a wall poster or a page that's only read on a screen.

The whole of Spokes doesn't fit a page either. That's no failing in the model. It's a sign that the page needs a view:

```{.run status=1}
mermarch check spokes.mermarch
```

`min_text` changes the test. It doesn't make any text bigger. A figure that only passes because of `min_text 2` is a figure nobody reads.

[Layers](layers.md) and [board](board.md) don't change direction, so for those start at step 2. In [continuous integration](ci.md), run `check` on every file, and a figure that grows past the page fails the build before anyone prints it.

## Split a big model into figures

This is where it all goes together. Put the model in one file and a named view for each figure in another. `include` brings the model in.

```{.mermarch .source file="figures.mermarch"}
include "spokes.mermarch"

view overview "Spokes at a glance" {
  depth 1
}
view hiring "What happens when you unlock a bike" {
  only rider, hire, money, bank, street.docks
  lines requests, data
}
view vans "How vans know where to go" {
  trace fleet.planner up
}
view income "Where the income figure comes from" {
  trace data.income up
}
view report "Everything that reaches the report" {
  as transit
  trace board up
}
```

Five figures, one model. Rename the ledger in `spokes.mermarch` and it changes in each of them.

Start with the overview, so a reader learns the names of the parts. It's the [closed-up drawing](#close-the-groups-with-depth) from earlier on this page. Then one figure for each story. Unlocking a bike:

```{.mermarch .drawing view=hiring}
include "figures.mermarch"
```

Sending a van:

```{.mermarch .drawing view=vans}
include "figures.mermarch"
```

Money, with neither vans nor docks:

```{.mermarch .drawing view=income}
include "figures.mermarch"
```

And the same data as a line map, for a reader who only wants the routes:

```{.mermarch .drawing view=report}
include "figures.mermarch"
```

Each one has a title that says what it shows. "How vans know where to go" is a better title than "Fleet view", because it tells the reader when to stop looking.

Draw one from the command line with `--view`:

```run
mermarch render figures.mermarch --view vans -o vans.svg
```

In a Markdown document, name the view on the block and [every figure is redrawn](documents.md) with the document. For a reader who wants to explore, give them the [interactive page](interactive.md) of the same file: every named view is in its "Show" list, next to the whole model.

### How to choose the cuts

- One figure, one question. If the caption needs "and", it's two figures.
- Keep it under about 15 cards for a slide and 25 for a page.
- Repeat an element where stories meet. Payments shows up in two of the figures above, and that's how a reader joins them.
- Use the same order and direction across a set when readers will flip between figures. `direction right` in the model does that.

## When something's missing

| You see | Why | What to do |
|---|---|---|
| A card you expected isn't there | `lines` dropped it because all its lines went | Add its line style, or leave `lines` off |
| A card has no lines | The other end isn't in `only` | Name the other end too |
| A group shows as a card | It's deeper than `depth` | Raise the number by one |
| A card you didn't ask for is still there | It never had any lines, so `lines` left it alone | Name what you want with `only` |
| `only` seems ignored | You're in a focus view, which has its own walk | Use `hops` and `lines` |
| Two arrows became "2 connections" | They merged between closed groups | Raise `depth`, or point at the detail in another figure |

## See also

- [Views](views.md) for named views and `--view`.
- [Traces](traces.md) for `trace` in full.
- [Commands](commands.md) for `check`, `render` and `why`.
