# Microservices

Twelve services, five teams and one checkout, with views that show who owns what and what a change would touch.

Curtain Call Tickets sells seats for small theatres. Its shop started as one program and is now twelve services. Nobody can hold twelve services in their head, so the design has to be useful in slices.

The brief:

- Show the whole system once, and a slice for each team.
- Every service has an owner, and the build fails if one doesn't.
- Mark the services that stop sales when they're down.
- Make it easy to ask what's near a service before changing it.

## Stage 1, find the seams

Start from teams rather than from services. Five boxes are enough to see which teams talk to each other.

```{.mermarch}
direction down
front = group "Front door" { owner "Web team" }
find = group "Finding a show" { owner "Discovery team" }
buy = group "Buying" { owner "Checkout team" }
bus = queue "Order events" { owner "Platform team" }
after = group "After the sale" { owner "Account team" }
front -> find
front -> buy
front -> after
buy -[writes]-> bus -[data]-> after
```

Buying never calls the account team. It writes an event, and the account team reads it when it can. That one line is most of the reason a slow ticket printer doesn't slow the checkout.

## Stage 2, all twelve

```{.mermarch .source file="microservices.mermarch"}
title "Curtain Call Tickets services"
direction down
min_text 4.5

fan = person "Fan" "Buys tickets"
venue = person "Venue staff" "Sets up shows"

front = group "Front door" {
  owner "Web team"
  site = app "Website"
  desk = app "Venue desk"
  gate = gateway "API gateway" "Signs people in" { public yes }
}

find = group "Finding a show" {
  owner "Discovery team"
  search = service "Search"
  shows = service "Shows"
  index = database "Search index"
  shows_db = database "Show data"
}

buy = group "Buying" {
  owner "Checkout team"
  basket = service "Basket"
  seats = service "Seats" "Holds for 8 minutes" { tag "critical" }
  prices = service "Prices"
  orders = service "Orders" { tag "critical" }
  offers = service "Offers" "Presale codes"
  refunds = service "Refunds"
  waitlist = service "Waitlist"
  seats_db = database "Seat map" { rpo 1m }
  orders_db = database "Order data" { rpo 1m }
}

after = group "After the sale" {
  owner "Account team"
  tickets = service "Tickets" "Makes the barcode" { tag "critical" }
  people = service "Accounts"
  notify = service "Messages"
  people_db = database "Account data"
}

bus = queue "Order events" { owner "Platform team"; retention 7d }
pay = system "Card payments" "Another company" { owner "Checkout team" }

fan -> front.site
venue -> front.desk
front.site -> front.gate
front.desk -> front.gate
front.gate -> find.search
front.gate -> find.shows
front.gate -> buy.basket
front.gate -> after.people
find.search -[reads]-> find.index
find.shows -[writes]-> find.shows_db
find.shows -> find.search "Tells it what changed"
buy.basket -> buy.seats "Holds a seat"
buy.basket -> buy.prices
buy.prices -> buy.offers "Checks the code"
front.gate -> buy.waitlist
buy.waitlist -> buy.seats
buy.basket -> buy.orders "Checks out"
buy.seats -[writes]-> buy.seats_db
buy.orders -[writes]-> buy.orders_db
buy.orders -> pay
buy.orders -[writes]-> bus
bus -[data]-> after.tickets
bus -[data]-> after.notify
front.gate -> buy.refunds
buy.refunds -> buy.orders "Cancels"
after.tickets -> after.people
after.people -[writes]-> after.people_db

style tag "critical" { accent "#B3261E"; look bar; key "Stops sales if it's down" }

rule owned "Every service has an owner" {
  for s in every service
  needs s.owner
  says "{s} has no owner"
}

view teams "One box a team" { depth 1 }
view buying "The checkout team's part" { only buy, bus, pay }
view grid "What calls what" { as matrix }
view seats "Around the seat service" { focus buy.seats; hops 2 }
```

```{.mermarch .drawing caption="All twelve services. Select the drawing to see it at full size."}
include "microservices.mermarch"
```

The owner is written once on each group, and everything inside inherits it. `tag "critical"` marks a fact about three services, and the style at the bottom decides what that looks like, so you can change the look in one place.

Labels that wouldn't fit beside their lines become numbers with a key. You can ask for that everywhere with `labels numbered`.

## Slices

### One box a team

The stage 1 picture comes back for free. `depth 1` closes the groups and merges the lines.

```{.mermarch .drawing view=teams caption="depth 1"}
include "microservices.mermarch"
```

### The checkout team's part

```{.mermarch .drawing view=buying caption="only buy, bus, pay"}
include "microservices.mermarch"
```

### What calls what

Past about thirty lines a flow drawing gets hard to follow. The grid doesn't mind. An empty column means nothing calls it, and a busy row is a service that knows too much.

```{.mermarch .drawing view=grid caption="Rows call columns"}
include "microservices.mermarch"
```

### Around one service

`focus` draws the system from the seat service's point of view, two steps each way. Boxes at the edge say how many more lie beyond.

```{.mermarch .drawing view=seats caption="Two steps either side of Seats"}
include "microservices.mermarch"
```

## The impact of a change

The checkout team wants a new field on orders:

```{.run}
mermarch impact microservices.mermarch buy.orders
```

`impact` follows data: writes, reads and events. It doesn't follow plain requests, so it lists who receives the new field and not who calls the service. For callers, use the focus view above or the column in the grid.

For the wider check, `diff` compares two versions. Here the team folds Offers into Prices and hands the result to another team:

```{.mermarch .source file="merge-offers.mermarch"}
include "microservices.mermarch"

environment now "As it is" { }
environment merged "Offers folded into Prices" {
  without buy.offers
  extend buy.prices { detail "And presale codes"; owner "Discovery team" }
}
```

```{.run}
mermarch diff merge-offers.mermarch --env now merged
```

Three lines, and the change of owner is one of them. In a slide deck that sort of thing tends to get left out.

## Change one thing

Somebody adds a service in a hurry, and it fails a rule:

```{.mermarch .fails}
include "microservices.mermarch"
reviews = service "Reviews"
front.gate -> reviews
```

The rule is five lines long and it'll outlast everyone who remembers why it's there. Put `mermarch check` in the build and the service can't be merged until somebody claims it. See [CI](ci.md).

## A table for the wiki

```{.run .result}
mermarch table elements microservices.mermarch
```

## Variations to try

- Add `domain` to each group and draw `view map`, which gives each domain a territory.
- Split the file, one per team, and have a short main file that includes them all. See [modules](modules.md).
- Add a second rule: every service tagged critical needs an `availability`.
- Name the slow path with a `trace`, from the website to the ticket in somebody's inbox.
- Show each team its own view on the [interactive page](interactive.md), which can also colour by owner.

## See also

- [Focus](focus.md) and [matrix](matrix.md) for the two views that cope best with size.
- [Showing less](showing-less.md) covers `only`, `depth` and `lines`.
- [Rules and waivers](rules.md) covers what a rule can ask.
- [A web shop](web-shop.md) is the same business before it was split up.
