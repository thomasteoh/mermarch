# Moving off an old system

Today, a midway step and the target drawn from one file, with the difference between any two of them as a list.

Northside Books has run its website from a server in the back room since it opened. It's moving to a new shop in steps, because stopping sales for a weekend isn't an option. Every migration plan has three drawings in it, and they usually disagree by the second week.

The brief:

- Browsing moves first, then the checkout.
- The books stay in step between old and new while both run.
- Whatever exists only for the move is marked, so it gets switched off.
- One file, so a correction to today also corrects the plan.

## Stage 1, one design with two environments

Environments usually stand for places such as development and production. They work as well for points in time. Declare everything that will ever exist, then say what each moment leaves out and how the traffic runs.

```{.mermarch .wide file="move.mermarch"}
direction right
shopper = person "Shopper"
old = app "Old shop"
new = app "New shop"

environment today "Today" {
  without new
  shopper -> old
}
environment target "Target" {
  without old
  shopper -> new
}
use today
```

```{.mermarch .drawing env=target caption="The same file with --env target"}
include "move.mermarch"
```

Lines inside an environment exist only there. A line at the top level appears whenever both its ends do.

## Stage 2, the real plan

```{.mermarch .source file="migration.mermarch"}
title "Northside Books, moving off the old shop"
direction right
min_text 5

shopper = person "Shopper" "Buys online"
till = system "Shop tills" "In both stores" { owner "Stores" }
pay = system "Card payments" "Another company" { owner "Office" }
door = gateway "Router" "Sends each page old or new" { owner "Web team"; tag "temporary" }

old = group "Old server, in the back room" {
  owner "Office"
  shop = app "Old shop" "One big program" { tag "retires" }
  db = database "Shop database" "Books, orders, people" { tag "retires" }
  sheet = report "Sales sheet" "Printed nightly" { tag "retires" }
  shop -[writes]-> db
  db -[data]-> sheet
}

new = group "New shop" {
  owner "Web team"
  site = app "Storefront"
  books = service "Catalogue"
  orders = service "Orders"
  books_db = database "Books"
  orders_db = database "Orders and people"
  site -> books
  site -> orders
  books -[writes]-> books_db
  orders -[writes]-> orders_db
}
copy = pipeline "Copy changes" "Every minute, old to new" { owner "Web team"; tag "temporary" }
board = report "Sales dashboard" "Refreshed hourly" { owner "Finance" }

old.db -[data]-> copy -[writes]-> new.books_db
new.orders_db -[data]-> board

style tag "retires" { look outline; texture hatch; key "Goes away" }
style tag "temporary" { accent "#B45309"; look bar; key "Only during the move" }

environment today "Today" {
  without door, new, copy, board
  shopper -> old.shop
  till -> old.shop
  old.shop -> pay
}
environment midway "Midway, browsing has moved" {
  without new.orders, new.orders_db, board
  shopper -> door
  door -> new.site "Browsing"
  door -> old.shop "Checkout"
  till -> old.shop
  old.shop -> pay
}
environment target "Target" {
  without old, copy, door
  shopper -> new.site
  till -> new.orders
  new.orders -> pay
}
use target

rule stopgaps "Someone owns every stopgap" {
  for e in every pipeline where e has "temporary"
  needs e.owner
  says "{e} is temporary and nobody will remember to switch it off"
}

view then "Today" { use today }
view middle "Midway" { use midway; direction down }
view end "Target" { use target }
```

Two tags carry the plan's status, and two styles show it: hatching for what goes away, and an amber bar for what exists only during the move.

## Today

```{.mermarch .drawing view=then caption="Everything hatched will go"}
include "migration.mermarch"
```

One program does everything, and tills and web orders share its database. That's why the checkout moves last.

## Midway

```{.mermarch .drawing view=middle caption="Browsing has moved, and the checkout hasn't"}
include "migration.mermarch"
```

The router decides page by page. The copy job runs every minute, because the old shop is still where staff change prices. This is the drawing to spend time on, since the midway step is where migrations get stuck.

## Target

```{.mermarch .drawing view=end caption="No hatching and no amber"}
include "migration.mermarch"
```

## The work, as a list

A plan is the difference between two drawings. `diff` writes it out:

```{.run}
mermarch diff migration.mermarch --env today midway
```

```{.run}
mermarch diff migration.mermarch --env midway target
```

Read the second list from the top and it's the order of service for the last weekend. The lines with a minus sign are the ones people forget: the router, the copy job, the server itself. `--json` gives the same thing to a script that opens tickets.

`diff` marks a change as broken when something still in the new design relied on what went. The count at the end is what a build would look at, since `diff` ends with 1 when it isn't zero.

## Change one thing

The stores say the tills can't move until winter. If the old shop stays and nobody thinks about it, a rule can make the check fail:

```{.mermarch .fails env=target_late}
include "migration.mermarch"

environment target_late "Target, tills not moved" {
  without copy, door, new.orders_db
  shopper -> new.site
  till -> old.shop
}
rule nothing_left "Nothing from the old server is left in the target" {
  for e in every app where e has "retires"
  says "{e} is still running"
}
```

The rule also fails for today and for midway, which is fair, because it describes the end. Keep it in a file of its own that includes the plan and draws only the target.

The rule that is in the plan covers another failure. Add a stopgap with no owner and the check fails:

```{.mermarch .fails env=midway}
include "migration.mermarch"
min_text 2.5
stock_copy = pipeline "Copy stock levels" { tag "temporary" }
```

## Environments or a second file?

| When | Use |
|---|---|
| Most of the design is the same at each step | Environments in one file |
| The target is a different product with nothing in common | Two files, and `mermarch diff OLD NEW` |
| One part is planned and the rest is live | `status planned` on that part |
| You want last month's design | The old commit, and `mermarch diff` against it |

## Variations to try

- Add a fourth environment for the week when both checkouts run.
- Put a `trace` through the midway step for one order, and check it still makes sense.
- Rename something in the target with `moved old.name to new.name`, so `diff` says renamed rather than removed and added.
- Add a `risk` for each temporary part, with its likelihood and impact.
- Render to `.html`, which holds all three views on one page to click through in a meeting.

## See also

- [Environments](environments.md) covers `without`, `extend` and `use`.
- [Styles](styles.md) covers tags, textures and keys.
- [CI](ci.md) shows `diff` on a pull request.
- [Two regions](two-regions.md) uses environments for places.
