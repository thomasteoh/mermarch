# Terms and metrics

Say what a business word means once, point columns and metrics at it, and Mermarch finds the places that don't agree.

```mermarch
show columns, formulas
term net_sales "Net sales" { means "Sales less refunds, without GST"; owner "Finance" }

sales = dataset "Sales" {
  sale_id: string key
  amount: decimal(18, 2) { unit AUD; means net_sales }
}
net = metric "Net sales" { formula "sum(amount)"; means net_sales; unit AUD }
sales -[data]-> net
```

Two reports with two figures for one word is the most common argument about data. Writing the meaning beside the design lets a check find the clash before a meeting does.

## Terms

A `term` is an agreed word. It goes at the top level and isn't drawn in the usual view.

```{.mermarch .part}
term net_sales "Net sales" {
  means "Sales less refunds, without GST"
  owner "Finance"
  also "revenue", "turnover"
}
```

| Setting | What it says |
|---|---|
| `means` | The definition, in a sentence |
| `owner` | Who settles arguments about it |
| `also` | Other words for the same thing. One or more, with commas |

On the [interactive page](interactive.md#look-into-a-column), a column that points at a term opens to show the term's definition and owner.

`means` on a column or a metric points at a term by its short name. A term that isn't defined is an error. One with no owner or no definition is a warning, because an unowned definition drifts. This file has an error and both warnings:

```{.mermarch .fails}
term net_sales "Net sales"
sales = dataset "Sales" { amount: int { means net_sale } }
```

## Entities

An `entity` is a thing the business keeps track of: a customer, a store, a loaf. `->` after a column's type says the column identifies one.

```mermarch
view entities
entity store "Store" { means "A shop with its own till"; key store_id; owner "Property" }
entity buyer "Buyer" { means "Someone who has bought once"; key buyer_id; owner "Marketing" }

stores = dataset "Stores" {
  store_id: string key -> store
  suburb: string
}
sales = dataset "Sales" {
  sale_id: string key
  store_id: string -> store
  buyer_id: string -> buyer
  amount: decimal(18, 2) { unit AUD }
}
stores -[data]-> sales
```

An entity takes `means`, `owner`, `domain` and `key`, which names the columns that identify it. `buyer -[visits "many to many"]-> store` says how two of them relate, and the [concepts view](concepts.md) draws that for people who don't read tables. A [grain](data.md#keys-and-grain) can name an entity too. The [entities view](entities.md) explains the marks on the lines.

## Metrics

A `metric` is a number people quote. `formula` says how it's worked out, `means` says which term it is, and `unit` says what it's in. This model is used for the rest of the page.

```{.mermarch .wide file="metrics.mermarch"}
title "Bakery sales, and what they mean"
show columns, formulas
type money: decimal(18, 2) { unit AUD }
term net_sales "Net sales" { means "Sales less refunds, without GST"; owner "Finance"; also "revenue" }
term visits "Visits" { means "Sales made at a till, of any size"; owner "Shops" }
term basket "Average basket" { means "Net sales for each visit"; owner "Shops" }
term flour "Flour on hand" { means "Kilos of flour in stock at close"; owner "Bakery" }

sales = dataset "Sales" {
  grain sale_id
  sale_id: string key
  amount: money { means net_sales }
  refund: money { null "no refund" }
}
stock = dataset "Stock at close" {
  grain store_id, day
  store_id: string key
  day: date key
  flour_kg: int { unit kg; balance yes; means flour }
}
net = metric "Net sales" { formula "sum(amount) - sum(refund)"; means net_sales; unit AUD }
visits = metric "Visits" { formula "count(distinct sale_id)"; means visits }
basket = metric "Average basket" { formula "net / visits"; means basket; unit AUD }
flour = metric "Average flour on hand" { formula "avg(flour_kg)"; means flour; unit kg }
sales -[data]-> net -[data]-> basket
sales -[data]-> visits -[data]-> basket
stock -[data]-> flour
```

A formula is text. Mermarch reads it to find names and units and never runs it, so write it in whatever SQL your platform uses. The rules for names:

- A name is a column of something that feeds the metric, or another metric that does. Draw a line from it.
- When two datasets have a column of the same name, write which: `sum(sales.amount)`. If the datasets share a name too, write more of the path, as in `sum(raw.sales.amount)`. The real name in `meta` works as well. `check` warns when a name could be either.
- A name with a space goes in quotes, backticks or square brackets, as your platform has it.
- A column can be called `day`, `order` or `hour`. It's read as the column unless SQL needs the word there, as in `order by`.
- A metric's formula also gives it [lineage](lineage.md). `mermarch trace` goes from the metric to the columns it names, and no others.

```{.run}
mermarch trace metrics.mermarch net up
```

`show formulas` puts formulas on the cards. Leave it out for a drawing that only needs to say which metrics exist.

The [meaning view](meaning.md) draws terms with what holds and measures them.

```{.mermarch .wide caption="The same file, as view meaning"}
include "metrics.mermarch"
view meaning
```

## What gets checked

These run with `mermarch check`. Drawing the file doesn't run them, so a half-finished model still draws.

### Two formulas for one term

Two metrics that share a term but work it out differently are an error:

```{.mermarch .fails}
term net_sales "Net sales" { means "Sales less refunds, without GST"; owner "Finance" }
sales = dataset "Sales" { amount: int; refund: int }
shop = metric "Shop dashboard, net sales" { formula "sum(amount)"; means net_sales }
books = metric "Finance pack, net sales" { formula "sum(amount) - sum(refund)"; means net_sales }
sales -[data]-> shop
sales -[data]-> books
```

Spacing, capitals and a table name in front don't count as a difference: `SUM( sales.amount )` and `sum(amount)` are one formula. Anything else does, even when the answer is the same, so `a + b` and `b + a` clash. Pick one way to write it.

If both are right, they're two terms. Give the second one its own name.

### Units that don't mix

Adding one unit to another is an error:

```{.mermarch .fails}
sales = dataset "Sales" { amount: int { unit AUD }; tips_nz: int { unit NZD } }
total = metric "Total taken" { formula "sum(amount) + sum(tips_nz)"; unit AUD }
sales -[data]-> total
```

So is a metric that says it's in one unit while its formula gives another. This error names both:

```{.mermarch .fails}
stock = dataset "Stock" { flour_kg: int { unit kg } }
flour = metric "Flour used" { formula "sum(flour_kg)"; unit AUD }
stock -[data]-> flour
```

### Adding up a balance

Stock at close on Monday and stock at close on Tuesday are mostly the same flour. Adding them is wrong, and it looks right. `balance yes` on the column makes it an error:

```{.mermarch .fails}
stock = dataset "Stock at close" { day: date; flour_kg: int { unit kg; balance yes } }
flour = metric "Flour on hand" { formula "sum(flour_kg)"; unit kg }
stock -[data]-> flour
```

`avg`, `min` and `max` are fine. To add across stores on one day, write a filter or say it some other way that makes the day plain. Mermarch doesn't judge a formula it can't follow.

### A name that nothing has

A formula that uses a name nothing has gets a warning:

```{.mermarch .fails}
sales = dataset "Sales" { amount: int }
total = metric "Total taken" { formula "sum(amout)" }
sales -[data]-> total
```

This is a warning, and only when everything that feeds the metric lists its columns. A whole query that starts with `select` isn't checked.

### A metric with no term

Once a file has terms, a metric without one is a warning:

```{.mermarch .fails}
term net_sales "Net sales" { means "Sales less refunds, without GST"; owner "Finance" }
sales = dataset "Sales" { amount: int { means net_sales } }
total = metric "Total taken" { formula "sum(amount)" }
sales -[data]-> total
```

### What it can't follow

Units and balances are checked for formulas made of `+ - * /`, brackets, `sum`, `avg`, `min`, `max`, `count` and `distinct`. A filter, a `case`, a window or any other function, and those checks stop. After a `*` or a `/`, the unit is unknown, because dollars over kilos is a unit of its own. Nothing is reported when it's unknown.

Names and clashing formulas are still checked in all of them.

A metric can point at a term whose words describe something else entirely. Only a person can see that, which is why a term has an owner.

## A glossary

The glossary lists every term, where it's held and which metrics mean it. The table of metrics goes the other way, from each number to its term.

```{.run .result}
mermarch table glossary metrics.mermarch
```

```{.run .result}
mermarch table metrics metrics.mermarch
```

`mermarch table entities` does the same for entities. [Tables](tables.md) shows how to put them in a document, so the glossary in your handbook is always the one in the design.

## See also

- [Datasets and columns](data.md): units, balances and the rest of a column.
- [Meaning view](meaning.md) and [entities view](entities.md): these facts as drawings.
- [Rules and controls](rules.md): make rules of your own, such as "every gold column has a term".
