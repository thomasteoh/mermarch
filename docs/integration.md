# Joining business systems

An ERP, a CRM and a warehouse joined by files and an API, with contracts for what each one promises and marks for what nobody has checked.

Tall Oak Furniture makes tables to order. Orders live in an ERP installed in 2014, customers in a CRM, and workshop hours in a planner that one person understands. The owners want margin by range and sales by suburb, every morning.

The brief:

- One page that both the finance manager and the developer can read.
- What each system promises to send is written down, and a broken promise fails the build.
- Names and emails stay in the CRM. The warehouse needs a suburb, not a person.
- Guesses look like guesses.

## Stage 1, a promise between two systems

A `contract` is a list of columns that one side promises. The ERP's own tables can change as long as the file keeps its shape.

```{.mermarch .wide}
direction right
show columns
erp = system "ERP" {
  order_no: string key
  amount: decimal(10, 2) { unit AUD }
  internal_code: string
}
file = contract "Orders file" "CSV, nightly" {
  compatible backward
  order_no: string { from erp.order_no }
  amount: decimal(10, 2) { unit AUD; from erp.amount }
}
orders = dataset "Orders" {
  order_no: string key { from file.order_no }
  amount: decimal(10, 2) { unit AUD; from file.amount }
}
```

`internal_code` isn't in the contract, so nobody downstream may count on it.

## Stage 2, the whole estate

```{.mermarch .source file="integration.mermarch"}
title "Tall Oak Furniture integrations"
view board
columns "Business systems", "Ways out", "Warehouse", "Readers"
bands "Data", "Shared"

class pii "Personal data" { owner "Office manager" }

biz = group "Business systems" {
  at "Data", "Business systems"
  erp = system "ERP" "Stock and orders" {
    owner "Finance"
    order_no: string key
    item_no: string
    customer_no: string
    amount: decimal(10, 2) { unit AUD }
    changed_at: timestamp { watermark yes }
  }
  crm = system "CRM" "Customers, quotes" {
    owner "Sales"
    customer_no: string key
    name: string { class pii }
    email: string { class pii }
    suburb: string
    changed_at: timestamp { watermark yes }
  }
  plant = system "Workshop planner" "Jobs and hours" { owner "Workshop"; status unconfirmed }
}

out = group "Ways out" {
  at "Data", "Ways out"
  orders = contract "Orders file" "CSV, nightly at 01:00" {
    owner "Finance"; compatible backward
    order_no: string { from biz.erp.order_no }
    item_no: string { from biz.erp.item_no }
    customer_no: string { from biz.erp.customer_no }
    amount: decimal(10, 2) { unit AUD; from biz.erp.amount }
  }
  people = contract "Customers API" "REST, 100 calls a minute" {
    owner "Sales"; compatible backward
    customer_no: string { from biz.crm.customer_no }
    suburb: string { from biz.crm.suburb }
  }
  jobs = interface "Planner export" "Someone presses a button?" { owner "Workshop"; status unconfirmed }
}

wh = group "Warehouse" {
  at "Data", "Warehouse"
  owner "Data team"
  load = pipeline "Nightly load" "Checks each contract" { starts "02:00"; takes 30m; mode full }
  orders = dataset "Orders" "By order line" {
    order_no: string key { from out.orders.order_no }
    item_no: string { from out.orders.item_no }
    amount: decimal(10, 2) { unit AUD; from out.orders.amount }
    suburb: string { from out.people.suburb }
  }
  hours = dataset "Workshop hours" { status planned }
}

read = group "Readers" {
  at "Data", "Readers"
  margin = report "Margin by range" { owner "Finance"; ready_by "07:00" }
  areas = report "Sales by suburb" { owner "Sales" }
}

shared = group "Shared" {
  at "Shared"
  ids = identity "Staff sign-in" { owner "Office manager" }
  keys = secret "Passwords and keys" { owner "Office manager"; rotates 90d }
  watch = monitor "File watcher" "Alerts at 01:30" { owner "Data team" }
}

biz.erp -[data]-> out.orders
biz.crm -[data]-> out.people
biz.plant -[data]-> out.jobs { status unconfirmed }
out.orders -[data]-> wh.load
out.people -[data]-> wh.load
out.jobs -[data]-> wh.hours { status unconfirmed }
wh.load -[writes]-> wh.orders
wh.orders -[serves]-> read.margin
wh.orders -[serves]-> read.areas
shared.keys -[access]-> wh.load
shared.ids -[access]-> read.areas
shared.watch -[monitors]-> out.orders

view flow "The same thing as a flow" { as flow; lines data; direction right }
view contracts "What each file promises" { as flow; trace wh.orders up; show columns; use bare }
view grid "What feeds what" { as matrix; lines data }
view orders "Around the orders table" { focus wh.orders }

environment full "Everything" {}
environment bare "Without the load job" { without wh.load }
use full
```

```{.mermarch .drawing caption="The board: columns for stages, bands for data and shared parts"}
include "integration.mermarch"
```

`view board` makes this the file's own drawing. The columns are the order people explain it in, and each group says where it sits with `at`. A board stays still when you add a system, so a reader who knows last month's version can find their way.

## What nobody has checked

The workshop planner is a rumour with an export button. Everything about it is `status unconfirmed`, which draws a question mark on boxes and lines. The table is the agenda for the next meeting:

```{.run .result}
mermarch table unconfirmed integration.mermarch
```

`status planned` is different. Someone has decided it, and it isn't built. That's the dashed box for workshop hours.

## The same model, drawn other ways

As a flow, with data lines only. The shared services drop out, since they carry no data:

```{.mermarch .drawing view=flow caption="lines data"}
include "integration.mermarch"
```

With columns, to show what each file promises:

```{.mermarch .drawing view=contracts caption="Upstream of the warehouse's orders table"}
include "integration.mermarch"
```

Names and emails sit in the CRM card and nowhere after it. The API never offered them.

From the orders table's point of view:

```{.mermarch .drawing view=orders caption="focus wh.orders"}
include "integration.mermarch"
```

And as a grid, which is what an integration register usually is:

```{.mermarch .drawing view=grid caption="What feeds what"}
include "integration.mermarch"
```

## Asking the file questions

Finance wants to change how order amounts are worked out in the ERP:

```{.run}
mermarch impact integration.mermarch biz.erp.amount
```

The sales manager asks where the suburb comes from:

```{.run}
mermarch trace integration.mermarch wh.orders.suburb up
```

## Change one thing

A developer adds a discount column. In the ERP it's a whole number of percent, but the contract promises a decimal, so the check fails:

```{.mermarch .fails}
include "integration.mermarch"
extend biz.erp { discount: int }
extend out.orders { discount: decimal(10, 2) { from biz.erp.discount } }
extend wh.orders { discount: decimal(10, 2) { from out.orders.discount } }
```

The message names the readers that would break. Promising a column the ERP doesn't have fails too:

```{.mermarch .fails}
include "integration.mermarch"
extend out.orders { delivery_date: date }
```

If the types differ on purpose, say how the value is converted with `how`, and the check accepts it:

```{.mermarch .source file="discount.mermarch"}
include "integration.mermarch"
extend biz.erp { discount: int }
extend out.orders { discount: decimal(10, 2) { from biz.erp.discount; how "percent of amount" } }
extend wh.orders { discount: decimal(10, 2) { from out.orders.discount } }
```

```{.run}
mermarch check discount.mermarch
```

## Variations to try

- Move the planner from unconfirmed to live once somebody has watched the export run.
- Slow the nightly load to 6 hours. The margin report is due by 07:00, so `check` objects.
- Add a contract for data going the other way, such as credit limits from the ERP to the CRM.
- Give the shared band its own owner rule: every secret says how often it `rotates`.
- Add a second warehouse table and see who else reads each contract.

## Limits

A contract here is a description. Mermarch compares it with the columns in the same model, and it doesn't open the file or call the API. To catch a real change, test the real thing and update the model when it moves.

## See also

- [Board](board.md) covers columns, bands and `at`.
- [Lineage](lineage.md) covers `from` and `how`.
- [Problems](problems.md) lists every message by its code.
- [An event-driven system](events.md) joins systems with topics instead.
