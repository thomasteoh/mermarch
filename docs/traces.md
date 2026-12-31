# Traces

Follow data back to where it comes from or on to where it goes, and name the journeys worth telling step by step.

There are two things called a trace, and they do different jobs.

- **Asking.** `trace sales up` finds everything that feeds an element. You name one end and Mermarch works out the rest.
- **Telling.** `trace daily "Daily orders" { a -> b -> c }` names a path you've chosen, with a note on each step.

Here's the first:

```mermarch
tills = source "Tills"
rosters = source "Rosters"
raw = dataset "Raw sales"
sales = dataset "Daily sales"
hours = report "Hours worked"
tills -[data]-> raw -[data]-> sales
rosters -[data]-> hours
trace sales up
```

Rosters don't feed daily sales, so they aren't drawn. And here's the second:

```mermarch
tills = source "Tills"
raw = dataset "Raw sales"
sales = dataset "Daily sales"
old = storage "Archive"
tills -[data]-> raw -[data]-> sales
raw -[data]-> old
trace daily "Daily sales" { tills -> raw "Every 15 minutes" -> sales "Added up at 5am" }
follow daily
```

Everything's there, with the path numbered and the rest faded.

## Follow data up or down

`up` goes to the sources, `down` to the reports. It's a setting for the drawing, at the top level or in a named view.

The example for the rest of this page is a parcel firm. It collects scans from depots and vans, and turns them into bills and a performance report.

```{.mermarch .wide file="parcels.mermarch"}
title "Parcel scans"

depots = source "Depot scanners"
vans = source "Van phones"
rates = source "Rate cards"
collect = pipeline "Collect scans" "Every minute"
lake = group "Data store" {
  scans = dataset "Scans" "One row per scan" { tone bronze }
  parcels = dataset "Parcels" "One row per parcel" { tone silver }
  late = dataset "Late parcels" { tone gold }
  charges = dataset "Charges" { tone gold }
}
bills = report "Customer bills" "Sent on Fridays" { owner "Finance" }
speed = report "On-time report" "Ready at 6am" { owner "Operations" }
signin = identity "Sign-in"

depots -[data]-> collect
vans -[data]-> collect
collect -[writes]-> lake.scans
lake.scans -[data]-> lake.parcels
lake.parcels -[data]-> lake.late
lake.parcels -[data]-> lake.charges
rates -[data]-> lake.charges
lake.late -[data]-> speed
lake.charges -[data]-> bills
speed -[access]-> signin
```

What feeds the on-time report:

```{.mermarch .wide}
include "parcels.mermarch"
trace speed up
```

What a fault in the rate cards would reach:

```{.mermarch .wide}
include "parcels.mermarch"
trace rates down
```

What it follows:

- Data lines only: `data`, `reads`, `writes`, `derives` and `serves`. A `reads` line is followed backwards, since the data moves against the arrow.
- Columns, where the file says which column comes from which. A trace of an element uses both columns and lines.
- Containers. A line to a container counts for what's in it.

Requests and sign-in aren't data, so a trace never crosses them. For those, [focus](focus.md) follows any line.

A trace works in every view that draws connections. Add `view transit` and the same question becomes a train map:

```{.mermarch .wide}
include "parcels.mermarch"
view transit
trace bills up
```

### Trace a column

Give the full name of a column to narrow it. The drawing then keeps the elements that column passes through.

```{.mermarch .wide file="columns.mermarch"}
direction right
show columns
scans = dataset "Scans" {
  parcel_id: string key
  scanned: timestamp
  weight: decimal(6, 2)
}
rates = dataset "Rate cards" { zone: string key; price: decimal(9, 2) }
charges = dataset "Charges" {
  parcel_id: string key { from scans.parcel_id }
  amount: decimal(9, 2) { from scans.weight, rates.price }
}
late = dataset "Late parcels" {
  parcel_id: string key { from scans.parcel_id }
  minutes: int { from scans.scanned }
}
scans -[data]-> charges
rates -[data]-> charges
scans -[data]-> late
trace rates.price down
```

[Lineage](lineage.md) explains `from` and what "coarse" means.

## On the command line

`mermarch trace` gives the same answer as a list, nearest first. It takes a file, a name, and `up` or `down`.

```run
mermarch trace parcels.mermarch speed up
```

Each line is the number of steps, the element, and how it was reached. "Coarse" means the step is known only for the whole element, because no columns say more. Traced by column, the same command names them:

```run
mermarch trace columns.mermarch charges.amount up
```

Add `--json` when a script reads it. The names, columns, owners and step counts are all there.

Nothing to find isn't an error:

```run
mermarch trace parcels.mermarch depots up
```

A wrong name is:

```{.run status=2}
mermarch trace parcels.mermarch sped up
```

For a change, `mermarch impact` goes further than `trace ... down`. It adds what runs on the element, and who to tell:

```run
mermarch impact parcels.mermarch rates
```

## Named traces

A named trace is a path you wrote on purpose. It has a name, a title for people, and steps joined with `->`.

```{.mermarch .part}
trace late "How a late parcel gets noticed" {
  depots -> collect "A scan arrives" -> lake.scans "Saved as it came" -> lake.parcels "Joined to its order"
  lake.parcels -> lake.late "Past its promised time" -> speed "Read at 6am"
}
```

- The words after an element describe the step that arrives there. Words after the first element join the first step.
- You can write one long line or several. They count on in order, so the second line above starts at step 4.
- A step may go back, or visit the same place twice. Each visit gets its own number.
- Every step should match a connection that's already in the file. The trace doesn't draw lines of its own.

On its own, a named trace changes only the [transit view](transit.md#colour-by-trace), where it becomes a coloured line, and the interactive page, where a reader can walk through it. To number it in a drawing, follow it.

### Follow one

`follow` numbers the steps, puts the notes in a key and fades whatever isn't on the path. The faded part matters. It shows where the path sits in the whole.

```{.mermarch .wide}
include "parcels.mermarch"
trace late "How a late parcel gets noticed" {
  depots -> collect "A scan arrives" -> lake.scans "Saved as it came" -> lake.parcels "Joined to its order"
  lake.parcels -> lake.late "Past its promised time" -> speed "Read at 6am"
}
follow late
```

A step with no words uses the label on its line. If there isn't one either, it says the two names.

While a trace is followed, ordinary labels that would have been numbers move to tooltips, so there's only one set of numbers on the page.

### A request and its answer

Traces aren't only for data. A step can use any line, and it can go against the arrow, which is how you tell the story of a reply.

```mermarch
direction down
phone = app "Customer phone"
track = service "Tracking"
db = database "Parcels"
phone -> track
track -[reads]-> db
trace ask "Where's my parcel?" {
  phone -> track "Sends the parcel number"
  track -> db "Looks up the last scan"
  db -> track "Hub, 9:40am"
  track -> phone "Out for delivery today"
}
follow ask
```

### In other views

`follow` works in flow, board, layers, map, matrix and transit. The numbers sit on lines, on curves or beside marks, and the key reads the same.

```{.mermarch .wide}
include "parcels.mermarch"
view transit
trace late "How a late parcel gets noticed" {
  depots -> collect "A scan arrives" -> lake.scans "Saved as it came" -> lake.parcels "Joined to its order"
  lake.parcels -> lake.late "Past its promised time" -> speed "Read at 6am"
}
trace money "From scan to bill" { vans -> collect -> lake.scans -> lake.parcels -> lake.charges -> bills }
follow late
```

### In the interactive page

The page has a Walk through list with every named trace. Pick one and it lights up step by step, with the note underneath and arrows to go on or back. The left and right arrow keys work as well.

```{.mermarch .interactive}
include "parcels.mermarch"
trace late "How a late parcel gets noticed" {
  depots -> collect "A scan arrives" -> lake.scans "Saved as it came" -> lake.parcels "Joined to its order"
  lake.parcels -> lake.late "Past its promised time" -> speed "Read at 6am"
}
trace money "From scan to bill" { vans -> collect -> lake.scans -> lake.parcels -> lake.charges -> bills }
follow late
```

`follow` in the file means the page opens on step 1. Without it, the reader starts the walk. [The interactive page](interactive.md#walk-through-a-trace) has more.

## One file, several questions

Named views make each question a drawing of its own. Traces are shared by the file, and each view asks for what it needs.

```{.mermarch .source file="questions.mermarch"}
include "parcels.mermarch"
trace money "From scan to bill" {
  vans "A driver scans a parcel" -> collect -> lake.scans -> lake.parcels "Matched to its order" -> lake.charges "Priced" -> bills "Sent on Friday"
}
view billing "What feeds a bill" { trace bills up }
view rates "What the rate cards touch" { trace rates down; direction right }
view walk "From scan to bill" { trace bills up; follow money }
```

```{.mermarch .drawing view=rates caption="mermarch render questions.mermarch --view rates"}
include "questions.mermarch"
```

```{.mermarch .drawing view=walk caption="mermarch render questions.mermarch --view walk"}
include "questions.mermarch"
```

The last one does both. `trace bills up` cuts the drawing down, and `follow money` numbers a path through what's left.

## Settings

| Setting | Where | What it does |
|---|---|---|
| `trace x up` | Top, or in a view | Draws only what feeds `x`, a column or an element |
| `trace x down` | Top, or in a view | Draws only what `x` feeds |
| `trace name "Label" { ... }` | Top | Names a path |
| `follow name` | Top, or in a view | Numbers a named path and fades the rest |

## What goes wrong

Only plain arrows go in a trace, because the connections already say what kind of line it is. Any other arrow is an error:

```{.mermarch .fails}
tills = source "Tills"
sales = dataset "Sales"
tills -[data]-> sales
trace daily "Daily" { tills -[data]-> sales }
```

A step with no line behind it. The rest is still numbered, and a warning says which step to look at:

```{.mermarch .fails}
tills = source "Tills"
raw = dataset "Raw sales"
sales = dataset "Daily sales"
report = report "Morning report"
tills -[data]-> raw -[data]-> sales -[data]-> report
trace daily "Daily" { tills -> raw -> report }
follow daily
```

Usually you skipped an element, or the model is missing a connection. Fix the model, if it's the model that's wrong.

A trace that isn't in this drawing at all, often because of `only` or `lines`, gets a warning:

```{.mermarch .fails}
tills = source "Tills"
raw = dataset "Raw sales"
sales = dataset "Daily sales"
report = report "Morning report"
tills -[data]-> raw -[data]-> sales -[data]-> report
trace daily "Daily" { tills -> raw }
only sales, report
follow daily
```

A name that isn't a trace is an error:

```{.mermarch .fails}
tills = source "Tills"
sales = dataset "Sales"
tills -[data]-> sales
trace daily "Daily" { tills -> sales }
follow dayly
```

Long traces get hard to read past about ten steps. Split the story where a person would pause.

If an [environment](environments.md) leaves an element out, the steps through it go too, and the rest close up.

## See also

- [Transit](transit.md), where traces are coloured lines
- [Lineage](lineage.md), for columns, impact and missing lines
- [Show less](showing-less.md), for the other ways to cut a drawing down
