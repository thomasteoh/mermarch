# Tutorial: a bakery chain

Build one design step by step, from three arrows to a checked model with data, a loop over shops, styles, views, a rule and a figure in a document.

You'll describe the ordering system of an invented bakery chain. It has a few shops, a central kitchen and a head office that wants to know what sold. Each step adds one idea and redraws. Allow about half an hour if you type it in, and [install Mermarch](start.md) first, or paste each step into the [playground](../play/index.html).

## Step 1: three arrows

Start with what you'd say aloud. A till sends orders to the order service, which tells the kitchen what to bake and head office what sold.

```mermarch
direction right
till -> orders
orders -> kitchen "what to bake"
orders -> report "what sold"
```

That's a whole file. You didn't declare anything, because a name in an arrow becomes a box. Don't reach for more than this while people are still arguing about what the boxes are.

## Step 2: say what things are

Now the boxes are settled, give each one a kind and a proper name. Save this as `bakery.mermarch`.

```{.mermarch file="bakery.mermarch"}
title "Bakery orders"
direction right

customer = person "Customer"
till = app "Till" "One in each shop"
api = service "Order service"
db = database "Orders"
bake = app "Bake list" "On the kitchen screens"
sales = report "Sales report" "Head office, 7am"

customer -> till -> api
api -[writes]-> db
db -[data]-> bake "Every evening"
db -[data]-> sales "Overnight"
```

Three things changed. The kind after `=` gives each card an icon. The second piece of text adds a line of detail. And `-[writes]->` and `-[data]->` say that data moves along those lines, so they're drawn differently from a request and get a legend.

Splitting "orders" into a service and a database is worth doing early. Data comes from the database, and later steps follow it.

## Step 3: group what belongs together

A container holds elements. It also gives them something to inherit: set `owner` once on the group, and everything inside has that owner.

```{.mermarch file="bakery.mermarch"}
title "Bakery orders"
direction right

customer = person "Customer"
shops = group "Shops" {
  owner "Shop managers"
  till = app "Till" "One in each shop"
}
office = group "Order platform" {
  owner "Platform team"
  api = service "Order service"
  db = database "Orders"
  api -[writes]-> db
}
bake = app "Bake list" "On the kitchen screens" { owner "Head baker" }
sales = report "Sales report" "Head office, 7am" { owner "Finance" }

customer -> shops.till -> office.api
office.db -[data]-> bake "Every evening"
office.db -[data]-> sales "Overnight"
```

From outside a group you use the path, such as `office.db`. Inside it, plain `db` is enough. Owners aren't drawn, but they're in the model, and you can ask:

```{.run}
mermarch impact bakery.mermarch office.db
```

That's the list of people to talk to before you change the orders database.

## Step 4: describe the data

A box called "Orders" doesn't say what's in it. Replace the database with the tables that matter, and give them columns. This step needs a second file, because a model is easier to read when each file has one subject. Call it `data.mermarch`.

```{.mermarch .part file="data.mermarch"}
class pii "Personal data" { owner "Privacy lead" }
type money: decimal(18, 2) { unit AUD }

data = group "Order data" {
  owner "Platform team"
  orders = dataset "Orders" "One row per order" {
    order_id: string key
    shop: string
    email: string { class pii }
    total: money
  }
  daily = dataset "Daily sales" "One row per shop and day" {
    tone gold
    shop: string { from orders.shop }
    customer: string { from orders.email }
    takings: money { from orders.total; how "sum" }
  }
  orders -[data]-> daily "Overnight"
}
```

`class pii` marks the column that holds a loyalty member's email address. `type money` saves repeating the size and the currency. `from` says which column each one comes from. Now include that file from `bakery.mermarch`, and show the columns.

```{.mermarch .wide file="bakery.mermarch"}
title "Bakery orders"
direction right
show columns
include "data.mermarch"

customer = person "Customer"
till = app "Till" "One in each shop" { owner "Shop managers" }
api = service "Order service" { owner "Platform team" }
bake = app "Bake list" "On the kitchen screens" { owner "Head baker" }
sales = report "Sales report" "Head office, 7am" { owner "Finance" }

customer -> till -> api
api -[writes]-> data.orders
data.orders -[data]-> bake "Every evening"
data.daily -[serves]-> sales
```

Look at `customer` in Daily sales. It's marked as personal data, and nobody wrote that. It came down the `from` line, because an email address is still an email address after you copy it. Ask how it got there:

```{.run}
mermarch trace bakery.mermarch data.daily.customer up
```

You'll deal with that in step 8. [Data](data.md) and [lineage](lineage.md) cover columns properly.

## Step 5: loop over the shops

There isn't one till. There are three shops now, and more next year. Keep the list in one place and let a loop make the rest. This goes in `shops.mermarch`.

```{.mermarch file="shops.mermarch"}
let stores = [
  { id: "north", name: "North Street", oven: yes },
  { id: "river", name: "Riverside", oven: no },
  { id: "station", name: "Station", oven: no },
]
let many = count(stores)

shops = group "Shops, {many} of them" {
  owner "Shop managers"
  layout grid 1
  for s in stores {
    till[s.id] = app "Till, {s.name}"
    if s.oven {
      oven[s.id] = system "Oven, {s.name}" "Bakes its own bread"
    }
  }
}
```

A `let` line names a value, and `{many}` or `{s.name}` in text puts one in. Braces hold a name and not a sum, which is why the count has a line of its own.

Each till is named by its key, so `shops.till[river]` stays the same till when you add a shop above it. The `if` gives an oven only to the shop that has one. To open a shop, add a line to the list.

Lines from outside can go to the group as a whole. One line from Shops says "every till does this", which is easier to read than three. Take out `direction right` too. The drawing is now longer than a page is wide, and without a direction Mermarch picks the one that prints larger.

```{.mermarch file="bakery.mermarch"}
title "Bakery orders"
include "shops.mermarch"
include "data.mermarch"

customer = person "Customer"
api = service "Order service" { owner "Platform team" }
bake = app "Bake list" "On the kitchen screens" { owner "Head baker" }
sales = report "Sales report" "Head office, 7am" { owner "Finance" }

customer -> shops -> api
api -[writes]-> data.orders
data.orders -[data]-> bake "Every evening"
data.daily -[serves]-> sales
```

`show columns` is gone from the file. The columns are still in the model, and step 7 brings them back where they help. [Values and loops](values.md) has the rest.

## Step 6: make the important part stand out

If the order service stops, no shop can sell. Tag it, then style the tag. A style that names a tag keeps working when you tag something else, and `key` explains it in the legend.

```{.mermarch .part file="look.mermarch"}
style tag "critical" { look solid; accent "#8A3B12"; key "Stops all shops" }
style dataset { shape cylinder }
```

```{.mermarch file="bakery.mermarch"}
title "Bakery orders"
include "shops.mermarch"
include "data.mermarch"
include "look.mermarch"

customer = person "Customer"
api = service "Order service" { owner "Platform team"; tag "critical" }
bake = app "Bake list" "On the kitchen screens" { owner "Head baker" }
sales = report "Sales report" "Head office, 7am" { owner "Finance" }

customer -> shops -> api
api -[writes]-> data.orders
data.orders -[data]-> bake "Every evening"
data.daily -[serves]-> sales
```

Resist styling one card at a time. If you can't say what a colour means in a few words, a reader won't guess. See [styles](styles.md) for every look and shape.

## Step 7: name the views people need

One drawing can't suit a baker and an accountant. Keep one model and name a few ways to look at it. Add these to `views.mermarch`:

```{.mermarch .part file="views.mermarch"}
view money "Where the sales report comes from" {
  trace sales up
  show columns
}
view overview "The system on one slide" {
  depth 1
}
view who "What each part is" {
  as layers
  min_text 4.5
}
```

`min_text 4.5` accepts a drawing whose titles print at 4.5 points on A4. The usual limit is 6, and `mermarch check` fails below it. The layers view is wide, and people will look at it on a screen.

Include that file as well, then pick a view with `--view`.

```{.mermarch .source file="bakery.mermarch"}
title "Bakery orders"
include "shops.mermarch"
include "data.mermarch"
include "look.mermarch"
include "views.mermarch"

customer = person "Customer"
api = service "Order service" { owner "Platform team"; tag "critical" }
bake = app "Bake list" "On the kitchen screens" { owner "Head baker" }
sales = report "Sales report" "Head office, 7am" { owner "Finance" }

customer -> shops -> api
api -[writes]-> data.orders
data.orders -[data]-> bake "Every evening"
data.daily -[serves]-> sales
```

```{.run}
mermarch render bakery.mermarch --view money -o money.svg
mermarch render bakery.mermarch --view overview -o overview.svg
```

The money view follows the data back from the report and leaves the bake list out:

```{.mermarch .drawing view=money caption="The view called money."}
include "bakery.mermarch"
```

The overview closes every group:

```{.mermarch .drawing view=overview caption="The view called overview."}
include "bakery.mermarch"
```

And the last one sorts everything by what it is. Nothing was drawn by hand, so none of them can disagree with the others.

```{.mermarch .drawing view=who caption="The view called who, in layers."}
include "bakery.mermarch"
```

[Views](views.md) lists all ten.

## Step 8: write a rule, and watch it fail

Finance opens the sales report, and so do a dozen others. Nobody's email address should be in the table behind it. Write that down as a rule in `rules.mermarch`.

```{.mermarch .part file="rules.mermarch"}
rule no_pii_in_gold "No personal data in tables that feed reports" {
  for c in every column where c has pii and c.dataset.tone == gold
  says "{c} holds personal data"
}
rule owned "Everything we run has an owner" {
  for s in every service
  needs s.owner
  says "{s} has no owner"
}
```

Include it as well, and check. There's a mistake waiting in the bakery's design, and it fails the new rule:

```{.mermarch .fails file="bakery.mermarch"}
title "Bakery orders"
include "shops.mermarch"
include "data.mermarch"
include "look.mermarch"
include "views.mermarch"
include "rules.mermarch"

customer = person "Customer"
api = service "Order service" { owner "Platform team"; tag "critical" }
bake = app "Bake list" "On the kitchen screens" { owner "Head baker" }
sales = report "Sales report" "Head office, 7am" { owner "Finance" }

customer -> shops -> api
api -[writes]-> data.orders
data.orders -[data]-> bake "Every evening"
data.daily -[serves]-> sales
```

The rule found the column from step 4, and the message names the line to change. The sentence in `says` is yours, and the tool adds the rule's name after it. Finance only counts repeat customers, so a hash is enough, and `masks pii` says the result is no longer personal data. Change that one line in `data.mermarch`:

```{.mermarch .part file="data.mermarch"}
class pii "Personal data" { owner "Privacy lead" }
type money: decimal(18, 2) { unit AUD }

data = group "Order data" {
  owner "Platform team"
  orders = dataset "Orders" "One row per order" {
    order_id: string key
    shop: string
    email: string { class pii }
    total: money
  }
  daily = dataset "Daily sales" "One row per shop and day" {
    tone gold
    shop: string { from orders.shop }
    customer: string { from orders.email; how "sha256"; masks pii }
    takings: money { from orders.total; how "sum" }
  }
  orders -[data]-> daily "Overnight"
}
```

```{.run}
mermarch check bakery.mermarch
```

Silence, and an exit code of 0. The rule stays in the file, so the next person who adds a column gets the same check. `masks` is your word for it: Mermarch records the claim and can't test the hash. [Rules](rules.md) covers waivers and warnings.

## Step 9: put it in a document

Write the diagram as a block in Markdown. This is `handbook.md`:

````{.markdown file="handbook.md"}
# Ordering

Every shop depends on one order service.

```mermarch {caption="How an order becomes bread and a report."}
include "bakery.mermarch"
```

## The tables behind it

```mermarch {table=columns}
include "bakery.mermarch"
```
````

One command replaces each block with an image or a table:

```{.run}
mermarch md handbook.md -o ordering.md
cat ordering.md
```

With pandoc you can go straight to PDF or Word instead, see [in your documents](documents.md). The figure is drawn from the model each time the document is built, so it can't go out of date on its own.

## Step 10: keep it true

Two habits stop a design going stale.

Check it on every change. `--strict` turns warnings into errors and refuses a box with no kind, so nothing is left to guess:

```{.run}
mermarch check bakery.mermarch --strict
```

And compare versions before you agree to one. Say the table looks like this today:

```{.mermarch .source file="before.mermarch"}
orders = dataset "Orders" {
  order_id: string key
  total: decimal(18, 2) { unit AUD }
}
daily = dataset "Daily sales" { takings: decimal(18, 2) { unit AUD; from orders.total } }
orders -[data]-> daily
```

Someone proposes a smaller type for `total`, to save space:

```{.mermarch .source file="after.mermarch"}
orders = dataset "Orders" {
  order_id: string key
  total: decimal(6, 2) { unit AUD }
}
daily = dataset "Daily sales" { takings: decimal(18, 2) { unit AUD; from orders.total } }
orders -[data]-> daily
```

```{.run status=1}
mermarch diff before.mermarch after.mermarch
```

An exit code of 1 fails the build, so the change gets a conversation before it gets merged. [Checks in CI](ci.md) shows how to set that up.

## What you built

The whole design is one main file and five short ones.

| File | Holds |
|---|---|
| `bakery.mermarch` | The parts and how they connect |
| `shops.mermarch` | The list of shops, and what each has |
| `data.mermarch` | Tables, columns and where they come from |
| `look.mermarch` | What colours and shapes mean |
| `views.mermarch` | The drawings people ask for |
| `rules.mermarch` | What has to stay true |

Here it is as one interactive page. Hover over a card to follow its lines, search, or switch the view.

```{.mermarch .interactive}
include "bakery.mermarch"
```

## See also

- [Views](views.md) shows the other ways to draw this model.
- [Modules](modules.md) turns a shape such as "a shop" into something you can reuse.
- [Environments](environments.md) describes test and production without copying the design.
- [Requirements](requirements.md) records why each part is there.
- [Worked examples](examples.md) has larger systems, each explained.
