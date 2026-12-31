# Environments

How to describe development, test and production as changes to one design, draw each of them, and list exactly what differs.

An environment is a list of changes. You write the design once, then say what's different in each place it runs.

```{.mermarch file="tracking.mermarch"}
direction right
core = group "Truck tracking" {
  api = service "Tracking API" "1 instance"
  trips = database "Trips"
  api -[writes]-> trips
}
copy = storage "Copy in another region"
core.trips -[data]-> copy

environment dev "Development" {
  without copy
}
environment prod "Production" {
  extend core.api { detail "4 instances" }
  extend core.trips { rpo 1h }
}
```

That's the shared design, drawn as written. Here's production:

```{.mermarch .drawing env=prod caption="The same file with --env prod."}
include "tracking.mermarch"
```

And development:

```{.mermarch .drawing env=dev caption="The same file with --env dev."}
include "tracking.mermarch"
```

Two copies of a design drift apart within weeks. With one design and two lists of changes, a new part is in every environment until someone says otherwise, and what's different is written down.

## Choosing one

| Way | Use it when |
|---|---|
| `--env prod` on a command | You want one drawing or check. Wins over the others |
| `use prod` inside a [view](views.md) | A named drawing is always about one environment |
| `use prod` at the top level | Most readers want production, so make it the usual one |
| Nothing | You want the shared design |

```{.run}
mermarch render tracking.mermarch --env prod -o prod.svg
mermarch check tracking.mermarch --env dev
```

`--env` works with every command that reads a file, so you can trace or check each environment by itself. Ask for one that isn't there and you get a suggestion:

```{.run status=1}
mermarch check tracking.mermarch --env prdo
```

## What an environment can change

| Write | To |
|---|---|
| `extend path { ... }` | Set or change facts, or put more elements inside |
| `without a, b` | Leave elements out, with everything inside them and every line to them |
| `name = kind ...` | Add an element |
| `a -> b` | Add a connection |
| `let`, `for`, `if` | Work out any of the above |

Kinds, modules, rules, views and other definitions belong outside. They're about the model, and not about one place it runs. So does `use`, because one environment can't bring in another. This view is in the wrong place, so it's an error:

```{.mermarch .fails}
api = service "Tracking API"
environment prod "Production" {
  view busy "Busy" { only api }
}
use prod
```

### Changing a fact

`extend` in an environment may replace a value that's already set. A decision's `choose` or `over` replaces the whole list. Anywhere else, `extend` can only add. To change a [column](data.md#change-a-column-in-one-environment), write it again with what differs. The difference is on purpose: a change that depends on where it runs should be somewhere you'd look for it.

An `only` in an environment replaces the file's, as it does in a view.

Tags, classes and references add up. A tag from the shared design stays, and the environment's tag joins it.

### Leaving things out

`without` takes away an element, what's inside it and the lines that touch it. Views, `row` lines and traces that name it carry on without it. A view that has nothing left, because its `focus` or everything in its `only` is gone, can't be drawn in that environment, and the others still can. A column that came from something you left out is reported, since its lineage now has a hole.

A line on its own can't be taken out. If a line exists in only one environment, add it there.

### Adding things

```{.mermarch .source file="extras.mermarch"}
direction right
api = service "Tracking API"
trips = database "Trips"
api -[writes]-> trips

environment dev "Development" {
  fake = service "Truck simulator" "Makes up positions"
  fake -> api
}
environment prod "Production" {
  gate = gateway "Gateway" { public yes }
  gate -> api
  for r in ["north", "south"] {
    spare[r] = database "Trips, {r} copy"
    trips -[data]-> spare[r]
  }
}
```

```{.mermarch .drawing env=dev caption="Development gets a simulator."}
include "extras.mermarch"
```

```{.mermarch .drawing env=prod caption="Production gets a gateway and two copies."}
include "extras.mermarch"
```

A name in an environment is looked up from the top level, so write full paths such as `core.api`.

## Listing the differences

`diff` with two names after `--env` compares them. This is the table people tend to keep by hand.

```{.run}
mermarch diff tracking.mermarch --env dev prod
```

`+` is added, `-` is removed and `~` is changed, going from the first to the second. With one name, it compares the shared design with that environment:

```{.run}
mermarch diff tracking.mermarch --env dev
```

`--json` gives the same as data, for a report or a build step. `diff` ends with 1 when something is broken by the change, such as a column that comes from a table that's gone.

## A view for each environment

Put `use` in a view, and people can ask for a drawing by name without knowing about environments.

```{.mermarch .source file="named.mermarch"}
include "tracking.mermarch"

view live "What runs today" { use prod }
view build "What developers get" { use dev; only core }
```

```{.mermarch .drawing view=live caption="The view called live."}
include "named.mermarch"
```

A view with `use` can name elements that only its environment adds. `mermarch check` reads each environment in the file for wrong names and settings, even one that nothing uses.

`--env` on the command line still wins, so `--view live --env dev` shows that view of development.

On the [interactive page](interactive.md), what you see is the environment the page was made with. Make a page for each.

## Rules in each environment

Rules run on whichever environment you check, so production can be held to more. Check all of them in your build:

```{.mermarch .source file="strict.mermarch"}
include "tracking.mermarch"

rule survives "Databases say how much they can lose" {
  for d in every database
  needs d.rpo
  says "{d} has no rpo"
}
```

```{.run status=1}
mermarch check strict.mermarch --env prod
mermarch check strict.mermarch --env dev
```

Production passes and development doesn't. If that's fine, only check the ones that matter, or [waive](rules.md) the rule where it doesn't apply.

## Patterns for real projects

### Start from production

Write the shared design as production is, and let the others take things away. Production is what people ask about, and a short list under `dev` shows what developers don't have. If most of your environments are small and alike, do the reverse.

### Sizes in one table

When environments differ only in numbers, a list of records and a [loop](values.md) reads better than many `extend` blocks. This draws them side by side, which environments can't do:

```{.mermarch .wide}
direction right
let envs = [
  { id: "dev", name: "Development", size: 1, range: "10.50.0.0/20" },
  { id: "prod", name: "Production", size: 4, range: "10.40.0.0/20" },
]
for e in envs {
  site[e.id] = group "{e.name}" {
    meta "{e.range}"
    api = service "Tracking API" "{e.size} running"
    trips = database "Trips"
    api -[writes]-> trips
  }
}
```

| Use a loop when | Use environments when |
|---|---|
| You want them all in one drawing | You want one drawing for each |
| They have the same parts in different sizes | They have different parts |
| Something joins them, such as a release pipeline | You need a list of differences |

### A file for each environment

In a large design, keep changes apart by including a file that holds one environment block. Each team then owns its own list.

```{.mermarch .part}
include "design.mermarch"
include "env/dev.mermarch"
include "env/prod.mermarch"
use prod
```

### Before and after

An environment doesn't have to be a place. `today` and `next_year` work the same way, and `diff --env today next_year` is the scope of the project. [Moving a system](migration.md) works through one.

## In practice

A freight firm's tracking platform, with a smaller test copy. Production adds a second region, and test swaps the trucks for a simulator.

```{.mermarch .source file="freight.mermarch"}
title "Truck tracking"
direction right

trucks = source "Truck units" "900 trucks"
net = network "Private network" {
  api = service "Tracking API" "1 instance"
  queue = queue "Positions"
  trips = database "Trips" { backup "Daily" }
  api -> queue
  queue -[data]-> trips
}
board = app "Dispatch board"
trucks -[data]-> net.api
net.trips -[data]-> board

environment test "Test" {
  without trucks
  fake = service "Truck simulator" "20 trucks"
  fake -[data]-> net.api
}
environment prod "Production" {
  extend net.api { detail "6 instances"; availability "99.9%" }
  extend net.trips { backup "Every 15 minutes"; rpo 15m }
  spare = database "Trips, second region"
  net.trips -[data]-> spare "Live copy"
}
```

```{.mermarch .drawing env=prod caption="Production."}
include "freight.mermarch"
```

```{.mermarch .drawing env=test caption="Test."}
include "freight.mermarch"
```

```{.run}
mermarch diff freight.mermarch --env test prod
```

## See also

- [Views](views.md) names a drawing, with an environment or without.
- [Modules](modules.md) reuses a shape inside one design.
- [Checks in CI](ci.md) runs a check for each environment.
- [Two regions](two-regions.md) and [moving a system](migration.md) are longer examples.
