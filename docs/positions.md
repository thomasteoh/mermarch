# Placing things

How Mermarch decides where each card goes, how to steer it with direction, rows, columns and grids, and how to keep a drawing tidy and stable.

You never write coordinates. Arrows do most of the work:

```mermarch
direction right
parcel -> scanner -> sorter -> truck
sorter -> returns
```

Position comes from these rules, in this order:

1. **`row` and `column`** hold wherever they can.
2. **Arrows** set the order along the drawing. What an arrow starts from comes before what it points to.
3. **The order you declare things** settles the rest, such as which of two cards is on top.
4. **Elements with no arrows between them** are packed into a tidy grid.

This page is about the flow view, which you get unless you ask for another. In a [board](board.md) you name the columns and bands yourself, and the other [views](views.md) place things by layer, domain or time.

## Direction

`direction right` runs arrows left to right, and `direction down` top to bottom. `LR` and `TB` mean the same.

```mermarch
direction down
parcel -> scanner -> sorter -> truck
sorter -> returns
```

Leave it out and Mermarch tries both, then keeps the one that prints larger on an A4 page. That's a good choice until the drawing's place is settled. Then set it, because the next card could tip the balance and turn the whole thing around.

- `right` suits slides and wide screens, and up to five or six steps in a chain.
- `down` suits portrait pages, and longer chains.

Containers follow the same direction as the drawing. There's one direction for a drawing, and a [view](views.md) can have its own.

## Order in the file

When arrows don't decide, the first one declared goes first: on top when arrows run right, on the left when they run down.

```mermarch
direction right
hub = service "Sorting hub"
air = system "Air freight"
sea = system "Sea freight"
road = system "Road freight"
hub -> air
hub -> sea
hub -> road
```

Put the important path first in the file and it tends to come out straight at the top. Inside a group with lines, order is a preference: Mermarch may swap two cards to avoid a crossing. Use `row` or `column` when the order has to hold.

## Row and column

`row a, b, c` puts elements beside each other in that order, at the same height. `column a, b, c` stacks them.

```mermarch
direction right
gate = app "Yard gate"
hub = service "Sorting hub"
plan = service "Route planner"
clock = monitor "Clock"
gate -> hub -> plan
column hub, clock
```

They're most useful for parts with no arrows, which otherwise go wherever there's room. Without that last line, the clock would be off in a corner.

A row can also hold things in step when arrows run the other way:

```mermarch
direction down
desk = app "Front desk"
air = system "Air freight"
sea = system "Sea freight"
road = system "Road freight"
desk -> road
desk -> air
desk -> sea
row air, sea, road
```

The rules for using them:

- Name two or more elements, with commas between.
- They have to be in the same container.
- An element can be in one `row` or one `column`, and only one.

Using an element twice is an error:

```{.mermarch .fails}
yard = group "Yard" { gate = app "Gate" }
hub = service "Sorting hub"
plan = service "Route planner"
hub -> plan
row hub, plan
column plan, yard
row yard.gate, hub
```

## Layout

`layout` in a container says how its contents are arranged. At the top level it's about the whole drawing.

| Write | What you get |
|---|---|
| `layout grid` | A grid. Mermarch picks the number of columns |
| `layout grid 3` | A grid with three columns |
| `layout grid 1` | A single stack |
| `layout flow` | Arrows decide, even where there are few of them |
| Nothing | A grid when there are no lines inside that need a flow, and otherwise a flow |

```{.mermarch .wide}
layout grid 2
fleet = group "Fleet" {
  layout grid 3
  t1 = system "Truck 1"
  t2 = system "Truck 2"
  t3 = system "Truck 3"
  t4 = system "Truck 4"
  t5 = system "Truck 5"
}
depot = group "Depots" {
  layout grid 1
  north = app "North"
  south = app "South"
}
```

A grid fills across, then down, in the order of the file. It suits an inventory, such as everything in a subscription.

### Lines and grids

A line between neighbours in a grid is drawn. One that would run through other cards can't be, so the container goes back to a flow, with a warning:

```{.mermarch .fails}
fleet = group "Fleet" {
  layout grid 2
  t1 = system "Truck 1"
  t2 = system "Truck 2"
  t3 = system "Truck 3"
  t4 = system "Truck 4"
  t1 -> t4
}
```

Take out the `layout`, or connect to the group and not to what's in it. A line to a whole container never disturbs its grid.

## When a rule can't hold

`row` and `column` can ask for something the lines don't allow, for example when an arrow would have to pass through the middle card. You still get a drawing, with a warning that names the line:

```{.mermarch .fails}
direction right
gate = app "Yard gate"
hub = service "Sorting hub"
plan = service "Route planner"
desk = app "Dispatch board"
gate -> plan
hub -> desk
gate -> desk
row gate, hub, plan, desk
```

When you see it, try one of these:

1. Leave out the rule. Look at what you get before you fix it.
2. Name fewer elements. A row of the two that matter is easier to keep.
3. Put them in an order that follows the arrows.
4. Put them in a group and connect to the group.

`--strict` makes the warning an error, if your build should stop for it.

## Making room

Sometimes the problem isn't where things are but how many there are. `mermarch check` fails when titles would print under 6 points on an A4 page. These show less, with no change to the model:

| Write | To |
|---|---|
| `depth 1` | Close groups and draw only the top level |
| `only core, desk` | Draw some elements and leave out the rest |
| `lines data` | Draw one or two line styles |
| `view layers` | Arrange by layer when the flow is a tangle |

[Showing less](showing-less.md) goes through them. The best fix is often two drawings from one model, each about one thing.

## Keeping a drawing stable

The same source always gives the same drawing. A small edit usually gives a small change, and these help keep it that way:

- Set `direction` once the drawing has a home.
- Add new elements at the end of their group, not at the top.
- Use `row` for the main path, so a new side branch can't push it around.
- Give loops a list in a fixed order.
- Commit the drawing beside the source. A surprise then shows up in review.

A new version of Mermarch can move things, because layouts improve. Every machine that builds your documents should use the same version. [Checks in CI](ci.md) shows how to pin it.

## Tidying up, step by step

Here's a drawing that grew by itself. It's correct, but there are more lines than it needs, and three of them say the same thing.

```{.mermarch .wide}
direction right
logs = monitor "Logs"
desk = app "Dispatch board"
pay = service "Payments"
plan = service "Route planner"
customer = person "Customer"
portal = app "Portal"
trips = database "Trips"
api = service "Booking API"
api -[logs_to]-> logs
pay -[logs_to]-> logs
plan -[logs_to]-> logs
desk -> plan
api -> pay
api -[writes]-> trips
plan -[reads]-> trips
portal -> api
customer -> portal
desk -[reads]-> trips
```

Four changes, and nothing is lost that a reader needed:

1. Group the services, since they belong to one team and all write logs.
2. Draw one line from the group to the logs, in place of three.
3. Declare things in the order a booking happens.
4. Let the dispatch board go through the planner.

```{.mermarch .wide}
direction right
customer = person "Customer"
portal = app "Portal"
core = group "Booking platform" {
  api = service "Booking API"
  pay = service "Payments"
  plan = service "Route planner"
  trips = database "Trips"
  api -[writes]-> trips
  api -> pay
  plan -[reads]-> trips
}
desk = app "Dispatch board"
logs = monitor "Logs"

customer -> portal -> core.api
desk -> core.plan
core -[logs_to]-> logs
```

Most tidying is like this. It's about saying less and saying it at the right level, and only rarely about positions.

### If it's still tangled

- **A line goes backwards.** Two parts each point at the other. Use one `<->`, or drop the reply, which nobody needs to see.
- **Everything meets at one card.** That's a hub, such as logs or sign-in. Connect groups to it, or put it in a drawing of its own.
- **Labels push cards apart.** Shorten them, or write `labels numbered`.
- **Two lines cross.** Swap two declarations. If that doesn't help, a crossing with a clear hop is fine.
- **It's a mesh.** When everything talks to everything, a [matrix](matrix.md) says it better.

## In practice

A freight platform on one page. Arrows set the order, `layout grid 1` stacks the shared services, and one line from the group stands for three. It needs no `row` or `column`.

```{.mermarch .wide}
title "Freight platform"
direction right

customer = person "Customer"
portal = app "Customer portal"
core = group "Bookings" {
  api = service "Booking API"
  plan = service "Route planner"
  trips = database "Trips"
  api -> plan
  plan -[writes]-> trips
}
board = report "Dispatch board"
shared = group "Shared services" {
  layout grid 1
  ids = identity "Sign-in"
  keys = secret "Key store"
  logs = monitor "Logs"
}

customer -> portal -> core.api
core.trips -[data]-> board
core -[connects_to]-> shared
```

## See also

- [Board](board.md) lets you name the columns and bands.
- [Showing less](showing-less.md) covers `depth`, `only` and `lines`.
- [Connections](connections.md#how-lines-are-drawn) explains hops and shared lines.
- [Troubleshooting](troubleshooting.md) has more on warnings.
