# Worked examples

Thirteen complete designs, twelve for invented companies and one real, each with its full source, several views, real command output and a change to try.

Pick the one nearest to your problem, copy its source, and start deleting. Every page follows the same order: the brief, the source built up in stages, the views, the questions you can ask it, and one deliberate change with what the tool says about it. The drawings on this page are cut-down versions.

| If you need to | Start with |
|---|---|
| Draw a system for a design document | [A web shop](web-shop.md) |
| Show where a number comes from | [A lakehouse](lakehouse.md) |
| Repeat one shape many times | [Software for many customers](multi-tenant.md) |
| Compare today with a target | [Moving off an old system](migration.md) |
| Record why a design is the way it is | [Two regions](two-regions.md) |
| Get through a privacy or security review | [Personal data](privacy.md) or [a hub and spoke network](network.md) |
| Show how code gets to production | [From code to production](delivery.md) |
| Put half-known facts in front of people | [Joining business systems](integration.md) |

## Applications

### A web shop

Three tiers, a cache, a queue and a payments provider for a plant shop. It teaches groups, line styles, views of one model, and a numbered trace of one order. [Read it](web-shop.md).

```{.mermarch .drawing caption="One order, step by step"}
direction right
shopper = person "Shopper"
shop = group "Shop" {
  web = app "Storefront"
  api = service "Shop API"
  web -> api
}
pay = system "Payments provider"
jobs = queue "Order jobs"
worker = job "Order worker"
shopper -> shop.web
shop.api -> pay
shop.api -[writes]-> jobs -[data]-> worker
trace buy { shopper -> shop.web "Checks out" -> shop.api -> jobs "Order placed" -> worker "Books a parcel" }
follow buy
```

### An event-driven system

Topics, four consumers, retries and dead letters for a meal box company. It teaches modules, a kind with a setting that has to be there, and rules that fail the build. [Read it](events.md).

```{.mermarch .drawing caption="One consumer, from a module"}
direction right
placed = queue "order.placed"
billing = group "Billing" {
  app = service "Handler" "Charges the card"
  retry = queue "Retry" "3 tries"
  dead = queue "Dead letters" { tone bad }
  app -[data]-> retry -[data]-> dead
}
placed -[data]-> billing.app
```

### Microservices

Twelve services and five teams behind one ticket shop. It teaches slicing: by depth, by team, by focus and as a grid, with an owner on everything. [Read it](microservices.md).

```{.mermarch .drawing caption="What calls what"}
view matrix
buy = group "Buying" {
  basket = service "Basket"
  seats = service "Seats"
  orders = service "Orders"
  basket -> seats
  basket -> orders
}
after = group "After the sale" {
  tickets = service "Tickets"
  people = service "Accounts"
  tickets -> people
}
bus = queue "Order events"
buy.orders -[writes]-> bus
bus -[data]-> after.tickets
```

### Software for many customers

Two regions and three big customers made from two lists. It teaches modules with settings, loops over records, and a rule that keeps data in its region. [Read it](multi-tenant.md).

```{.mermarch .drawing caption="Two uses of one module"}
direction down
module region_stack {
  given copies: number
  api = service "Roster API" "{copies} instances"
  jobs = queue "Jobs"
  shared = database "Shared database"
  api -[writes]-> jobs
  api -[writes]-> shared
}
au = region_stack "Australia" { copies 6 }
nz = region_stack "New Zealand" { copies 2 }
```

## Data

### A lakehouse

Bronze, silver and gold tables for a bakery chain, down to the column. It teaches lineage, shared definitions, a schedule check, and six ways to draw one platform. [Read it](lakehouse.md).

```{.mermarch .drawing caption="Columns say where they come from"}
direction right
show columns
tills = source "Till system" {
  sale_id: string key
  amount: decimal(12, 2) { unit AUD }
  refund: decimal(12, 2) { unit AUD }
}
sales = dataset "Sales" {
  tone silver
  sale_id: string key { from tills.sale_id }
  net_amount: decimal(12, 2) { unit AUD; from tills.amount, tills.refund }
}
daily = dataset "Daily sales" {
  tone gold
  net_amount: decimal(12, 2) { unit AUD; from sales.net_amount }
}
```

### A machine learning pipeline

Features, training, a registry and drift checks for a library system that wants to buy the right number of copies. It teaches formulas in labels, references, and keeping personal data out of a model. [Read it](machine-learning.md).

```{.mermarch .drawing caption="A formula and its source, on the drawing"}
direction right
ref paper "Holds predict demand, 2024 study" "https://example.com/holds-study"
store = dataset "Feature store" "By title and week"
fit = pipeline "Fit the model" "$y_t = \beta_0 + \beta_1 h + \beta_2 y_{t-1}$ [^paper]"
score = job "Judge it" "Pass if $\text{MAPE} \le 20\%$"
registry = storage "Model registry"
store -[data]-> fit -[data]-> score -[writes]-> registry
```

### Joining business systems

An ERP, a CRM and a warehouse at a furniture maker, joined by a file and an API. It teaches the board view, contracts between systems, and marks for what nobody has confirmed. [Read it](integration.md).

```{.mermarch .drawing caption="A board, with one part still a guess"}
view board
columns "Systems", "Ways out", "Warehouse"
erp = system "ERP" { at "Systems" }
crm = system "CRM" { at "Systems" }
plant = system "Workshop planner" { at "Systems"; status unconfirmed }
file = contract "Orders file" "Nightly" { at "Ways out" }
api = contract "Customers API" { at "Ways out" }
export = interface "Planner export" { at "Ways out"; status unconfirmed }
orders = dataset "Orders" { at "Warehouse" }
hours = dataset "Workshop hours" { at "Warehouse"; status planned }
erp -[data]-> file -[data]-> orders
crm -[data]-> api -[data]-> orders
plant -[data]-> export -[data]-> hours
```

### Sensors and alerts

Freezer probes, edge boxes and a pager for a cold store. It teaches volumes and line widths, a stream, and a trace that doubles as a drill. [Read it](sensors.md).

```{.mermarch .drawing caption="Width follows volume"}
direction right
probes = source "420 probes" "Each 10 seconds"
edge = compute "Edge box" "Averages by minute"
hub = queue "Device hub"
history = storage "History" "Kept 7 years"
alerts = queue "Alerts"
probes -[data]-> edge { volume "3 GB/day" }
edge -[data]-> hub { volume "315 MB/day" }
hub -[data]-> history { volume "300 MB/day" }
hub -[data]-> alerts { volume "40 KB/day" }
```

## Platforms and governance

### A hub and spoke network

Subnets, a firewall, private endpoints and identities for a hotel booking site. It teaches vendor kinds, addresses, access lines, and answering a security review from one file. [Read it](network.md).

```{.mermarch .drawing caption="Networks inside networks"}
direction right
inet = network "Internet"
spoke = azure.vnet "Booking spoke" {
  meta "10.60.16.0/20"
  edge = azure.subnet "Edge subnet" {
    meta "10.60.16.0/24"
    agw = azure.app_gateway "Web gateway"
  }
  apps = azure.subnet "Apps subnet" {
    meta "10.60.18.0/23"
    rooms = azure.app_service "Rooms API"
  }
}
sql = azure.sql_database "Reservations"
inet -[connects_to]-> spoke.edge.agw "HTTPS only"
spoke.edge.agw -> spoke.apps.rooms
spoke.apps.rooms -[connects_to]-> sql
```

### Two regions

Disaster recovery for a bike hire scheme. It teaches requirements with numbers, patterns with costs, a recorded decision, and copies that appear because of it. [Read it](two-regions.md).

```{.mermarch .drawing caption="The copy came from the decision"}
direction right
hires = database "Hires"
recover = requirement "Lose at most 5 minutes" { rpo 5m }
recover -[applies_to]-> hires
pattern live_copy "Live copy" {
  for r in every requirement where r.rpo <= 15m
  for d in r.applies_to where d is database
  cost high
  downside "Pays for a second database"
  make {
    copy[d] = database "{d.label}, copy" "Other region"
    d -[data]-> copy[d]
  }
}
choice = decision "Keep a live copy" { addresses recover; choose live_copy; because "Replaying a log is too slow" }
```

### Moving off an old system

Today, midway and target for a bookshop's website. It teaches environments as points in time, tags with a look of their own, and a plan written by `diff`. [Read it](migration.md).

```{.mermarch .drawing caption="Midway, with what goes away and what's temporary"}
direction right
shopper = person "Shopper"
door = gateway "Router" { tag "temporary" }
old = app "Old shop" { tag "retires" }
new = app "New shop"
shopper -> door
door -> old "Checkout"
door -> new "Browsing"
style tag "retires" { look outline; texture hatch; key "Goes away" }
style tag "temporary" { accent "#B45309"; look bar; key "Only during the move" }
```

### Personal data, start to finish

A cinema loyalty club, from the join form to deletion. It teaches classes, masks, rules, waivers that run out, controls, and who can read what. [Read it](privacy.md).

```{.mermarch .drawing caption="The class pii stops at the mask"}
direction right
show columns
class pii "Personal data" { owner "Privacy lead" }
tills = source "Ticket sales" {
  card_no: string { class pii }
  film: string
}
raw = dataset "Raw visits" {
  card_no: string { from tills.card_no }
  film: string { from tills.film }
}
visits = dataset "Visits" {
  visitor: string { from raw.card_no; how "keyed hash"; masks pii }
  film: string { from raw.film }
}
```

### From code to production

How Mermarch is tested and released, from its own workflow files. It teaches icons, grids that hold arrows, and one model seen as an overview, a change and a release. [Read it](delivery.md).

```{.mermarch .drawing caption="The shape of it"}
direction right
change = box "Change" { icon pull_request }
ci = job "Tests" { icon test }
site = app "Website" { icon web_app }
release = job "Release" { icon release }
change -> ci
ci -> site "From main"
ci -> release "From a tag"
```

## Using one of these

1. Copy the full source from the page into a file, such as `ours.mermarch`.
2. Run `mermarch serve ours.mermarch` and keep the preview beside your editor.
3. Change labels first, then take out what you don't have. `check` names anything that still points at something you removed.
4. Keep the rules. They're the part that's hard to add later.

The companies, people and addresses are all invented. Every drawing and every line of output on these pages is made by the current version of the tool when the site is built.

## See also

- [The tutorial](tutorial.md), if this is all new.
- [The language](language.md) for what each word means.
- [Views](views.md) for the ways to draw one model.
