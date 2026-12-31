# A web shop

A three-tier online shop with a cache, a queue and a payments provider, built up in three stages and then drawn four ways.

Fernway Plants sells pot plants online. The design has to answer the questions people ask about any shop: where a request goes, what's stored where, which parts another company runs, and what still works when the parcel carrier is down.

The brief:

- Shoppers and staff come in through one load balancer, and pictures come from a content network.
- Placing an order has to feel instant, so labels and receipts happen afterwards.
- Card details never touch the shop's own servers.
- Everything has an owner, including the parts run by other companies.

## Stage 1, the request path

Start with arrows and kinds. This much takes a minute to write, and it's already enough to argue about.

```{.mermarch}
direction down
shopper = person "Shopper"
lb = gateway "Load balancer"
web = app "Storefront"
api = service "Shop API"
orders = database "Orders"
shopper -> lb -> web -> api
api -[writes]-> orders
```

`-[writes]->` rather than a plain arrow makes the last line a data line. That matters later, because a trace and a list of who's affected follow data lines only.

## Stage 2, tiers and a queue

Groups give the drawing its tiers. The queue is the design decision here: the API writes a job and answers the shopper, and a worker does the slow part.

```{.mermarch .wide}
direction right
shopper = person "Shopper"

shop = group "Application tier" {
  web = app "Storefront"
  api = service "Shop API"
  web -> api
}
later = group "Background work" {
  jobs = queue "Order jobs" "Retried 5 times"
  worker = job "Order worker"
  jobs -[data]-> worker
}
store = group "Data tier" {
  orders = database "Orders"
}

shopper -> shop.web
shop.api -[writes]-> store.orders
shop.api -[writes]-> later.jobs "Order placed"
later.worker -[writes]-> store.orders
```

The worker sits in its own group rather than in the application tier. That's true to how it's run, since it scales on its own, and it also keeps the drawing free of lines that double back.

## Stage 3, the whole shop

The finished file adds the edge, staff, the cache, pictures and three outside companies. It sets owners on the groups, and everything inside a group takes its owner unless it names another. The trace and the views at the end draw nothing by themselves. They're there to be picked with `--view`.

```{.mermarch .source file="web-shop.mermarch"}
title "Fernway Plants online shop"
direction down
min_text 5

shopper = person "Shopper" "Phone or laptop"
staff = person "Shop staff" "Stock and refunds"

edge = group "Edge" {
  owner "Platform"
  cdn = gateway "Content network" "Pages and pictures"
  lb = gateway "Load balancer" "TLS ends here" { public yes }
}

shop = group "Application tier" {
  owner "Shop team"
  web = app "Storefront" "3 instances"
  admin = app "Back office" "1 instance"
  api = service "Shop API" "4 instances" { availability "99.9%" }
}

later = group "Background work" {
  owner "Shop team"
  jobs = queue "Order jobs" "Retried 5 times"
  worker = job "Order worker" "2 instances"
}

store = group "Data tier" {
  owner "Platform"
  cache = database "Session cache" "Baskets" { retention 2h }
  orders = database "Orders" "Primary and standby" { backup "Nightly, kept 35 days" }
  pictures = storage "Pictures" "Plant photos"
}

outside = group "Other companies" {
  pay = system "Payments provider" "Holds card details" { owner "Shop team" }
  post = system "Parcel carrier" "Labels, tracking" { owner "Warehouse" }
  mail = system "Email service" "Receipts" { owner "Shop team" }
}

shopper -> edge.cdn "Opens the shop"
staff -> edge.lb "Signs in"
edge.cdn -> edge.lb
edge.lb -> shop.web
edge.lb -> shop.admin
shop.web -> shop.api
shop.admin -> shop.api
shop.admin -[writes]-> store.pictures
shop.api -[writes]-> store.cache
shop.api -[writes]-> store.orders
shop.api -> outside.pay "Takes payment"
shop.api -[writes]-> later.jobs "Order placed"
later.jobs -[data]-> later.worker
later.worker -[writes]-> store.orders
later.worker -> outside.post
later.worker -> outside.mail

trace buy "From basket to parcel" {
  shop.web -> shop.api "Sends the basket" -> outside.pay "Takes payment"
  shop.api -> later.jobs "Order placed" -> later.worker "Picked up in seconds" -> outside.post "Books a parcel"
}

view tiers "The tiers" { depth 1; direction right }
view order "One order, step by step" { only shop, later, outside; follow buy; direction right }
view stores "Who writes to what" { only shop, later, store; lines data; direction right }
view grid "Everything that connects" { as matrix }
```

```{.mermarch .drawing caption="The whole shop. Select the drawing to see it at full size."}
include "web-shop.mermarch"
```

`min_text 5` allows titles to print a little smaller than the usual 6 points on A4. At 20 elements the whole system is a wall chart. For a document, one of the views below reads better.

## Four views of it

### Tiers

`depth 1` closes every group. Lines between closed groups merge, so this is the picture for the first page of a design document.

```{.mermarch .drawing view=tiers caption="mermarch render web-shop.mermarch --view tiers"}
include "web-shop.mermarch"
```

### One order, step by step

`follow buy` numbers the steps of the trace and fades the rest. The trace has two chains, because the API does two things: it takes the payment, then queues the job. Steps 1 to 3 happen while the shopper waits. Steps 4 and 5 don't.

```{.mermarch .drawing view=order caption="The trace called buy, over three of the groups"}
include "web-shop.mermarch"
```

### Who writes to what

`lines data` drops the request lines, then drops whatever had only request lines. The storefront disappears, which is the point: it holds nothing and can be replaced without touching data.

```{.mermarch .drawing view=stores caption="Data lines only"}
include "web-shop.mermarch"
```

### Everything as a grid

A matrix can't tangle. Read along the Order worker row to see the three things it writes to or calls.

```{.mermarch .drawing view=grid caption="Each mark is a connection from the row to the column"}
include "web-shop.mermarch"
```

## Asking the file questions

```{.run}
mermarch check web-shop.mermarch
mermarch trace web-shop.mermarch shop.api down
mermarch impact web-shop.mermarch shop.api
```

`check` prints nothing when all is well. `impact` gives the data that depends on the API, and the teams to warn before changing it. Both commands mark steps as coarse because this file lists no columns, so they can only say which tables are involved. [The lakehouse example](lakehouse.md) shows what columns add.

`explain` lists every line that touches one element, with where each was written:

```{.run}
mermarch explain web-shop.mermarch later.worker
```

A table for the appendix comes from the same file, so it can't disagree with the drawing:

```{.run .result}
mermarch table elements web-shop.mermarch
```

## Change one thing

Someone suggests dropping the cache and keeping baskets in the orders database, to run one thing fewer. Write the idea as an environment in a second file, and leave the design alone:

```{.mermarch .source file="no-cache.mermarch"}
include "web-shop.mermarch"

environment now "As it is" { }
environment merged "Baskets in the orders database" {
  without store.cache
  extend store.orders { detail "Orders and baskets" }
}
```

```{.run}
mermarch diff no-cache.mermarch --env now merged
```

The answer is short enough to paste in a pull request. Nothing is broken in the sense `diff` means, since nothing else relied on the cache by name. Whether the database can take the extra writes is still a question for a person.

A mistake is louder than a change. Misspelling a name while adding a fraud check is an error, so you find out before anyone sees the drawing:

```{.mermarch .fails}
include "web-shop.mermarch"
fraud = service "Fraud check"
shop.apii -> fraud
```

## Variations to try

- Give the parcel carrier `status unconfirmed` until the contract is signed. It gets a question mark, and `mermarch table unconfirmed` lists it.
- Add `volume "2 GB/day"` to the data lines, and their widths follow the numbers.
- Colour the parts that hold up the checkout with `style tag "critical" { look solid; key "Critical" }`.
- Replace `database` with `azure.sql_database`, or with a kind of your own that insists on a backup setting.
- Render to `.html` and double-click the Shop API to see the system from its side.

## See also

- [An event-driven system](events.md) takes the queue further, with retries and dead letters.
- [Microservices](microservices.md) splits the API into a dozen parts.
- [Flow](flow.md) explains how arrows decide where things go.
- [Named traces](traces.md) covers `follow`.
