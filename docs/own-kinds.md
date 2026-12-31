# Your own kinds

How to add a kind with properties that are checked, build it on another, give it an icon and a layer, and share it with a team.

The kinds that come with Mermarch are general: an app, a database, a role. Your world has narrower ones, with facts people keep forgetting to write down. This adds one:

```mermarch
kind shop.till : app {
  number: number { needed yes }
  pays: one_of(cards, cash, both) { default both }
}

till = shop.till "Till" "By the front door" { number 4 }
```

`shop.till` is an `app`, so it has an app's icon and settings. It also has two of its own. Leaving out the number is an error, and so is a value that isn't in the list:

```{.mermarch .fails}
kind shop.till : app {
  number: number { needed yes }
  pays: one_of(cards, cash, both) { default both }
}

front = shop.till "Front till"
back = shop.till "Back till" { number 5; pays cheque }
```

That's the reason to make one. A kind turns "remember to write the till number" into a check that never forgets.

## Writing a kind

```text
kind name : parent {
  icon "..."
  layer data
  property: type { settings }
}
```

| Part | What it does | If you leave it out |
|---|---|---|
| `name` | What you write after `=`. It can have dots | It's needed |
| `: parent` | The kind it's built on | It has only what every kind has, and no icon |
| `icon` | A picture, for every element of this kind | The parent's |
| `product` | What it's made with, shown before the detail of every element of this kind | The parent's |
| `layer` | Where it sits in the [layers view](layers.md) | The parent's, or `application` |
| Properties | Settings of its own, with a type | The parent's still work |

A kind can come before or after its first use, and in an included file. It belongs at the top level, outside loops and groups.

Put a short word and a dot in front of the name, such as `shop.till`. That keeps your kinds apart from the ones that come with the tool, and from another team's. It's an error to replace a kind that's already there:

```{.mermarch .fails}
kind app { number: number }
till = app "Till"
```

## Property types

| Type | Takes | Example value |
|---|---|---|
| `text` | Any words | `"By the front door"` |
| `number` | A number. One below zero goes in quotes | `4`, `2.5`, `"-18"` |
| `yes_no` | `yes`, `no`, `true` or `false` | `yes` |
| `duration` | A length of time | `4h`, `30d`, `"1h 30m"` |
| `size` | An amount of data, with or without a rate | `"40 GB"`, `"2 GB/day"` |
| `date` | A day | `2026-12-26` |
| `one_of(a, b)` | One of the words listed. Quote one with a space | `both` |

Here's one of each, all in use:

```mermarch
kind shop.fridge : system {
  model: text
  shelves: number
  walk_in: yes_no
  checked_every: duration
  log_size: size
  installed: date
  holds: one_of(milk, "frozen food", drinks)
}

f = shop.fridge "Fridge 2" "Back wall" {
  model "CoolBox 300"
  shelves 5
  walk_in no
  checked_every 4h
  log_size "20 MB/day"
  installed 2024-03-11
  holds "frozen food"
}
```

When the values don't fit, each one is an error:

```{.mermarch .fails}
kind shop.fridge : system {
  shelves: number
  walk_in: yes_no
  checked_every: duration
  log_size: size
  installed: date
}

f = shop.fridge "Fridge 2" {
  shelves five
  walk_in maybe
  checked_every "now and then"
  log_size large
  installed "last March"
}
```

A property that takes a list isn't possible. Use a [tag](elements.md#tags), or columns if it's a table.

## Property settings

| Setting | What it does |
|---|---|
| `needed yes` | An error when nobody gives it, or gives `""` |
| `default value` | Used when nobody gives it. The model marks it as a default, so it isn't mistaken for something a person wrote |
| `matching "pattern"` | For `text`. The value has to match |
| `says "words"` | What to tell someone whose value doesn't fit |

Choose between `needed` and `default` with care. A default is right when it's true nearly always. Where a wrong guess would hurt, ask for the value. With both, the default wins and nothing is ever missing.

### Patterns

`matching` takes a regular expression. Anchor it with `^` and `$`, or it's happy with a match anywhere in the text. Add `says`, because few people read patterns for pleasure. It becomes part of the error:

```{.mermarch .fails}
kind shop.store : group {
  code: text {
    matching "^[A-Z]{3}-[0-9]{2}$"
    says "a store code such as \"NTH-04\""
  }
}
north = shop.store "North Street" { code "north4" }
```

It knows letters, `.`, `[a-z]`, `[^a-z]`, `\d`, `\w`, `\s`, groups in `( )`, `|`, `*`, `+`, `?`, `{2,5}`, `^` and `$`. Look-around and references back to a group aren't there. No pattern can be slow, whatever the text. In quotes, write a backslash twice, as in `"^\\d{4}$"`.

### Names you can't use

Every element already has settings such as `label`, `owner`, `status` and `tag`, so a property can't be called that. The language's own words, such as `kind` and `view`, are taken as well. Using one is an error:

```{.mermarch .fails}
kind shop.till : app { owner: text }
till = shop.till "Till"
```

You *can* reuse a name from the parent, and yours wins. `region` is any text on most kinds. A kind of yours can allow two, and then any other is an error:

```{.mermarch .fails}
kind shop.store_db : database {
  region: one_of(north, south) { default north }
}
stock = shop.store_db "Stock" { region east }
```

## Building kinds on kinds

A kind has one parent, and takes its icon, layer and properties. That parent can be one of yours. Chains can be 32 deep, and two is usually plenty.

```{.mermarch .wide}
layout grid 3
kind shop.device : system {
  serial: text { needed yes }
  bought: date
}
kind shop.scale : shop.device { limit: number }
kind shop.scanner : shop.device { wireless: yes_no { default yes } }

a = shop.scale "Fruit scale" { serial "S-100"; limit 15 }
b = shop.scanner "Hand scanner" { serial "C-207"; bought 2025-08-02 }
c = shop.device "Door counter" { serial "D-001" }

style shop.device { look bar; key "Shop device" }
style shop.scale { shape round; key "Needs a yearly test" }
```

Anything said about a kind covers what's built on it. A [style](styles.md) for `shop.device` reaches all three, and one for `shop.scale` adds to it. A [rule](rules.md) for `every shop.device` checks all three as well. Relations work the same way: a kind built on `database` can be written to.

Pick the parent by what the thing *is* in a design, not by its icon. If you build a queue on `app` because you like the picture, lineage will treat it as an app.

`box` can't be a parent, because it stands for "nobody has said yet". A kind with no parent starts from only what every element has.

## Icons and products

Mermarch has no kinds for most products, and two lines make one. Give it a [built-in icon](icon-list.md) and the product's name:

```mermarch
direction right
kind db.postgres : database { icon relational; product "PostgreSQL" }
kind aws.lambda : compute { icon function; product "AWS Lambda" }

resize = aws.lambda "Resize photos"
orders = db.postgres "Orders" "2 instances"
resize -[writes]-> orders
```

`icon` can also be a file, or a name in an icon pack.

```{.svg file="icons/basket.svg"}
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#7A3E00" stroke-width="1.6">
  <path d="M3 9h18l-2 11H5z M8 9l3-6 M16 9l-3-6 M9 13v4 M12 13v4 M15 13v4"/>
</svg>
```

```mermarch
kind shop.store : group {
  icon "./icons/basket.svg"
}
kind shop.till : app

north = shop.store "North Street" {
  a = shop.till "Till 1"
  b = shop.till "Till 2"
}
```

A file's path starts from the folder of the drawing, even when the kind is in an included file. An element can still set an `icon` of its own. [Icons](icons.md) covers formats and packs.

## Kinds for a vendor's services

Mermarch comes with kinds for common Azure services, such as `azure.key_vault` and `azure.storage_account`. Each is built on a general kind, so `azure.sql_database` is a `database` wherever that matters. [Kinds](kinds.md) has the list.

For anything else, make your own on the closest general kind. A first try at a storage bucket has an error, because `class` is taken:

```{.mermarch .fails}
kind cloud.bucket : storage {
  versioned: yes_no { default no }
  class: text
}
photos = cloud.bucket "Photos"
```

`class` already means a classification such as personal data. Call it `storage_class` and it works:

```{.mermarch .wide}
direction right
kind cloud.bucket : storage {
  versioned: yes_no { default no }
  storage_class: one_of(standard, archive) { default standard }
}
kind cloud.function : service {
  memory: size { default "512 MB" }
  timeout: duration { default 30s }
}

resize = cloud.function "Resize photos" { timeout 2m }
photos = cloud.bucket "Photos" { versioned yes }
old = cloud.bucket "Old photos" { storage_class archive }
resize -[writes]-> photos
photos -[data]-> old "After a year"
```

Don't try to describe a whole cloud. Add a kind when a design uses it, and a property when a rule or a reader needs it.

## Making use of the facts

Properties aren't drawn on cards. They're for checks and questions, and they show on the interactive page and in `mermarch model`. A rule can use any of them, and this fridge fails one:

```{.mermarch .fails}
kind shop.fridge : system {
  checked_every: duration { needed yes }
}
rule cold_checks "Fridges are checked twice a day" {
  for f in every shop.fridge
  needs f.checked_every <= 12h
  says "{f} is checked every {f.checked_every}"
}
milk = shop.fridge "Milk" { checked_every 4h }
ice = shop.fridge "Ice cream" { checked_every 1d }
```

To put one on a card, use it in the detail as well.

## Kind, module or tag?

| You want | Use |
|---|---|
| One thing with facts to check | A kind |
| Several things that go together | A [module](modules.md) |
| To mark things of different kinds alike | A [tag](elements.md#tags) |
| To change how something looks | A [style](styles.md) |

## In practice

A shop's kinds in their own file, with a store that uses them. The same file works for every design the shop writes.

```{.mermarch .part file="kinds.mermarch"}
kind shop.store : group {
  icon "./icons/basket.svg"
  code: text { needed yes; matching "^[A-Z]{3}-[0-9]{2}$"; says "a store code such as \"NTH-04\"" }
}
kind shop.device : system {
  serial: text { needed yes }
}
kind shop.till : shop.device {
  icon "./icons/till.svg"
  pays: one_of(cards, cash, both) { default both }
}
kind shop.stock_db : database {
  counted: duration { default 90d }
}
```

```{.svg file="icons/till.svg"}
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#7A3E00" stroke-width="1.6">
  <path d="M3 13h18v7H3z M6 13V5h9v8 M9 8h3 M18 13V8 M10 17h4"/>
</svg>
```

```{.mermarch .wide}
title "North Street store"
direction right
include "kinds.mermarch"

north = shop.store "North Street" {
  code "NTH-04"
  one = shop.till "Till 1" { serial "T-1041" }
  two = shop.till "Express till" "Cards only" { serial "T-1042"; pays cards }
  stock = shop.stock_db "Stock" { counted 30d }
  one -[writes]-> stock
  two -[writes]-> stock
}
office = report "Stock levels"
north.stock -[data]-> office "Every hour"
```

## See also

- [Kinds](kinds.md) lists what comes with the tool, to build on.
- [Values and loops](values.md#numbers-sizes-times-and-dates) explains how values are read and compared.
- [Modules](modules.md) shows how to share a library.
- [Rules](rules.md) checks the facts you add.
