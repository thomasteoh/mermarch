# A lakehouse

A data platform with bronze, silver and gold tables, where every column says where it came from and every number has an agreed meaning.

Crumb Street Bakeries has 30 shops, a till system, a click and collect site, and a spreadsheet each shop fills in with what it baked. Head office wants one morning email with sales and waste.

The brief:

- The morning report arrives at 06:30, so the gold tables are due at 06:00.
- Net sales has one definition, and two reports can't disagree about it.
- Customer email addresses don't get past the first tidy-up.
- When a source changes a column, the data team knows which reports it reaches.

## Stage 1, one column all the way

Before drawing a platform, take one number from its source to a table. `from` is the only new idea.

```{.mermarch .wide}
direction right
show columns
type money: decimal(12, 2) { unit AUD }

tills = source "Till system" {
  sale_id: string key
  amount: money
  refund: money
}
sales = dataset "Sales" {
  tone silver
  sale_id: string key { from tills.sale_id }
  net_amount: money { from tills.amount, tills.refund; how "amount less refund" }
}
daily = dataset "Daily sales" {
  tone gold
  net_amount: money { from sales.net_amount; how "sum" }
}
```

There isn't an arrow in that file. The columns say what feeds what, so the lines follow from them. `type money` says the unit once, for every column that holds dollars.

## Stage 2, the whole platform

The full file has three sources, seven tables, three jobs, two metrics and two reports. It's long because it lists columns, and that's what makes the answers further down exact.

```{.mermarch .source file="lakehouse.mermarch"}
title "Crumb Street Bakeries data platform"
direction down
columns "Sources", "Bronze", "Silver", "Gold", "Use"

class pii "Personal data" { owner "Privacy lead" }
type money: decimal(12, 2) { unit AUD }

term net_sales "Net sales" { means "Till and online sales less refunds, excluding GST"; owner "Finance"; also "revenue" }
term waste_rate "Waste rate" { means "Loaves thrown out for each loaf baked"; owner "Operations" }
entity shop "Shop" { means "A bakery with its own till"; key shop_id; owner "Operations" }
entity product "Product" { means "Anything with a price"; key product_id; owner "Range team" }

src = group "Sources" {
  at "Sources"
  tills = source "Till system" "Every sale" {
    owner "Shops"; starts "01:00"; takes 20m
    sale_id: string key
    shop_id: string
    product_id: string
    sold_at: timestamp { watermark yes }
    amount: money
    refund: money { null "not refunded" }
  }
  online = source "Online orders" "Click and collect" {
    owner "Digital"; starts "01:00"; takes 10m
    order_id: string key
    email: string { class pii }
    shop_id: string
    product_id: string
    placed_at: timestamp { watermark yes }
    amount: money
  }
  bakes = source "Bake sheets" "One spreadsheet a shop" {
    owner "Operations"; starts "02:00"; takes 15m
    shop_id: string key
    product_id: string key
    baked_on: date key { watermark yes }
    baked: int
    binned: int
  }
}

bronze = group "Bronze, as received" {
  at "Bronze"
  owner "Data team"
  sales = dataset "Raw till sales" {
    tone bronze; retention 90d
    sale_id: string key { from src.tills.sale_id }
    shop_id: string { from src.tills.shop_id }
    product_id: string { from src.tills.product_id }
    sold_at: timestamp { from src.tills.sold_at }
    amount: money { from src.tills.amount }
    refund: money { from src.tills.refund }
  }
  orders = dataset "Raw web orders" {
    tone bronze; retention 90d
    order_id: string key { from src.online.order_id }
    email: string { from src.online.email }
    shop_id: string { from src.online.shop_id }
    product_id: string { from src.online.product_id }
    placed_at: timestamp { from src.online.placed_at }
    amount: money { from src.online.amount }
  }
  bakes = dataset "Raw bake sheets" {
    tone bronze; retention 90d
    shop_id: string key { from src.bakes.shop_id }
    product_id: string key { from src.bakes.product_id }
    baked_on: date key { from src.bakes.baked_on }
    baked: int { from src.bakes.baked }
    binned: int { from src.bakes.binned }
  }
}

silver = group "Silver, cleaned" {
  at "Silver"
  owner "Data team"
  sales = dataset "Sales" "Till and online together" {
    tone silver
    sale_id: string key { from bronze.sales.sale_id, bronze.orders.order_id }
    shop_id: string { from bronze.sales.shop_id, bronze.orders.shop_id }
    product_id: string { from bronze.sales.product_id, bronze.orders.product_id }
    customer: string { from bronze.orders.email; how "sha256"; masks pii; null "till sale" }
    sold_on: date { from bronze.sales.sold_at, bronze.orders.placed_at; how "date in shop's time zone" }
    net_amount: money { from bronze.sales.amount, bronze.sales.refund, bronze.orders.amount; how "amount less refund, less GST" }
  }
  bakes = dataset "Bakes" "Typos fixed" {
    tone silver
    shop_id: string key { from bronze.bakes.shop_id }
    product_id: string key { from bronze.bakes.product_id }
    baked_on: date key { from bronze.bakes.baked_on }
    baked: int { from bronze.bakes.baked }
    binned: int { from bronze.bakes.binned }
  }
}

gold = group "Gold, ready to use" {
  at "Gold"
  owner "Data team"
  daily = dataset "Daily sales" "By shop, product, day" {
    tone gold; ready_by "06:00"
    grain shop_id, product_id, sold_on
    shop_id: string key -> shop { from silver.sales.shop_id }
    product_id: string key -> product { from silver.sales.product_id }
    sold_on: date key { from silver.sales.sold_on }
    net_amount: money { from silver.sales.net_amount; how "sum"; means net_sales }
  }
  waste = dataset "Daily waste" "By shop, product, day" {
    tone gold; ready_by "06:00"
    grain shop_id, product_id, baked_on
    shop_id: string key -> shop { from silver.bakes.shop_id }
    product_id: string key -> product { from silver.bakes.product_id }
    baked_on: date key { from silver.bakes.baked_on }
    baked: int { from silver.bakes.baked }
    binned: int { from silver.bakes.binned }
  }
}

use_it = group "Metrics and reports" {
  at "Use"
  sales = metric "Net sales" { formula "sum(net_amount)"; means net_sales; unit AUD; owner "Finance" }
  waste = metric "Waste rate" { formula "sum(binned) / sum(baked)"; means waste_rate; owner "Operations" }
  morning = report "Morning report" "Emailed to shop managers" { owner "Operations"; ready_by "06:30" }
  board = report "Board pack" "Monthly" { owner "Finance" }
}

load = pipeline "Load" "Copies new rows" { at "Bronze"; owner "Data team"; mode incremental; starts "02:30"; takes 40m; idempotent yes }
clean = pipeline "Clean" "Joins and fixes" { at "Silver"; owner "Data team"; takes 45m }
build = pipeline "Build" "Sums by day" { at "Gold"; owner "Data team"; takes 30m }

src.tills -[data]-> load
src.online -[data]-> load
src.bakes -[data]-> load
load -[writes]-> bronze.sales
load -[writes]-> bronze.orders
load -[writes]-> bronze.bakes
bronze.sales -[data]-> clean
bronze.orders -[data]-> clean
bronze.bakes -[data]-> clean
clean -[writes]-> silver.sales
clean -[writes]-> silver.bakes
silver.sales -[data]-> build
silver.bakes -[data]-> build
build -[writes]-> gold.daily
build -[writes]-> gold.waste
gold.daily -[data]-> use_it.sales
gold.waste -[data]-> use_it.waste
use_it.sales -[serves]-> use_it.morning
use_it.waste -[serves]-> use_it.morning
use_it.sales -[serves]-> use_it.board

environment full "Everything" {}
environment bare "Tables without the jobs" { without load, clean, build }
use full

trace sale "One sale, from till to report" {
  src.tills -> load "Copied at 02:30" -> bronze.sales "Kept 90 days" -> clean -> silver.sales "Refunds taken off" -> build -> gold.daily "Summed by day" -> use_it.sales -> use_it.morning "Read at 06:30"
}

view overview "The platform on one page" { as board }
view steps "The steps" { depth 1; direction right }
view sales "Where net sales comes from" { use bare; trace gold.daily.net_amount up; show columns; direction right }
view customer "Where the email address goes" { use bare; trace src.online.email down; show columns; direction right }
view tables "The gold tables" { as entities; only gold }
view words "What the numbers mean" { as meaning }
view paths "Every path through the platform" { as transit }
view path "One sale" { follow sale }
```

Three choices are worth copying:

- **The jobs are on the path.** Data goes from a source to `load` to a bronze table, so the tool can work out when each table is ready.
- **`at` names a board column on every group.** One view uses it, and the others ignore it.
- **An environment without the jobs.** Column views read better with tables only, and `bare` takes the three jobs out. Tables that lose their job are joined by the lines their columns imply.

## The platform on one page

A board puts things where you say, which suits a picture people will come back to.

```{.mermarch .drawing view=overview caption="The board view, with a column for each layer"}
include "lakehouse.mermarch"
```

The same model as a train map shows how many ways there are through it. The green line is the trace called `sale`.

```{.mermarch .drawing view=paths caption="The transit view"}
include "lakehouse.mermarch"
```

## Where a number comes from

The board meeting asks why net sales dropped. This view traces the gold column back, and shows only the tables it passes through.

```{.mermarch .drawing view=sales caption="Upstream of gold.daily.net_amount"}
include "lakehouse.mermarch"
```

The command names the columns too:

```{.run}
mermarch trace lakehouse.mermarch gold.daily.net_amount up
```

## Where an email address goes

`class pii` is written once, on the source column. It follows the data into bronze, and stops at silver because `customer` says `masks pii`.

```{.mermarch .drawing view=customer caption="Downstream of src.online.email"}
include "lakehouse.mermarch"
```

The mask is a claim by whoever wrote it. Mermarch records that and can't test the hash.

## What the numbers mean

A term is a definition with an owner. The metric and the gold column both point at it.

```{.mermarch .drawing view=words caption="The meaning view"}
include "lakehouse.mermarch"
```

```{.mermarch .drawing view=tables caption="The gold tables and the business things they're keyed on"}
include "lakehouse.mermarch"
```

Two tables for the document come out of the same file:

```{.run .result}
mermarch table glossary lakehouse.mermarch
```

```{.run .result}
mermarch table metrics lakehouse.mermarch
```

## Before changing a source

The till vendor plans to rename `refund`. Ask who cares:

```{.run}
mermarch impact lakehouse.mermarch src.tills.refund
```

Three teams, by name, from one column. Lines marked coarse come from a connection rather than from a column, so they may include something that isn't affected. The others are exact.

## Change one thing

A new cleaning step takes three hours rather than 45 minutes. An environment can say that without touching the design, and the check fails:

```{.mermarch .fails env=slow}
include "lakehouse.mermarch"
environment slow "A slower clean" { extend clean { takes 3h } }
```

Nobody wrote "06:40" anywhere. The tool added up the job times along the path and compared them with each promise. A job that says nothing about how long it takes counts as no time, so the real finish is never earlier than this.

The other common mistake is a second version of a number, which is an error:

```{.mermarch .fails}
include "lakehouse.mermarch"
takings = metric "Takings" { formula "sum(net_amount) * 1.1"; means net_sales; unit AUD }
gold.daily -[data]-> takings
```

A column that was never there is an error too, and the message names it:

```{.mermarch .fails}
include "lakehouse.mermarch"
vouchers = dataset "Vouchers" {
  tone gold
  value: money { from src.tills.discount }
}
```

## Variations to try

- Set `mode streaming` on `load` and see the schedule check go quiet, because there's no nightly run to add up.
- Take `watermark yes` off the bake sheets. `check` warns that an incremental load can't tell which rows are new.
- Add a rule that gold tables hold no personal data, as [the privacy example](privacy.md) does.
- Turn a bronze, silver and gold set into a [module](modules.md) if you have thirty sources rather than three.
- Add `volume` to the source lines so the widest line is your biggest bill.

## See also

- [Lineage](lineage.md) explains exact and coarse steps.
- [Terms, entities and metrics](terms.md) covers formulas and units.
- [Board](board.md) covers `columns`, `bands` and `at`.
- [Machine learning](machine-learning.md) starts from tables like these.
