# Entities view

Tables and business entities, with one and many worked out from the columns and keys you've already described.

This view answers "how do these tables join, and what is one row of each?" It's the entity relationship diagram that usually lives in a separate tool and goes out of date. Here it comes from the same columns that feed lineage and rules.

```mermarch
view entities
loans = dataset "Loans" {
  loan_id: string key
  member_id: string
  due: date
}
members = dataset "Members" {
  member_id: string key
  name: string
}
```

There's no arrow in that source. Loans has a column with the same name as the key of Members, so each loan belongs to one member, and a member can have many loans.

## How it decides what to draw

**A card for each table.** Any element with columns gets one, wherever it sits in the model. Containers aren't drawn. Datasets without columns are left out, with a warning that counts them.

**A rounded card for each entity.** An `entity` is something the business counts, such as a member or a book, whether or not there's a table for it. Its definition goes on the card.

**A line for each relationship.** They come from two places:

1. A column that points to an entity, written `member_id: string -> member`, or a table that has all of an entity's key columns by name.
2. A table that has the whole key of another table, by name, as in the first example.

Connections you drew with arrows don't appear. They say where data moves, which is a different question.

**The ends come from the keys.** If the shared column is the whole key of this table too, there's one row here for each there. Otherwise there are many.

| End | Name | Means |
|---|---|---|
| Three prongs | Many | Any number of rows |
| A short bar | One | Exactly one |
| A circle | None or one | The column can be empty, because it has `null`, and not `null no` |

The legend names the ones a drawing uses.

## Entities

Give an entity its meaning, its key and an owner. Then point columns at it.

```mermarch
view entities
entity member "Member" { means "Anyone with a library card"; key member_id }
entity title "Title" { means "One book, whatever the number of copies"; key isbn }

loans = dataset "Loans" "One row per loan" {
  grain loan_id
  loan_id: string key
  member_id: string -> member
  isbn: string -> title
  returned: date { null "still out" }
}
```

The arrow in the column does two things. It draws the line, and it tells a reader which idea of "member" this is.

### Optional

A `null` on the column says when it's empty. The line gets a circle, for none or one.

```mermarch
view entities
entity member "Member" { means "Anyone with a library card"; key member_id }
visits = dataset "Visits" "One row per visit" {
  visit_id: string key
  member_id: string -> member { null "didn't scan a card" }
  arrived: timestamp
}
```

### One to one

When the pointing column is the table's own key, one row matches one entity.

```mermarch
view entities
entity member "Member" { means "Anyone with a library card"; key member_id }
cards = dataset "Card details" "One row per member" {
  member_id: string key -> member
  expires: date
}
```

### Two roles

A transfer has two branches. Each column gets its own line, named after the column.

```mermarch
view entities
entity branch "Branch" { means "A building that lends books"; key branch_id }
transfers = dataset "Transfers" "One row per box moved" {
  transfer_id: string key
  from_branch: string -> branch
  to_branch: string -> branch
}
```

### Kinds of an entity

`entity junior : member` makes one entity a kind of another. It gets a line with a hollow arrow, and the parent's key.

```mermarch
view entities
entity member "Member" { means "Anyone with a library card"; key member_id }
entity junior : member "Junior member" { means "Under 16, with a parent's consent" }
consents = dataset "Consents" "One row per junior" {
  consent_id: string key
  child: string -> junior
}
members = dataset "Members" { member_id: string key; name: string }
```

Arrows with a verb between entities belong to the [concepts view](concepts.md), and don't show here.

## Keys and grain

`key` marks key columns. `grain` says what one row is, and wins when both are there. Use `grain` when a row is unique by several columns, or by an entity.

```mermarch
view entities
orders = dataset "Orders" {
  order_id: string key
  placed: timestamp
}
lines = dataset "Order lines" {
  grain order_id, line_no
  order_id: string
  line_no: int
  sku: string
  quantity: int
}
picks = dataset "Picks" {
  pick_id: string key
  order_id: string
  line_no: int
  shelf: string
}
```

Picks joins to order lines and not to orders, because it holds the longer key, and the lines already lead to orders. When two tables could be the home of a key, the one in the same container wins, then the one declared first.

Keys called `id`, `key`, `code`, `name`, `uuid` or `guid` are never matched by name. Every table has an `id`, and joining them all would be nonsense. Call the column `order_id`, or point it to an entity.

## A realistic one: a library

Two entities with no table of their own, five tables, and lines worked out from both rules.

```{.mermarch .wide file="library.mermarch"}
title "Library data"
view entities

entity member "Member" { means "Anyone with a library card"; key member_id; owner "Branches" }
entity title "Title" { means "One book, whatever the number of copies"; key isbn; owner "Collections" }

live = group "Live system" {
  owner "Technology"
  copies = dataset "Copies" "One row per physical book" {
    copy_id: string key
    isbn: string -> title
    branch_id: string
    shelf: string { null "on loan" }
  }
  branches = dataset "Branches" {
    branch_id: string key
    name: string
  }
  loans = dataset "Loans" "One row per loan" {
    loan_id: string key
    copy_id: string
    member_id: string -> member
    due: date
    returned: date { null "still out" }
  }
  fines = dataset "Fines" "One row per late loan" {
    loan_id: string key
    amount: decimal(6, 2) { unit AUD }
  }
  holds = dataset "Holds" "One row per request" {
    hold_id: string key
    member_id: string -> member
    isbn: string -> title
    branch_id: string { null "any branch" }
  }
}
live.loans -[data]-> live.fines
```

Things to read off it: a loan never has two fines, a hold is for a title and not a copy, and a hold might have no branch. The view can't tell you that most loans have no fine at all. A bar at both ends means never more than one, going by the keys.

### Keys only

A wide table is mostly columns nobody joins on. `show keys` leaves the columns marked `key` and those that point to an entity.

```{.mermarch .wide}
include "library.mermarch"
show keys
```

### A few tables

`only` narrows the tables, and entities that none of them use go as well.

```mermarch
include "library.mermarch"
only live.loans, live.copies, live.fines
```

### Marked by class

Styles, tones and `class` work as they do elsewhere. Here the tables that hold personal data stand out, in the drawing a privacy reviewer asks for first.

```{.mermarch .wide}
include "library.mermarch"
show keys
style personal { fill "#FFF1CC"; border "#C08A00"; key "Personal data" }
extend live.loans { style personal }
extend live.holds { style personal }
```

## Long tables

A table with over 12 columns shows 11, keys and links first, and counts the rest. `show columns` lists them all.

```mermarch
view entities
members = dataset "Members" {
  member_id: string key
  first_name: string
  last_name: string
  street: string
  suburb: string
  postcode: string
  phone: string
  joined: date
  expires: date
  branch_id: string
  language: string
  newsletter: boolean
  large_print: boolean
  notes: string
}
branches = dataset "Branches" { branch_id: string key; name: string }
```

A column matched only by its name, such as `branch_id` here, gets no preference. It would be left out if it came later in the table, though its line would stay.

## Settings

| Setting | Where | What it does |
|---|---|---|
| `view entities` | Top. In a named view, `as entities` | Draws this view |
| `entity name "Label" { means, key, owner, domain }` | Top | Defines an entity |
| `entity name : parent "Label" { }` | Top | Defines a kind of another entity |
| `key` | After a column's type | Part of what makes a row unique |
| `-> name` | After a column's type | Points to an entity |
| `grain a, b` | In a table | What one row is, in place of the keys |
| `null "why"` | In a column's block | It can be empty, and when |
| `show keys`, `show columns` | Top, or in a view | Fewer rows, or all of them |
| `only` | Top, or in a view | Some of the tables |
| `direction` | Top, or in a view | `right` or `down` |

`lines` and `follow` do nothing here, as there are no connections. [Data](data.md) covers columns in full.

## What goes wrong

Tables missing. A warning gives the count, and the fix is to describe their columns or to leave them out on purpose:

```{.mermarch .fails}
view entities
loans = dataset "Loans" { loan_id: string key; member_id: string }
members = dataset "Members" { member_id: string key }
archive = dataset "Old loans"
```

A column that points nowhere is an error:

```{.mermarch .fails}
view entities
entity member "Member" { means "Anyone with a library card"; key member_id }
loans = dataset "Loans" { loan_id: string key; member_id: string -> membr }
```

So is a grain that isn't a column, with an error that names it:

```{.mermarch .fails}
view entities
loans = dataset "Loans" { grain loan; loan_id: string key }
```

A line you expected isn't there. Check that the column names match, because `cust_id` and `customer_id` don't. Pointing both at an entity joins them without renaming anything, which is the better fix when the tables belong to different teams.

Too many tables. Past about 20, draw one subject at a time with `only`, and let the entities repeat between figures. They're what holds the set together.

## When to use another view

- Where does this column come from? Use [lineage](lineage.md), or a [flow](flow.md) with `show columns`.
- What does the business call these things, and how do they relate? Use [concepts](concepts.md).
- What does this measure mean? Use [meaning](meaning.md).
- You want the list and not the picture: `mermarch table entities` and `mermarch table columns` write Markdown. See [tables](tables.md).

## See also

- [Data](data.md), for types, units and classes
- [Terms](terms.md), for the words behind the numbers
- [Views](views.md), to compare all ten
