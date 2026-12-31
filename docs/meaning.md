# Meaning view

Business terms with the metrics and tables that use them, so a word shared by two reports is seen to share a definition.

Two reports both say "sales" and give different numbers. This view answers "do they mean the same thing?" Terms are on the right, and everything that claims to mean one points at it.

```mermarch
view meaning
term sales "Sales" { means "What customers paid, less refunds"; owner "Finance" }
till = report "Till report" { means sales }
online = report "Web shop report" { means sales }
stock = report "Stock report"
```

The stock report isn't there, because it doesn't claim to mean anything yet.

## How it decides what to draw

- **A rounded card for each term**, with its definition on it.
- **A card for each element that says `means`**, or has a column that does. The formula shows if there is one, and so do the columns that carry a meaning. Other columns are left out.
- **A line from the user to the term.** Connections between elements don't show here.
- It runs left to right unless you set `direction down`. Terms nobody uses are drawn alone, which is worth noticing: a definition without a number is a wish.

## Metrics

A `metric` has a formula, and `means` ties it to a term. That's enough for Mermarch to compare two metrics that claim the same meaning.

```mermarch
view meaning
term sales "Sales" { means "What customers paid, less refunds"; owner "Finance" }
term visits "Visits" { means "Times a till opened a new sale"; owner "Shops" }

facts = dataset "Till sales" {
  sale_id: string key
  paid: decimal(9, 2) { unit AUD }
  refunded: decimal(9, 2) { unit AUD }
}
total = metric "Sales" { formula "sum(paid) - sum(refunded)"; means sales; unit AUD }
count = metric "Visits" { formula "count(distinct sale_id)"; means visits }
facts -[data]-> total
facts -[data]-> count
```

### Two formulas for one word

This is the argument the view exists to settle. Both metrics say they're sales, and one forgets the refunds, which is an error:

```{.mermarch .fails}
view meaning
term sales "Sales" { means "What customers paid, less refunds"; owner "Finance" }
facts = dataset "Till sales" {
  sale_id: string key
  paid: decimal(9, 2) { unit AUD }
  refunded: decimal(9, 2) { unit AUD }
}
finance = metric "Sales, finance" { formula "sum(paid) - sum(refunded)"; means sales; unit AUD }
shops = metric "Sales, shops" { formula "sum(paid)"; means sales; unit AUD }
facts -[data]-> finance
facts -[data]-> shops
```

There are two ways to fix it, and picking one is a conversation and not an edit. Either one formula is wrong, or there are two ideas and each needs its own term. Here the shops wanted takings before refunds, so it gets a name:

```mermarch
view meaning
term sales "Sales" { means "What customers paid, less refunds"; owner "Finance" }
term takings "Takings" { means "What went through the till, before refunds"; owner "Shops" }
facts = dataset "Till sales" {
  sale_id: string key
  paid: decimal(9, 2) { unit AUD }
  refunded: decimal(9, 2) { unit AUD }
}
finance = metric "Sales" { formula "sum(paid) - sum(refunded)"; means sales; unit AUD }
shops = metric "Takings" { formula "sum(paid)"; means takings; unit AUD }
facts -[data]-> finance
facts -[data]-> shops
```

## Columns

A column can carry a meaning as well. It's the right place when the number is stored and not worked out.

```mermarch
view meaning
term sales "Sales" { means "What customers paid, less refunds"; owner "Finance" }
term shift "Shift" { means "One person's hours in one day"; owner "Shops" }
daily = dataset "Daily sales" {
  shop: string key
  day: date key
  net: decimal(12, 2) { unit AUD; means sales }
  weather: string
}
rosters = dataset "Rosters" { shift_id: string key { means shift }; hours: decimal(4, 1) }
```

Only the columns with a meaning are listed, so `weather` and `hours` stay out.

## A realistic one: a bakery chain's numbers

Four terms, five metrics and a stored table. Read a term and count the lines into it. More than one is a promise that those numbers agree.

```{.mermarch file="numbers.mermarch"}
title "What the numbers mean"
view meaning

term sales "Sales" { means "What customers paid, less refunds, before GST"; owner "Finance"; also "revenue" }
term visits "Visits" { means "Times a till opened a new sale"; owner "Shops" }
term basket "Average basket" { means "Sales for each visit"; owner "Shops" }
term waste "Waste" { means "Cost of food baked and not sold"; owner "Kitchens" }

facts = dataset "Till sales" "One row per sale" {
  sale_id: string key
  paid: decimal(9, 2) { unit AUD }
  refunded: decimal(9, 2) { unit AUD }
}
bins = dataset "Thrown out" "One row per tray" {
  tray_id: string key
  cost: decimal(9, 2) { unit AUD }
}
finance = group "Finance" {
  owner "Finance"
  sales = metric "Sales" { formula "sum(paid) - sum(refunded)"; means sales; unit AUD }
  daily = dataset "Daily sales" { day: date key; net: decimal(12, 2) { unit AUD; means sales } }
}
shops = group "Shops" {
  owner "Shops"
  sales = metric "Shop sales" { formula "sum(paid) - sum(refunded)"; means sales; unit AUD }
  visits = metric "Visits" { formula "count(distinct sale_id)"; means visits }
  basket = metric "Average basket" { formula "sales / visits"; means basket; unit AUD }
}
kitchen = metric "Waste" { formula "sum(cost)"; means waste; unit AUD }

facts -[data]-> finance.sales
facts -[data]-> finance.daily
facts -[data]-> shops.sales
facts -[data]-> shops.visits
shops.sales -[data]-> shops.basket
shops.visits -[data]-> shops.basket
bins -[data]-> kitchen
```

### One team's words

`only` keeps the elements you name and the terms they use.

```mermarch
include "numbers.mermarch"
only shops
```

### Draft definitions

A style shows which numbers are still being argued about. The key explains it.

```mermarch
include "numbers.mermarch"
only finance, kitchen
style draft { fill "#FFF1CC"; border "#C08A00"; texture hatch; key "Definition not agreed yet" }
extend kitchen { style draft }
```

### The same thing as words

For a document, the glossary is the same content as a table:

```{.run .result}
mermarch table glossary numbers.mermarch
```

## Read a meaning drawing

| Mark | Meaning |
|---|---|
| Rounded card on the right | A term and its definition |
| Square card on the left | A metric, report or table that uses it |
| Monospaced line on a card | The formula |
| A row on a card | A column that has a meaning |
| Two or more lines into a term | Several numbers that should agree |
| A term with no lines | Nobody measures it yet |

## Settings

| Setting | Where | What it does |
|---|---|---|
| `view meaning` | Top. In a named view, `as meaning` | Draws this view |
| `term name "Label" { means, owner, also }` | Top | Defines a term, who owns it and other words for it |
| `means name` | Element, or in a column's block | Says what it stands for |
| `formula "..."` | A metric | How it's worked out |
| `only` | Top, or in a view | Some users and their terms |
| `direction` | Top, or in a view | `right` or `down` |

`show columns, formulas` is always on. `lines`, `follow` and `layout` do nothing.

## What goes wrong

A file with no terms has nothing to draw here, so there's a warning:

```{.mermarch .fails}
view meaning
total = metric "Sales" { formula "sum(paid)" }
```

A term that isn't defined is an error, and nearly always a typing mistake:

```{.mermarch .fails}
view meaning
term sales "Sales" { means "What customers paid, less refunds"; owner "Finance" }
till = report "Till report" { means sale }
```

A term with no owner or definition gets a warning, and so does a metric that means nothing in a file that has terms:

```{.mermarch .fails}
view meaning
term sales "Sales"
till = report "Till report" { means sales }
total = metric "Total" { formula "sum(paid)" }
```

`mermarch check` compares formulas by what they say, after tidying case, spaces and names. It can't tell that `sum(a - b)` equals `sum(a) - sum(b)`, so write shared metrics the same way.

A big glossary gets long before it gets wide. Draw one team or one report at a time with `only`, and keep the full list in a table.

## When to use another view

- How is the number put together, step by step? [Lineage](lineage.md), or a [flow](flow.md) with `show formulas`.
- What does the business deal with, and how do those things relate? [Concepts](concepts.md).
- What is one row of this table? [Entities](entities.md).

## See also

- [Terms](terms.md), for terms, metrics and formulas in full
- [Tables](tables.md), for the glossary and metrics as Markdown
- [Views](views.md), to compare all ten
