# Lineage

Lineage says where each column comes from, so you can trace a number back to its source, or ask what breaks if you change it.

Say it with `from`, on the column that receives the data.

```{.mermarch .wide}
show columns
direction right
till = dataset "Till sales" {
  sale_id: string key
  amount: decimal(18, 2)
}
daily = dataset "Sales by day" {
  total: decimal(18, 2) { from till.amount; how "summed by day" }
}
till -[data]-> daily "Nightly"
```

`how` says in words what's done on the way. Mermarch keeps the words and doesn't run them. It never connects to your data, so lineage is what you've written, not what a job did last night.

## Say where a column comes from

This bakery chain's design is used for the rest of the page.

```{.mermarch file="sales.mermarch"}
title "From till to sales report"
class pii "Personal data" { owner "Privacy officer" }

shop = source "Shops" {
  owner "Shop systems"
  sales = dataset "Till sales" {
    sale_id: string key
    email: string { class pii }
    amount: decimal(18, 2)
    changed_at: timestamp { watermark yes }
  }
  stores = dataset "Stores" {
    store_id: string key
    region: string
  }
}
load = pipeline "Load sales" { mode incremental; starts "02:00"; takes 40m; owner "Data team" }
clean = dataset "Clean sales" {
  owner "Data team"
  sale_id: string key { from shop.sales.sale_id }
  buyer: string { from shop.sales.email; how "sha256"; masks pii }
  amount: decimal(18, 2) { from shop.sales.amount }
  loaded_at: timestamp { from none; how "when the load ran" }
}
daily = dataset "Sales by region" {
  owner "Data team"
  region: string { from shop.stores.region }
  total: decimal(18, 2) { from clean.amount; how "summed" }
  average: decimal(18, 2) { from clean.amount, clean.sale_id; how "amount over sales" }
}
board = report "Sales report" { owner "Finance"; ready_by "06:00" }

shop.sales -[data]-> load -[writes]-> clean
clean -[data]-> daily
shop.stores -[data]-> daily
daily -[serves]-> board
```

There are four things to write after `from`:

| Write | It means |
|---|---|
| `from shop.sales.amount` | That column |
| `from clean.amount, clean.sale_id` | Both of them |
| `from clean` | Something in that dataset, and you don't know which column |
| `from none` | The pipeline makes it, so nothing upstream reaches it |

Names are paths, the same as in a connection. A column that isn't there is an error, with the nearest name:

```{.mermarch .fails}
till = dataset "Till sales" { sale_id: string; amount: int }
daily = dataset "Sales by day" { total: int { from till.amuont } }
```

You don't have to go through the pipeline. `clean.amount` comes from `shop.sales.amount`, and Mermarch works out that `load` lies between, from the lines.

If a column comes from a dataset and no line joins the two, a line is added, so a drawing can't show them as unrelated. This file has no connections at all:

```mermarch
direction right
flour = dataset "Flour deliveries" { kilos: int }
stock = dataset "Stock on hand" { kilos: int { from flour.kilos } }
```

`mermarch explain` marks such a line as made by the compiler, with its reason.

## Coarse lineage

You don't need `from` to have lineage. Lines are enough. A column with no `from` could come from anything that arrives at its dataset, so that's what a trace says, and it marks the step `coarse`.

```{.mermarch file="coarse.mermarch"}
show columns
direction right
till = dataset "Till sales" { sale_id: string; email: string }
copy = dataset "Copy" { sale_id: string; note: string }
till -[data]-> copy
```

```{.run}
mermarch trace coarse.mermarch copy.note up
```

Coarse lineage claims too much and never too little. That's the safe way round for [personal data](personal-data.md): until someone says where `note` comes from, it might hold an email address. Add `from` where the exact answer matters, and leave the rest coarse.

## Which lines carry data

Lineage follows only the lines data moves along. For `reads` it goes against the arrow, because a report that reads a table gets data from it.

| Line | Data moves |
|---|---|
| `-[data]->`, `-[writes]->`, `-[derives]->`, `-[serves]->` | With the arrow |
| `-[reads]->` | Against it |
| `<-[data]->` | Both ways |
| `->`, `calls`, `grants`, `runs_on` and the rest | Not at all |

So a plain arrow, which is a request, never appears in a trace. If a trace is missing a step, that's the first thing to check. The other is a formula: a [metric](terms.md) is fed by the columns its formula names, and by no others when it names them all.

## Follow it up or down

`mermarch trace FILE NAME up` lists what feeds something. `down` lists what it feeds. The name is an element or a column.

```{.run}
mermarch trace sales.mermarch daily.average up
mermarch trace sales.mermarch shop.sales.amount down
```

Each line gives the number of steps, the element and columns, what it is, and how it was reached: by a `from` or by a line, and next to what. `through` lists pipelines the columns pass that say nothing about columns themselves.

`perhaps` comes before columns that don't say where they come from, when others in the same dataset do. They could be touched as well.

The report is `coarse`, because it lists no columns. `daily.region` isn't in the second answer, because `from` says it comes from the stores.

Ask about a whole dataset, and lines count as well as columns:

```{.run}
mermarch trace sales.mermarch board up
```

A view can show the same answer as a drawing.

```{.mermarch caption="trace daily.average up"}
include "sales.mermarch"
trace daily.average up
show columns
```

With `show columns`, a card lists only the columns on the way, and lines go from column to column. `clean.buyer` isn't there, because the average has nothing to do with it. A column made from its neighbour says so in words, and a card with `perhaps` on it has columns that nobody has traced.

Lines meet columns only when the flow goes to the right, so that's the way it's drawn unless you say otherwise. With `direction down`, or in another view, the cards still list only those columns and the lines join the cards. `row` and `column` have no say in a drawing of one column. Leave out `show columns` for the tables alone.

On the [interactive page](interactive.md#look-into-a-column) you can follow any column without writing a `trace` at all.

Put it in a [named view](traces.md) to keep it with the file. For a path you want to narrate, step by step, write a [trace](traces.md) of your own.

## See what a change would touch

`mermarch impact` answers "if I change this, who do I tell?". It lists everything downstream and the owners.

```{.run}
mermarch impact sales.mermarch shop.sales.email
```

The sales report isn't in the list. The email reaches `clean.buyer`, and nothing further on is built from that column.

Asked about a platform, it starts with what runs on it or is stored in it, then follows the data from there.

```{.mermarch .wide file="platform-sales.mermarch"}
direction right
cluster = compute "Data cluster"
lake = storage "Lake"
load = pipeline "Load sales" { owner "Data team" }
clean = dataset "Clean sales" { owner "Data team" }
board = report "Sales report" { owner "Finance" }
load -[writes]-> clean -[serves]-> board
load -[runs_on]-> cluster
clean -[stored_in]-> lake
```

```{.run}
mermarch impact platform-sales.mermarch cluster
```

Both commands take `--json`, for a script. To see what a change you've already made would break, compare two versions with [`mermarch diff`](ci.md).

## Groups

A line to a group arrives at everything inside it. A line from a group leaves everything inside. Two things in one group don't feed each other because of it.

```{.mermarch file="grouped.mermarch"}
direction right
feed = source "Shops"
lake = group "Lake" {
  sales = dataset "Sales"
  staff = dataset "Staff hours"
}
out = report "Weekly report"
feed -[data]-> lake
lake -[serves]-> out
```

```{.run}
mermarch trace grouped.mermarch lake.sales up
mermarch trace grouped.mermarch out up
```

It's quick to draw, and coarse. Draw to the dataset itself when you know which one.

## Modules and loops

Lineage goes through anything a [module](modules.md) or a loop makes. The columns of what's made can use the loop's variable.

```{.mermarch .wide file="feeds.mermarch"}
show columns
direction right
module tidy {
  given feeds: list
  for f in feeds {
    raw[f] = dataset "Raw {f}" { tone bronze; id: string key; day: date }
    clean[f] = dataset "Clean {f}" {
      tone silver
      id: string key { from raw[f].id }
      day: date { from raw[f].day }
    }
    raw[f] -[data]-> clean[f]
  }
}
lake = tidy "Lake" { feeds ["sales", "stock"] }
week = dataset "Week" { day: date { from lake.clean[sales].day, lake.clean[stock].day } }
lake.clean[sales] -[data]-> week
lake.clean[stock] -[data]-> week
```

```{.run}
mermarch trace feeds.mermarch week.day up
```

## What gets checked

`mermarch check` looks for designs that can't work. Each check needs certain facts. If you haven't written one of them, the check says nothing, because a warning that's a guess is soon ignored.

### A source that has gone

Shown above: `from` names a column that isn't there. It's an error the first time a source column is renamed and one reader is forgotten.

### An incremental load with nothing to go by

A pipeline with `mode incremental` loads only new rows, so something it reads needs a column with `watermark yes`. This one doesn't, so there's a warning:

```{.mermarch .fails}
till = dataset "Till sales" { sale_id: string key; amount: int }
load = pipeline "Load sales" { mode incremental }
till -[data]-> load
```

It keeps quiet when the source lists no columns, when it's a `queue`, or when it has its own way to say what's new, written as `capture "Change feed"` on the source.

### A promise the schedule breaks

`ready_by` is when something is due. `starts` and `takes` say when a job runs and for how long. Mermarch adds up the chain before it and works out the earliest it could be ready. If that's after the promise, it's an error:

```{.mermarch .fails}
load = pipeline "Load sales" { starts "05:00"; takes 90m }
clean = dataset "Clean sales"
build = pipeline "Build report" { takes 45m }
board = report "Sales report" { ready_by "07:00" }
load -[writes]-> clean -[data]-> build -[serves]-> board
```

- `ready_by` goes on a dataset, pipeline, metric or report. `starts` and `takes` go on a pipeline, job or source. A start time is what sets the clock, so a chain with none isn't checked.
- A pipeline with its own `starts` runs then, or later if what it reads isn't ready.
- `schedule` can say `daily`, `nightly`, `weekdays`, `weekly` or `monthly`. Anything else, such as `hourly`, and `mode streaming`, mean it could run at any time, so it isn't checked.
- Only lines between single things count, not lines to a group.
- Anything with no `takes` counts as taking no time. The true answer is never earlier than the one you get.

### A contract that can't be kept

A [contract](data.md#contracts) lists columns that the data behind it doesn't have, or has as another type. This one has both faults, and each is an error:

```{.mermarch .fails}
clean = dataset "Clean sales" { sale_id: string; amount: float }
feed = contract "Sales feed" { sale_id: string; amount: decimal(18, 2); store: string }
books = system "Accounts"
clean -[data]-> feed -[serves]-> books
```

It's reported only when something reads the contract, because a promise to nobody breaks nobody. Different names for one type match: `int` and `integer`, `string` and `varchar`, `timestamp` and `datetime`. A column with both `from` and `how` isn't compared, because the work on the way may change its type on purpose.

### Platforms that can't reach each other

A pipeline runs on one platform and reads from another, and nothing joins the two networks. That's a warning:

```{.mermarch .fails}
till = dataset "Till sales"
load = pipeline "Load sales"
till -[data]-> load

office = compute "Office server"
cloud = compute "Cloud cluster"
net = network "Cloud network"
till -[stored_in]-> office
load -[runs_on]-> cloud
cloud -[connects_to]-> net
```

It needs `runs_on` or `stored_in` for both, and at least one `connects_to` line about either. Being inside the same `network` counts as joined. [Networks](network.md) has a full example.

### What isn't checked

- Types between ordinary datasets. `from` can join a `string` to an `int` with no complaint, because the work on the way often casts. Only contracts compare types.
- Joins. Mermarch doesn't know which columns you join on, so it can't warn about a join that repeats rows. Write `grain` on both sides and the [entities view](entities.md) shows which side has many.
- Whether any of it is true. Lineage is a claim by whoever wrote it.

## See also

- [Personal data](personal-data.md): classes that travel along this lineage.
- [Traces](traces.md): paths you write and number yourself.
- [Transit](transit.md): lineage as a train map.
- [Checks in CI](ci.md): run these checks on every change.
- [Every problem](problems.md): what each code means.
