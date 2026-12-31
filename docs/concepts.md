# Concepts view

What the business deals with and how those things relate, in words anyone in it can check. No systems, tables or columns.

This view answers "do we agree what a customer is, and what an order has to do with one?" It's the drawing to argue over before anyone designs a table. Business readers can correct it, because it reads as sentences.

```mermarch
entity gardener "Gardener" { means "Anyone who has bought a plant" }
entity order "Order" { means "One sale, at the gate or online" }
entity plant "Plant" { means "One thing we grow, whatever the pot size" }

gardener -[places "one to many"]-> order
order -[contains "many to many"]-> plant
```

Follow the arrows: a gardener places many orders, and an order contains many plants. A file that holds only entities is drawn this way without being asked. Once there are elements in it too, say `view concepts`.

## Say how two things relate

An arrow between two entities is a relationship. The verb goes in the arrow, and how many goes after it in quotes.

| Written | Means |
|---|---|
| `a -[places "one to many"]-> b` | Each `a` places many `b`, and each `b` has one `a` |
| `a -[places "many to one"]-> b` | Each `a` places one `b`, and each `b` can have many `a` |
| `a -[places "one to one"]-> b` | One of each |
| `a -[places "many to many"]-> b` | Many of each |
| `a -[places]-> b` | You don't know how many yet |

Read the words from left to right. The first one is about the entity on the left.

A verb of several words needs quotes, or underscores in place of the spaces. `means` in braces adds a sentence for the places where the verb isn't enough. It shows when someone points at the line, and in the [table of relationships](tables.md).

```mermarch
entity grower "Grower" { means "A nursery that raises stock for us" }
entity batch "Batch" { means "Plants that were sown together" }
entity bench "Bench" { means "One numbered spot in a glasshouse" }

grower -["is paid for" "one to many"]-> batch { means "Paid when the batch arrives, not when it sells" }
batch -[sits_on "many to one"]-> bench
```

The line's label says how many at the far end. The mark at the near end says it the other way round, and the legend explains the marks.

A loop or a condition can write relationships like anything else, and it makes no difference whether an entity is defined above or below the arrow that names it.

## Kinds of a thing

Some customers are wholesale customers. A colon says that one entity is a kind of another.

```mermarch
entity customer "Customer" { means "Anyone who has bought"; key customer_id; owner "Sales" }
entity trade : customer "Trade customer" { means "Buys on account, at trade prices" }
entity council : trade "Council" { means "Buys for parks and streets" }
```

A kind gets its parent's `owner`, `domain` and `key`, unless it has its own. It doesn't get the parent's meaning, because the difference is what you're there to write down.

Keep this for real differences in how the business treats something. A customer's state or size is a column, not a kind.

## Group by part of the business

`domain` puts an entity in a box with the others in that domain.

```mermarch
entity gardener "Gardener" { means "Anyone who has bought a plant"; domain "Shop" }
entity order "Order" { means "One sale"; domain "Shop" }
entity plant "Plant" { means "One thing we grow"; domain "Glasshouse" }
entity batch "Batch" { means "Plants sown together"; domain "Glasshouse" }

gardener -[places "one to many"]-> order
order -[contains "many to many"]-> plant
batch -["is made up of" "many to one"]-> plant
```

A line between two boxes is where two teams need the same definition. Those are the ones to settle first. `depth 1` closes the boxes and keeps only the lines between them.

`style entity` changes every card. Styles that pick a domain or an owner work here too:

```mermarch
style entity { shape round }
style domain "Glasshouse" { fill "#EAF5EA"; border "#5C8A5C" }
entity gardener "Gardener" { means "Anyone who has bought a plant"; domain "Shop" }
entity plant "Plant" { means "One thing we grow"; domain "Glasshouse" }
gardener -[buys "many to many"]-> plant
```

## A thing related to itself

A line can't loop back to its own card, so the card says it in words.

```mermarch
entity plant "Plant" { means "One thing we grow" }
entity bed "Bed" { means "A place plants are put" }
plant -["grows well beside" "many to many"]-> plant
plant -["is put in" "many to one"]-> bed
```

## From ideas to tables

The same entities carry on into the data. Point a column at one, and the [entities view](entities.md) shows which tables hold it. That gives three drawings of one file:

1. **Concepts.** What the business deals with. For people who know the business and don't read schemas.
2. **[Entities](entities.md).** The tables that hold those things, and their keys. For people who write queries.
3. **[Flow](flow.md) or [lineage](lineage.md).** Which systems the data comes from and goes to.

```{.mermarch .wide file="nursery.mermarch"}
title "What the nursery deals with"
view concepts

entity gardener "Gardener" { means "Anyone who has bought a plant"; key gardener_id; owner "Shop"; domain "Shop" }
entity trade : gardener "Trade buyer" { means "Buys on account" }
entity order "Order" { means "One sale, at the gate or online"; key order_id; owner "Shop"; domain "Shop" }
entity plant "Plant" { means "One thing we grow, whatever the pot size"; key plant_id; owner "Growing"; domain "Glasshouse" }
entity batch "Batch" { means "Plants that were sown together"; key batch_id; owner "Growing"; domain "Glasshouse" }

gardener -[places "one to many"]-> order
order -[contains "many to many"]-> plant
plant -["is grown in" "one to many"]-> batch

till = source "Till and web shop"
shop = group "Shop data" {
  owner "Data team"
  orders = dataset "Orders" "One row per order" {
    order_id: string key
    gardener_id: string -> gardener { null "paid cash at the gate" }
    placed: timestamp
  }
  lines = dataset "Order lines" "One row per plant on an order" {
    grain order, plant
    order_id: string -> order
    plant_id: string -> plant
    quantity: int
  }
}
sowings = dataset "Sowings" "One row per batch" {
  owner "Data team"
  batch_id: string key
  plant_id: string -> plant
  sown: date
}
till -[data]-> shop.orders
till -[data]-> shop.lines
```

The same file with `view entities`:

```{.mermarch .wide}
include "nursery.mermarch"
view entities
```

And as a flow:

```mermarch
include "nursery.mermarch"
view flow
```

### Where the ideas and the tables disagree

`mermarch check` compares the two, once at least one table holds an entity.

**An idea that no table holds.** Either nobody has built it, or a column doesn't say what it identifies. `refund` has that trouble here, so there's a warning:

```{.mermarch .fails}
view concepts
entity order "Order" { means "One sale"; key order_id }
entity refund "Refund" { means "Money given back"; key refund_id }
order -[has "one to many"]-> refund
orders = dataset "Orders" { order_id: string key }
```

A kind counts as held when its parent is, because trade buyers sit in the same table as the rest.

**"Many" where a table has room for one.** Each row below is one order with one gardener, so an order can't be shared, and there's a warning:

```{.mermarch .fails}
view concepts
entity gardener "Gardener" { means "Anyone who has bought"; key gardener_id }
entity order "Order" { means "One sale"; key order_id }
gardener -[shares "many to many"]-> order
orders = dataset "Orders" { order_id: string key; gardener_id: string -> gardener }
```

One of the two is wrong, and only the business knows which. It stays quiet when it can't be sure: when nothing says how many, when two columns point at the same entity, or when another relationship between the same two would explain the column.

A table whose columns stand for no entity isn't a problem by itself, because raw data often starts that way. To hold some tables to it, write a [rule](rules.md). `extras` fails this one:

```{.mermarch .fails}
view concepts
entity order "Order" { means "One sale"; key order_id }
orders = dataset "Orders" { tone gold; order_id: string key }
extras = dataset "Extras" { tone gold; code: string }
rule known "Gold tables are about something" {
  for d in every dataset where d.tone == gold
  needs d.entities
  says "{d} holds nothing the business has named"
}
```

## Some of the ideas

`only` takes elements, and keeps the entities that they hold. So "which of these ideas are in the sowings table?" is one line:

```mermarch
include "nursery.mermarch"
only sowings
```

## Get it as a table

For a document, the relationships as Markdown:

```{.run .result}
mermarch table relationships nursery.mermarch
```

`mermarch table entities` lists the entities, with the tables that hold each one.

## Settings

| Setting | Where | What it does |
|---|---|---|
| `view concepts` | Top. In a named view, `as concepts` | Draws this view |
| `entity name "Label" { means, key, owner, domain }` | Top | Defines an entity |
| `entity name : parent "Label" { }` | Top | Defines a kind of another entity |
| `a -[verb "one to many"]-> b { means "..." }` | Top | Says how two entities relate |
| `a -> b "verb"` | Top | The same, when you don't say how many |
| `depth 1` | Top, or in a view | Closes the domains |
| `only` | Top, or in a view | The entities that some elements hold |
| `direction` | Top, or in a view | `right` or `down` |
| `labels numbered` | Top, or in a view | Moves the verbs to a key |

`lines`, `show`, `trace`, `why`, `follow`, `focus` and `layout` do nothing here.

## What goes wrong

An entity joined to a system. Point a column at the entity instead, because an arrow can't mean both and gives an error:

```{.mermarch .fails}
entity order "Order" { means "One sale" }
till = app "Till"
till -> order
```

An arrow without a verb. It draws, and `mermarch check` warns:

```{.mermarch .fails}
entity gardener "Gardener" { means "Anyone who has bought" }
entity order "Order" { means "One sale" }
gardener -> order
```

An arrow both ways. That's an error, so pick the way that makes a sentence:

```{.mermarch .fails}
entity gardener "Gardener" { means "Anyone who has bought" }
entity order "Order" { means "One sale" }
gardener <-> order
```

**An element and an entity with the same name.** When both ends of an arrow are elements as well as entities, `->` and relations such as `-[writes]->` join the elements. Any other verb, or saying how many, joins the entities. Calling the table `orders` and the entity `order` avoids the question.

Too many cards. Past about 25, make a named view for each domain, or close them with `depth 1`.

## When to use another view

- Which tables hold these things, and how do they join? [Entities](entities.md).
- What does a number mean? [Meaning](meaning.md).
- Which systems look after each part of the business? [Map](map.md).

## See also

- [Terms](terms.md), for the words behind the numbers
- [Rules](rules.md#entities), to make every entity have an owner
- [Problems](problems.md), for the exact messages
- [Views](views.md), to compare all ten
