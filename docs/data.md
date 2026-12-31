# Datasets and columns

A dataset can list its columns, with their types, keys and meanings, and the drawings, lineage, checks and tables all follow from that list.

```mermarch
show columns
trips = dataset "Trips" "One row per hire" {
  trip_id: string key
  bike_id: string
  started_at: timestamp
  fee: decimal(18, 2) { unit AUD }
}
```

Mermarch describes your data and never connects to it. Nothing here reads a database, so you can write a design before anything exists, and it's as right as you keep it.

## Datasets

A `dataset` is a table, a file set, a topic or an API's response: anything with rows or records you'd name. It can stand alone, or sit in the `source`, `database` or `group` that holds it. Things that move data are a `pipeline`, a `job` or a `queue`.

```mermarch
direction down
hire = source "Hire system" {
  trips = dataset "Trips"
  bikes = dataset "Bikes"
}
load = pipeline "Nightly load" { mode incremental; starts "02:00"; takes 30m }
lake = group "Lake" {
  raw = dataset "Raw trips" { tone bronze }
  clean = dataset "Clean trips" { tone silver }
  daily = dataset "Trips by day" { tone gold }
  raw -[data]-> clean -[data]-> daily
}
board = report "Fleet board"
hire -[data]-> load -[writes]-> lake.raw
lake.daily -[serves]-> board
```

`tone` marks how far data has been worked on. `bronze` is as it arrived, `silver` is cleaned, and `gold` is ready to use. It shows as a dot, and [rules](rules.md) and [access checks](access.md) read it. Leave it off if you don't work that way. (`good`, `warn` and `bad` are also tones, for other uses.)

A dataset can say more about itself. None of these is drawn, but [rules](rules.md) can test them, and a name or value that doesn't fit is an error.

| Setting | What it takes |
|---|---|
| `meta` | The real name, such as `"main.gold.trips"`. This one is drawn |
| `rows` | A number |
| `holds` | A size, such as `"40 GB"` |
| `retention` | A length of time, such as `90d` |
| `partition`, `format`, `history` | Words |
| `ready_by` | A time of day, such as `"07:00"`. [Lineage](lineage.md) checks it against the runs before it |

This length of time isn't one, so it's an error:

```{.mermarch .fails}
daily = dataset "Trips by day" { retention "a while" }
```

## Columns

A column is a name, a colon and a type. Braces hold the rest. Settings have no colon, so `owner finance` says who owns the table, and `owner: string` is a column called `owner`.

```mermarch
show columns
class pii "Personal data"
term fee "Hire fee" { means "What the rider paid, with tax"; owner "Finance" }

trips = dataset "Trips" {
  grain trip_id
  trip_id: string key
  rider_email: string { class pii }
  fee: decimal(18, 2) { unit AUD; means fee }
  ended_at: timestamp { null "still riding" }
  plan: string { values "Casual", "Monthly" }
  changed_at: timestamp { watermark yes }
}
```

| Setting | What it says |
|---|---|
| `key` | After the type, not in braces. This column is part of the primary key |
| `-> entity` | After the type. This column [identifies something](terms.md), such as a customer |
| `note` | What it holds, in your own words, such as `"Rounded to cents"` |
| `unit` | What it's measured in, such as `AUD` or `km` |
| `means` | The [agreed term](terms.md) it stands for |
| `null` | What an empty value means. `null yes` says it can be empty and no more, and `null no` that it never is, as when you leave it out |
| `values` | The values it can hold |
| `balance yes` | It's a level at a moment, such as stock on hand, so adding it up over dates is wrong |
| `watermark yes` | It says which rows are new, for a pipeline that loads only those |
| `class` | A [class it belongs to](personal-data.md), such as personal data |
| `from` | [Where it comes from](lineage.md) |
| `how` | What's done to it on the way |
| `masks` | A [class that stops here](personal-data.md) |

`note` is for one column. When several columns share a meaning, write it once as a [term](terms.md) and point them at it with `means`.

A name with a space in it goes in quotes: `"Trip no": string`. Two columns can't share a name, whatever their capitals, so this is an error:

```{.mermarch .fails}
trips = dataset "Trips" {
  trip_id: string key
  Trip_ID: int
}
```

Columns can go on anything, a dataset or not. An `interface` lists the fields of a message, and a `contract` lists what it promises.

## Types

A type is any single word, with details in brackets if it has them: `string`, `bigint`, `decimal(18, 2)`, `array(string)`. Mermarch doesn't have a list, because every platform has its own. It compares types only in a [contract](#contracts), where it knows that `int` and `integer` are the same thing.

When many columns share a type, a unit and a meaning, name it once with `type`:

```mermarch
show columns
type money: decimal(18, 2) { unit AUD }
type stamp: timestamp { how "In UTC" }

trips = dataset "Trips" {
  trip_id: string key
  fee: money
  refund: money { null "no refund" }
  ended_at: stamp
}
```

`fee` is now a `decimal(18, 2)` in dollars everywhere, and one line changes all of them. A type can hold anything a column can except `key` and `from`, and can build on another type. What a column says for itself wins, except that classes add up. A column of a type with `class pii` has that class whatever else it says, until it says `masks pii`.

A type name that's nearly one of yours, such as `mony`, gets a warning.

## Keys and grain

`key` marks the primary key. Put it on several columns for a key made of several.

`grain` says in words the model can check what one row is. It names columns, or an [entity](terms.md) that a column points to or whose key is here.

```mermarch
show columns
entity bike "Bike" { means "A bike with a frame number"; key bike_id }

bikes = dataset "Bikes" "One row per bike" {
  grain bike
  bike_id: string key -> bike
  model: string
}
checks = dataset "Safety checks" "One row per bike and day" {
  grain bike_id, checked_on
  bike_id: string key -> bike
  checked_on: date key
  passed: bool
}
bikes -[data]-> checks
```

Grain is the fact people most often leave out, and the one that decides whether a sum is right. The [entities view](entities.md) reads keys and grain to work out which side of a join has many rows.

Naming something that isn't there is an error:

```{.mermarch .fails}
checks = dataset "Safety checks" {
  grain bike_id, checked_at
  bike_id: string key
  checked_on: date key
}
```

## Change a column in one environment

Write the column again in an [environment](environments.md), with only what differs. Its other settings stay.

```mermarch
show columns
class pii "Personal data"
riders = dataset "Riders" {
  rider_id: string key
  email: string { class pii; null "never gave one" }
}
environment test "Test" {
  extend riders { email: string { masks pii; how "made-up addresses" } }
}
use test
```

## What to show

Columns are left off the cards unless you ask, so a drawing of forty tables stays a drawing.

`show columns` puts every column on, with its type, key, unit, class and the entity it points to. The rest, such as `note`, `null` and `values`, goes in the [table of columns](#get-the-columns-out), and in the details of each column on the [interactive page](interactive.md#look-into-a-column). `show keys` puts on only the keys and the columns that point to an entity, which is usually enough to discuss how tables join.

```{.mermarch .source file="fleet.mermarch"}
entity rider "Rider" { means "Someone with an account"; key rider_id }
entity bike "Bike" { means "A bike with a frame number"; key bike_id }
trips = dataset "Trips" {
  trip_id: string key
  rider_id: string -> rider
  bike_id: string -> bike
  started_at: timestamp
  fee: decimal(18, 2) { unit AUD }
}
bikes = dataset "Bikes" {
  bike_id: string key -> bike
  model: string
  bought_on: date
}
bikes -[data]-> trips
```

```{.mermarch caption="show columns"}
include "fleet.mermarch"
show columns
```

```{.mermarch caption="show keys"}
include "fleet.mermarch"
show keys
```

`show` can also go in a named [view](views.md), so one file has a plain drawing and a detailed one. `show formulas` puts formulas on [metrics](terms.md). It can be combined with either, as in `show keys, formulas`.

## Contracts

A `contract` is what a producer promises: these columns, with these types, ready by then. It goes between the data and the people who read it.

```{.mermarch .wide}
show columns
direction right
clean = dataset "Clean trips" {
  trip_id: string key
  station: string
  fee: decimal(18, 2)
}
feed = contract "Trips feed" {
  compatible backward
  trip_id: string key
  station: string
  fee: decimal(18, 2)
}
planner = system "Route planner app"
clean -[data]-> feed -[serves]-> planner
```

`compatible` is `backward`, `forward`, `full` or `none`, and is a note for readers. The columns are checked. If the data behind the contract loses a column or changes its type, that's an error, and the message says what it breaks and for whom:

```{.mermarch .fails}
clean = dataset "Clean trips" {
  trip_id: string key
  station_code: string
  fee: float
}
feed = contract "Trips feed" {
  trip_id: string key
  station: string
  fee: decimal(18, 2)
}
planner = system "Route planner app"
clean -[data]-> feed -[serves]-> planner
```

[Lineage](lineage.md) has the exact conditions. To compare a contract with last month's version, see [checks in CI](ci.md).

## Get the columns out

One command writes every column as a table, for a data dictionary that can't fall behind the design.

```{.run .result}
mermarch table columns fleet.mermarch
```

[Tables](tables.md) covers the others, and how to put them in a document.

## See also

- [Lineage](lineage.md): where each column comes from, and what a change would touch.
- [Personal data](personal-data.md): classes that follow data downstream.
- [Terms and metrics](terms.md): what the columns mean, and formulas that agree.
- [Entities](entities.md): how tables join, drawn from their keys.
- [Lakehouse](lakehouse.md): a worked example with all of this in it.
