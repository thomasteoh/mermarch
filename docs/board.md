# Board view

A grid with columns and bands that you name, so a whole platform fits on one page and stays put as it grows.

In every other view the program picks the positions. On a board, you do, by naming places instead of measuring them. You list the columns and bands once, and each element says which it belongs in with `at`.

```mermarch
view board
columns "Collect", "Store", "Use"
desk = app "Loans desk" { at "Collect" }
loans = database "Loans" { at "Store" }
report = report "Overdue books" { at "Use" }
desk -[writes]-> loans
loans -[serves]-> report
```

Pick a board for a question like "what does the whole thing look like?" It's the drawing for a wall, a steering group or the first page of a document. People come back to it, so it matters that the warehouse is always third from the left.

## Columns and bands

`columns` run left to right and usually follow the work. `bands` run top to bottom and hold whatever cuts across it: a business area, a team, a foundation of shared services.

```{.mermarch .wide}
view board
columns "Collect", "Store", "Use"
bands "Lending", "Buildings"

desk = app "Loans desk" { at "Lending", "Collect" }
loans = database "Loans" { at "Lending", "Store" }
overdue = report "Overdue books" { at "Lending", "Use" }
gates = source "Door counters" { at "Buildings", "Collect" }
visits = dataset "Visits" { at "Buildings", "Store" }
hours = report "Busy hours" { at "Buildings", "Use" }

desk -[writes]-> loans
loans -[serves]-> overdue
gates -[data]-> visits
visits -[serves]-> hours
```

The order in `at` doesn't matter. A name is either a column or a band, and never both, so `at "Collect", "Lending"` means the same thing.

Bands are optional. Leave them out and you get one panel, as in the first example.

## How it decides what goes where

- An element goes in its column and band. Several in the same place stack, in the order you declared them, spread evenly down the band.
- Anything it doesn't say comes from its container. Put `at` on a group and everything inside follows, and any one of them can still say something different.
- An element with a band but no column fills the band from the left, in the order declared. That's handy for a foundation row.
- An element with no band goes in one called Other, at the bottom, with a warning.
- Lines run in the gaps between columns and rows, so they never pass behind a card.
- The board gets as wide as A4 can hold at a readable size, and cards widen to fill it.

Here the group sets the place for three cards, one of them moves itself, and the shared services have a band and no column:

```{.mermarch .wide}
view board
columns "Collect", "Store", "Use"
bands "Lending", "Shared services"

front = group "Front of house" {
  at "Lending", "Collect"
  desk = app "Loans desk"
  kiosk = app "Self checkout"
  shelf = report "Where's my book?" { at "Use" }
}
loans = database "Loans" { at "Lending", "Store" }
shared = group "Shared services" {
  at "Shared services"
  signin = identity "Sign-in"
  keys = secret "Key vault"
  logs = monitor "Monitoring"
}
front.desk -[writes]-> loans
front.kiosk -[writes]-> loans
loans -[serves]-> front.shelf
```

## Containers on a board

A board doesn't draw every container, because a panel already groups things. You see an outline when a line ends at the container itself, and its cards sit together with nothing else among them.

```{.mermarch .wide}
view board
columns "Collect", "Store", "Use"
desks = group "Desks" {
  at "Collect"
  city = app "City desk"
  beach = app "Beach desk"
}
loans = database "Loans" { at "Store" }
alerts = service "Reminder emails" { at "Use" }
desks -[writes]-> loans
loans -> alerts
```

If something else sits among them, the line goes to the nearest card inside instead, and there's no outline.

## Labels

Labels become numbers with a key below, because there's little room between columns. For a handful of short ones, `labels inline` puts the words back on the lines.

```{.mermarch .wide}
view board
labels inline
columns "Collect", "Store", "Use"
desk = app "Loans desk" { at "Collect" }
returns = app "Returns chute" { at "Collect" }
loans = database "Loans" { at "Store" }
report = report "Overdue books" { at "Use" }
desk -[writes]-> loans "Out"
returns -[writes]-> loans "Back"
loans -[serves]-> report "7am"
```

## A realistic one: a library network

Twelve branches, a catalogue shared with other libraries, and a small reporting team. Nineteen elements in four areas is about where a flow starts to wander. The board holds steady.

```{.mermarch .wide file="library.mermarch"}
title "Library platform"
view board
columns "Sources", "Collect", "Store", "Shape", "Use"
bands "Lending", "Catalogue", "Places", "Foundation"

loans = group "Lending" {
  at "Lending"
  desk = app "Loans desk" "12 branches" { at "Sources" }
  site = app "Member site" "Holds, renewals" { at "Sources" }
  api = service "Loans API" { at "Collect" }
  db = database "Loans" "Live system" { at "Store" }
  fact = dataset "Loan history" "One row per loan" { at "Shape"; tone gold }
  overdue = report "Overdue list" "Ready at 7am" { at "Use" }
}
books = group "Catalogue" {
  at "Catalogue"
  vendor = source "Book suppliers" "Weekly files" { at "Sources" }
  union = source "Shared catalogue" "Other libraries" { at "Sources" }
  match = pipeline "Match titles" "One record a title" { at "Collect" }
  titles = database "Titles" { at "Store" }
  popular = dataset "Popular titles" { at "Shape"; tone gold }
  buying = report "What to buy" { at "Use" }
}
places = group "Places" {
  at "Places"
  gates = source "Door counters" { at "Sources" }
  visits = dataset "Visits" "By hour" { at "Shape"; tone silver }
  rosters = report "Rosters" { at "Use" }
}
base = group "Foundation" {
  at "Foundation"
  signin = identity "Sign-in"
  keys = secret "Key vault"
  jobs = pipeline "Job runner"
  logs = monitor "Monitoring"
}

loans.desk -> loans.api "Issues and returns"
loans.site -> loans.api "Holds and renewals"
loans.site -[access]-> base.signin
loans.api -[writes]-> loans.db
loans.db -[data]-> loans.fact "Hourly"
loans.fact -[serves]-> loans.overdue
books.vendor -[data]-> books.match
books.union -[data]-> books.match
books.match -[writes]-> books.titles
books.titles -[data]-> books.popular
loans.fact -[derives]-> books.popular "Counts of loans"
books.popular -[serves]-> books.buying
places.gates -[data]-> places.visits "Every hour"
places.visits -[serves]-> places.rosters
```

Read it across for how one area works, and down a column to compare the areas. The line that drops from Lending into Catalogue is the interesting one: buying depends on loan history, so a late lending load delays the order for new books.

### Data only

`lines data` strips it to the movement of data. Elements that only had other lines go. The columns stay where they were, and the foundation row closes up, because its cards have no columns.

```{.mermarch .wide}
include "library.mermarch"
lines data
```

### One trace, numbered

`follow` numbers a path and fades everything else. The words on the steps go in the key.

```{.mermarch .wide}
include "library.mermarch"
trace buying "From a loan to a purchase" {
  loans.desk -> loans.api "A member borrows a book" -> loans.db "Saved straight away" -> loans.fact "Copied every hour" -> books.popular "Counted by title" -> books.buying "Read on Mondays"
}
follow buying
```

### Some of it planned, some styled

A style can mark what's being replaced, and `status planned` what's still to come. The places don't change, so two boards side by side show what differs.

```{.mermarch .wide}
include "library.mermarch"
only loans, books
style retiring { texture hatch; accent "#8A3B12"; key "Replaced next year" }
extend loans.db { style retiring }
extend books.match { status planned }
```

## Read a board

| Mark | Meaning |
|---|---|
| Names along the top | Columns. They're in the first band that has cards in columns |
| Bold name at the top left of a panel | A band |
| Grey box around cards | A container that a line ends at |
| Numbered disc | A label, in the key below |
| Lines that share a stretch | They leave the same card and have the same style |
| Bump on a line | It crosses another and doesn't join |

## Settings

| Setting | Where | What it does |
|---|---|---|
| `view board` | Top of the file | Draws a board. In a named view, `as board` |
| `columns "A", "B"` | Top | Names the columns, left to right. Needed |
| `bands "X", "Y"` | Top | Names the bands, top to bottom |
| `at "X", "A"` | In an element | Its column, its band or both |
| `labels` | Top, or in a view | `numbered`, the usual, or `inline` |
| `only`, `lines`, `depth` | Top, or in a view | [Show less](showing-less.md) |
| `follow` | Top, or in a view | Numbers a [trace](traces.md) |

`columns`, `bands` and `at` do nothing in other views, so a file can have them and still be drawn as a flow. `direction` and `layout` do nothing on a board. `row` and `column` only bring the names they list together in the order.

## What goes wrong

A board with no columns is an error:

```{.mermarch .fails}
view board
desk = app "Loans desk"
```

So is a name that isn't in either list, which gives an error with the nearest one:

```{.mermarch .fails}
view board
columns "Collect", "Store"
desk = app "Loans desk" { at "Colect" }
```

Two columns for one element. Split it in two, or put it where the work happens. Until you do, it's an error:

```{.mermarch .fails}
view board
columns "Collect", "Store"
desk = app "Loans desk" { at "Collect", "Store" }
```

A forgotten band. The drawing still works, with the stray at the bottom, and a warning says so:

```{.mermarch .fails}
view board
columns "Collect", "Store"
bands "Lending", "Buildings"
desk = app "Loans desk" { at "Lending", "Collect" }
gates = source "Door counters" { at "Collect" }
```

When a board is crowded, count the columns first. Five or six fit on a portrait page, and each extra one makes every card smaller. Then look at the lines. Sign-in, secrets and monitoring touch everything, so draw them as cards in a foundation band and leave most of their lines out, as the library does, or use `lines data`.

## When to use another view

- The order isn't settled, or you're still finding out what exists: [flow](flow.md) needs no places.
- You'd be naming the columns Business, Application, Data and Platform: [layers](layers.md) does that from the kinds.
- You have more lines than cards, several times over: [matrix](matrix.md).

## See also

- [Views](views.md), for how a file holds several
- [Lakehouse](lakehouse.md), a larger board built up in steps
- [Styles](styles.md), for `style`, `texture` and keys
