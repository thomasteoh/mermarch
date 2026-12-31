# Connections

How to join elements: arrows, what each relation means and how it's drawn, chains, labels, numbered steps, ends, width, status and lines to containers.

A connection is an arrow between two names, with an optional label at the end.

```mermarch
direction right
dispatch = app "Dispatch board"
trucks = service "Truck tracking"
trips = database "Trips"
dispatch -> trucks "where are they?"
trucks -[writes]-> trips
```

The plain arrow is a request: one thing asks another for something. The word in brackets is a relation. It says what the line means, and that decides how it's drawn and what a trace follows.

## Arrows

| Write | Means | Drawn |
|---|---|---|
| `a -> b` | From `a` to `b` | A head at `b` |
| `a <- b` | The same as `b -> a` | A head at `a` |
| `a <-> b` | Both ways, one fact | A head at each end |
| `a -- b` | Joined, with no direction | No heads |
| `a -[data]-> b` | From `a` to `b`, with a relation | By the relation |
| `a <-[data]-> b` | Both ways, with a relation | By the relation |

There's no `<-[data]-`. Turn it around instead. A long line can break before or after an arrow.

```mermarch
direction right
depot -> truck "loads"
port <- ship "arrives"
office <-> partner "bookings"
north -- south "shared yard"
```

## Relations

There are 21 relations and four line styles, so a reader has four things to learn. The legend shows the styles a drawing uses.

```{.mermarch .wide}
direction right
portal = app "Customer portal"
api = service "Booking API"
db = dataset "Bookings"
keys = secret "Key store"
logs = monitor "Logs"
portal -[calls]-> api "Request"
api -[writes]-> db "Data"
api -[access]-> keys "Access"
api -[logs_to]-> logs "Operations"
```

| Relation | Says that | Style | Should join |
|---|---|---|---|
| `->` with no word | One asks the other | Request | Anything |
| `calls` | One piece of software calls another | Request | Application to application |
| `connects_to` | A network path exists | Request | Platform to platform |
| `data` | Data moves along the arrow | Data | Anything to a data store |
| `reads` | The start reads the end, so data moves *against* the arrow | Data | Anything to a data store |
| `writes` | The start writes to the end | Data | Anything to a data store |
| `derives` | One table is made from another | Data | Dataset to dataset |
| `serves` | Data reaches the people who use it | Data | Data to a report, person, metric or product |
| `access` | One is let into the other | Access | Anything |
| `authenticates` | One checks who the other is | Access | Anything |
| `grants` | A role can read or change something | Access | Role, person or team to data or platform |
| `member_of` | Someone holds a role | Access | Person, team or role to a role |
| `governed_by` | A policy applies | Access | Anything to a policy |
| `runs_on` | Software or data runs there | Operations | Application or data to platform |
| `stored_in` | Data is kept there | Operations | Application or data to platform |
| `logs_to`, `monitors`, `deploys`, `operations` | Running the system | Operations | Anything |
| `satisfies` | Something meets a requirement | Operations | Anything to a requirement, goal or constraint |
| `realises` | Software provides a capability | Operations | Application to capability |
| `applies_to` | A requirement is about something | Operations | Requirement, goal or constraint to anything |

Eight of them warn when an end doesn't fit, because a wrong one gives a wrong answer later: `satisfies`, `realises`, `applies_to`, `runs_on`, `stored_in`, `governed_by`, `grants` and `member_of`. The others are drawn as you wrote them. Here one line ends at the wrong kind of thing, and another has a misspelt relation, which is an error:

```{.mermarch .fails}
api = service "Booking API"
truck = system "Truck computer"
api -[runs_on]-> truck
api -[wirtes]-> truck
```

A decision names what it's for with its own setting, `addresses`, so there's no arrow for that. See [requirements](requirements.md).

### When a plain arrow means more

A plain `->` stays a request in most cases. When both ends have a kind, and those two kinds allow only one relation, the arrow takes it. A plain arrow from a dataset to a report is `serves`, because nothing else fits.

```mermarch
direction right
trips = dataset "Trips"
late = report "Late deliveries"
office = person "Office"
trips -> late
office -> late
```

A person using something is always a request. When two kinds allow several relations, the line is drawn as a request and carries no data as far as a trace is concerned. `--strict` asks you to choose:

```{.mermarch .source file="vague.mermarch"}
api = service "Booking API"
db = dataset "Bookings"
api -> db
```

```{.run status=1}
mermarch check vague.mermarch --strict
```

### Which to choose for data

- Use `writes` and `reads` when you want to say who does it. Point the arrow at the store either way. The tool knows that `reads` moves data back.
- Use `data` when you only care that it moves.
- Use `derives` between tables, and `serves` for the last step to a person or a report.

```{.mermarch file="reads.mermarch"}
direction right
planner = service "Route planner"
roads = dataset "Road closures"
routes = dataset "Routes"
planner -[reads]-> roads
planner -[writes]-> routes
```

```{.run}
mermarch trace reads.mermarch routes up
```

Road closures feed the routes, although no arrow points from one to the other.

## Chains

Several hops can share a line. Each has its own relation and label, and settings in braces at the end apply to all of them.

```{.mermarch .wide}
direction right
scan = source "Scanner"
raw = dataset "Raw scans"
trips = dataset "Trips"
late = report "Late deliveries"
scan -[data]-> raw "Live" -[derives]-> trips "Hourly" -[serves]-> late { tip "Rebuilt in full on Sundays" }
```

To give one hop a setting of its own, write it on its own line.

## Labels

A label goes in quotes after the last name. It takes [Markdown and LaTeX](labels.md). Say what crosses the line or when, such as "Nightly" or "GPS position", and leave out what the line style already says.

### Numbered steps

Long labels turn a drawing into a tangle. When a drawing has more than six labels, or any label is wider than about 16 letters, Mermarch puts a number on each line and lists the words below, in the order you wrote them.

```{.mermarch .wide}
direction right
customer = person "Customer"
portal = app "Customer portal"
api = service "Booking API"
db = database "Bookings"
depot = system "Depot"
customer -> portal "Asks for a pickup on Tuesday"
portal -> api "Sends the address and the size"
api -[writes]-> db "Stores the booking"
api -> depot "Asks the depot to send a truck"
```

`labels inline` always writes them on the lines, and `labels numbered` always uses numbers. Numbers suit a request path, where order is the point.

```mermarch
direction right
labels numbered
customer -> portal "Book"
portal -> api "Check"
api -> db "Save"
```

To number the steps of one path in a larger drawing, use a [named trace](traces.md).

## Ends

`head` changes the end the arrow points at, and `tail` the other end. The relation usually picks the right one, so change it only when your readers expect a certain mark.

```mermarch
labels inline
direction right
for h in [arrow, open, hollow, diamond, circle, bar, many, none] {
  a[h] = box "head {h}"
  b[h] = box " "
  a[h] -> b[h] { head h }
}
```

```mermarch
direction right
driver = dataset "Drivers"
trip = dataset "Trips"
driver -- trip "one has many" { tail bar; head many }
```

The [entities view](entities.md) works out one and many from keys, so you rarely need to draw them.

## Width

Width shows how much moves. `weight` is a number from 1 to 5 that you pick. `volume` is a real amount, and the widest line is the largest one in the drawing.

```{.mermarch .wide}
direction right
gps = source "GPS units"
scan = source "Scanners"
raw = dataset "Raw events"
trips = dataset "Trips"
late = report "Late deliveries"
gps -[data]-> raw { volume "40 GB/day" }
scan -[data]-> raw { volume "6 GB/day" }
raw -[derives]-> trips { volume "2 GB/day" }
trips -[serves]-> late { volume "50 MB/day" }
```

The legend gives the smallest and the largest. Any unit works, such as `"3000 orders/hour"`, as long as every volume in the drawing has the same one. Bytes convert themselves, so `MB/day` and `GB/day` go together. Two that can't be compared are an error:

```{.mermarch .fails}
gps -[data]-> raw { volume "40 GB/day" }
scan -[data]-> raw { volume "900 scans/hour" }
```

When you close a group, lines that merge add their volumes up.

## Status

A connection can be planned or unconfirmed on its own, whatever its ends are.

```mermarch
direction right
yard = system "Yard gate"
api = service "Booking API"
rail = system "Rail partner"
yard -> api
api -> rail "Bookings" { status planned }
rail -[data]-> yard { status unconfirmed }
```

A planned line is drawn double, and an unconfirmed one is broken with a question mark. Both get a legend entry.

## Containers at the ends

An arrow can start or end at a container. It means the container as a whole.

```{.mermarch .wide}
direction right
fleet = group "Trucks" {
  tablet = app "Driver tablet"
  gps = source "GPS unit"
}
cloud = group "Fleet platform" {
  api = service "Tracking API"
  trips = database "Trips"
  api -[writes]-> trips
}
fleet.tablet -> cloud.api "Signs in"
fleet -> cloud "Mobile network"
```

Draw one line to the container when the fact is about all of it. Draw it to the element inside when only that one is involved. A trace that passes through a container line is marked `coarse`, because the file doesn't say which element inside it means.

It's an error to connect an element to a container it's in, or to itself:

```{.mermarch .fails}
cloud = group "Fleet platform" {
  api = service "Tracking API"
}
cloud -> cloud.api
```

## How lines are drawn

- Lines run straight across and down, with rounded corners.
- Lines of one style that leave the same card share their first stretch. Follow the branch, not the trunk.
- Where two lines cross, the horizontal one hops over the other. If there's no hop, they join.
- A long line gets extra arrowheads along the way.

```{.mermarch .wide caption="Two lines that cross, with a hop."}
direction right
a = app "Bookings"
b = app "Tracking"
c = database "Trips"
d = database "Trucks"
a -[writes]-> c
a -> d
b -[writes]-> c
b -> d
```

Order in the file settles which card goes above the other, so moving a line can remove a crossing. [Placing things](positions.md) has more ways to tidy up.

## Every setting

These go in braces after the last name. Nothing else is allowed there.

| Setting | Value |
|---|---|
| `head`, `tail` | `none`, `arrow`, `open`, `hollow`, `diamond`, `circle`, `bar`, `many` |
| `weight` | A whole number from 1 to 5 |
| `volume` | An amount above zero, such as `"40 GB/day"` |
| `status` | `live`, `planned`, `unconfirmed` |
| `tip` | More words, shown on the [interactive page](interactive.md) |

Anything else is an error:

```{.mermarch .fails}
yard -> api { colour "red" }
```

There's no colour setting on a line, because a line's colour means its relation. A [theme](themes.md) can change the four styles for a whole drawing.

## In practice

A freight booking, from the customer to the invoice. Each line says what kind of thing it is, so one file answers questions about requests, data and access.

```{.mermarch .wide file="booking.mermarch"}
title "Freight booking"
labels inline
customer = person "Customer"
portal = app "Customer portal"
clerks = role "Booking clerks"
core = group "Bookings" {
  api = service "Booking API"
  store = dataset "Bookings"
  api -[writes]-> store
}
bill = system "Billing"
invoice = report "Invoices"
host = compute "App server"

customer -> portal -> core.api
clerks -[grants]-> core.store "read only"
core.store -[data]-> bill "Nightly"
bill -[data]-> invoice
core.api -[runs_on]-> host
```

```{.run}
mermarch trace booking.mermarch invoice up
```

## See also

- [Elements](elements.md) are what connections join.
- [Lineage](lineage.md) follows data across many connections.
- [Requirements](requirements.md) uses `satisfies` and `applies_to`.
- [Access](access.md) uses `member_of` and `grants`.
- [Named traces](traces.md) picks out one path.
