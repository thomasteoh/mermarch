# An event-driven system

Topics, consumers, retries and dead letters for a meal box company, with one module that gives every consumer the same shape.

Paddock Box delivers meal kits. When somebody orders, four things have to happen: print a pick list, charge the card, take the stock off, and text the customer once the box is packed. None of them should hold up the order, and none should stop the others.

The brief:

- An order is never saved without its event, or the other way round.
- Each consumer retries by itself, then sets a bad message aside so the rest get through.
- Topics keep messages long enough to survive a long weekend.
- Somebody owns every dead letter queue, because an unwatched one loses orders politely.

## Stage 1, one consumer

Every consumer needs a handler, somewhere to retry and somewhere to give up. Draw it once.

```{.mermarch .wide}
direction right
topic = queue "order.placed" "Kept 7 days"

billing = group "Billing" {
  app = service "Billing handler" "Charges the card"
  retry = queue "Billing retry" "3 tries"
  dead = queue "Billing dead" "Kept 30 days" { tone bad }
  app -[data]-> retry -[data]-> dead
}
alarm = monitor "Dead letters"

topic -[data]-> billing.app
billing.dead -[logs_to]-> alarm
```

Copying that for four consumers would give four chances to forget the alarm. So the full version turns the group into a module, and what varies becomes a `given`.

## Stage 2, the whole system

```{.mermarch .source file="events.mermarch"}
title "Paddock Box order events"
direction right
depth 1
min_text 5.5

kind box.topic : queue {
  partitions: number { needed yes }
}

module consumer {
  given topic: element
  given alarm: element
  given who: text
  given does: text
  given tries: number { default 3 }

  app = service "{who} handler" "{does}"
  retry = queue "{who} retry" "{tries} tries"
  dead = queue "{who} dead" "Kept 30 days" { retention 30d; tone bad; tag "dead letters" }
  topic -[data]-> app
  app -[data]-> retry -[data]-> dead
  dead -[logs_to]-> alarm
}

ordering = group "Ordering" {
  owner "Ordering team"
  web = app "Website, app"
  orders = service "Order service"
  db = database "Orders, outbox" "One transaction" { rpo 1m }
  relay = job "Outbox relay" "Every second"
  web -> orders
  orders -[writes]-> db
  db -[data]-> relay
}

placed = box.topic "order.placed" "Kept 7 days" { owner "Ordering team"; partitions 12; ordered yes; retention 7d }
packed = box.topic "order.packed" "Kept 7 days" { owner "Warehouse team"; partitions 6; ordered yes; retention 7d }

packing = consumer "Packing" { owner "Warehouse team"; topic placed; alarm alarm; who "Packing"; does "Prints a pick list"; tries 5 }
billing = consumer "Billing" { owner "Finance team"; topic placed; alarm alarm; who "Billing"; does "Charges the card" }
stock = consumer "Stock" { owner "Warehouse team"; topic placed; alarm alarm; who "Stock"; does "Takes stock off" }
texts = consumer "Texts" { owner "Ordering team"; topic packed; alarm alarm; who "Texts"; does "Tells the customer" }

alarm = monitor "Dead letters" "Alerts on the first" { owner "Platform team" }

ordering.relay -[writes]-> placed
packing.app -[writes]-> packed

rule long_weekend "Topics keep messages for a week" {
  for q in every box.topic
  needs q.retention >= 7d
  says "{q} keeps messages for less than a week, so an outage over a long weekend loses them"
}
rule somebody "Every dead letter queue has an owner" {
  for q in every queue where q has "dead letters"
  needs q.owner
  says "nobody looks after {q}"
}

trace happy "A box goes out" {
  ordering.web -> ordering.orders "Order placed" -> ordering.db "Order and event saved together" -> ordering.relay "Picked up each second" -> placed "Published at least once" -> packing.app "Pick list printed" -> packed "Box packed" -> texts.app "Customer told"
}
trace stuck "A message nobody can handle" {
  placed "Order arrives" -> billing.app "Card service is down" -> billing.retry "Three tries, a minute apart" -> billing.dead "Set aside, so others get through" -> alarm "Finance is told"
}

view topics "Topics and who reads them" { lines data }
view packing "One consumer in full" { depth 2; only placed, packing, alarm }
view stuck "When a message can't be handled" { depth 2; only placed, billing, alarm; follow stuck }
view paths "Where every event goes" { depth 2; as transit }
view grid "Who reads and writes" { depth 2; as matrix; lines data }
```

What each part is doing:

| Part | Why it's there |
|---|---|
| `kind box.topic` | A queue that has to say how many partitions it has. Leave that out and `check` fails |
| `module consumer` | One shape for all four consumers. `given topic: element` takes an element, not its name as text |
| `ordering` | The outbox. The order and its event are saved in one transaction, and a relay publishes the event afterwards |
| `rule long_weekend` | Turns "keep messages for a week" from a habit into a failed build |
| `depth 1` at the top | The file's own drawing stays closed. The views open what they need |

## The map on the wall

Closed up, the design is a chain of topics and who reads them. A new starter can learn this one in a minute.

```{.mermarch .drawing view=topics caption="Topics, and who reads them"}
include "events.mermarch"
```

`order.packed` comes out of Packing rather than out of Ordering. That's the line people get wrong when they describe the system from memory.

## One consumer, opened

```{.mermarch .drawing view=packing caption="Made by consumer \"Packing\" { ... }"}
include "events.mermarch"
```

Nobody wrote these three boxes or the lines between them. `explain` says so:

```{.run}
mermarch explain events.mermarch packing.dead
```

## When a message can't be handled

The happy path hardly needs a drawing. This trace follows the unhappy one, with a note on each step.

```{.mermarch .drawing view=stuck caption="The trace called stuck"}
include "events.mermarch"
```

## Every path at once

The transit view colours the trace called `happy` and leaves every other path grey. Each branch off the green line ends at a dead letter queue, so you can see at a glance that no consumer lacks one.

```{.mermarch .drawing view=paths caption="Where every event can end up"}
include "events.mermarch"
```

You can also open the whole model and look around. Double-click a topic to draw the system from its side.

```{.mermarch .interactive}
include "events.mermarch"
```

## What a topic feeds

Before changing the shape of `order.placed`, find out who reads it:

```{.run}
mermarch impact events.mermarch placed
```

The list goes past the direct readers. `order.packed` and the text messages depend on `order.placed` too, two steps later.

## Change one thing

The team adds a topic for refunds and keeps its messages for two days. The check fails:

```{.mermarch .fails}
include "events.mermarch"
refunded = box.topic "order.refunded" { retention 2d }
```

Two different guards caught it. The kind noticed the missing partitions, and the rule noticed the short life. Next, a fifth consumer with one of its settings left out, which is an error:

```{.mermarch .fails}
include "events.mermarch"
fraud = consumer "Fraud" { topic placed; alarm alarm; does "Scores each order" }
```

A module's `given` with no default has to be filled in. Written properly it takes one line and arrives with its retry queue, its dead letter queue and its alarm:

```{.mermarch .source file="with-fraud.mermarch"}
include "events.mermarch"
fraud = consumer "Fraud" { owner "Finance team"; topic placed; alarm alarm; who "Fraud"; does "Scores each order" }
```

```{.run}
mermarch check with-fraud.mermarch
mermarch diff events.mermarch with-fraud.mermarch
```

## Variations to try

- Give the slow consumer more tries with `tries 8`. Only that consumer changes.
- Add a replay tool that reads each dead letter queue and writes to the topic again.
- Set `volume` on each topic's lines, and see which consumer has the most to do.
- Put a [contract](integration.md) between the relay and the topic, with the columns each event carries.
- Change `retry` in the module to three queues, one a delay, and all four consumers get them.

## See also

- [Modules](modules.md) covers `given`, defaults and nesting.
- [Your own kinds](own-kinds.md) covers settings that have to be there.
- [Transit](transit.md) explains the coloured lines.
- [Sensors](sensors.md) is another stream, with volumes.
