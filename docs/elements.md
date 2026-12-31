# Elements

How to declare the things in a model: names, kinds, labels, containers, and every setting an element can have.

An element is anything worth naming: a person, an app, a table, a server, a requirement. This is one:

```mermarch
till = app "Till" "One in each shop"
```

The full form is `name = kind "Label" "Detail" { settings }`. Only the name and the kind are needed.

| Part | What it's for | If you leave it out |
|---|---|---|
| `name` | What the rest of the file calls it | It's needed |
| `kind` | What it is. Picks the icon, the layer and the settings it can have | It's needed |
| `"Label"` | The title on the card | The name is used |
| `"Detail"` | A second, smaller line | There isn't one |
| `{ ... }` | Settings, columns and elements inside it | It has none |

## Names

A name can hold letters, digits, `_` and `-`, in any script. It can't start or end with `-`. Put any other name in quotes, including one with a dot, a slash or a space.

```mermarch
direction right
web-shop = app "Web shop"
"rg-shop/prod" = resource_group "Production" {
  "orders.v2" = database "Orders"
}
web-shop -> "rg-shop/prod"."orders.v2"
```

Declaring a name twice in one place is an error, because one of them would be lost without a word:

```{.mermarch .fails}
orders = database "Orders"
stock = database "Stock"
orders = dataset "Orders table"
```

### Undeclared names

A name you only use in an arrow becomes a `box`: no icon, and its name as its label. That's handy for a sketch. When the new name looks like one you have, it's usually a slip, so you get a warning:

```{.mermarch .fails}
orders = service "Orders"
stock = service "Stock"
ordres -> stock
```

Run `mermarch check FILE --strict` once a design matters. It refuses any element without a kind.

```{.mermarch .source file="sketch.mermarch"}
orders = service "Orders"
orders -> courier
```

```{.run status=1}
mermarch check sketch.mermarch --strict
```

## Label, detail, meta and tip

There are four places for words, and each has a job.

```{.mermarch .wide}
layout grid 2
api = service "Orders API" "REST, 3 instances" {
  meta "app-shop-orders-prod"
  tip "Restarts take **two minutes**. Tell the call centre first."
}
db = database "Orders" { detail "Nightly backup, kept 30 days" }
```

| Setting | Holds | Drawn |
|---|---|---|
| `label` | What people call it. Same as the first string | Bold, on the card |
| `detail` | The one fact a reader needs next. Same as the second string | Smaller, under the label |
| `product` | What it's made with, such as PostgreSQL | Before the detail, as in "PostgreSQL, 2 instances" |
| `meta` | A resource name, an ID or an address range | In a fixed-width font, under the label |
| `tip` | Longer notes | Only on the [interactive page](interactive.md), when you point at the card |

`meta` and `product` are plain text, so stars and dollar signs in them are left alone. The other three take [Markdown and LaTeX](labels.md). Keep a detail under about 30 characters if you can. Longer ones wrap, and past four lines the end is left off with a warning.

For a note to whoever edits the file, write a comment. Everything after `#` or `//` on a line is ignored.

```{.mermarch .part}
# Moves to the new region in March.
db = database "Orders"   // the only copy
```

## Containers

An element that has others inside is drawn as a container. `group` is the plain one, and any other kind works too, which suits a network or a subscription that has details of its own.

```{.mermarch .wide}
direction right
shopper = person "Shopper"
net = network "Shop network" "Private" {
  meta "10.20.0.0/16"
  front = group "Front" {
    web = app "Web shop"
  }
  back = group "Back" {
    api = service "Orders API"
    db = database "Orders"
    api -[writes]-> db
  }
  front.web -> back.api
}
shopper -> net.front.web
```

Containers nest up to 64 deep. Three is about as many as anyone can read. An empty container is drawn as a card.

### Paths

Outside a container, an element's name is its path: `net.back.db`. Inside, a short name works, and it's looked up where you are first, then one level out, and so on to the top. That's why `front.web -> back.api` works inside `net`, and why two groups can each have an `api`.

The path is also the element's ID everywhere else, such as in `mermarch trace FILE net.back.db up`. Asking for something that isn't there is an error:

```{.mermarch .fails}
back = group "Back" {
  api = service "Orders API"
}
web = app "Web shop"
web -> back.apii
```

### What containers hand down

Two facts pass to everything inside: `owner` and `domain`. An element's own setting wins, and `owner ""` says it has none.

```{.mermarch file="owners.mermarch"}
layout grid 1
warehouse = group "Warehouse" {
  owner "Stock team"
  stock = database "Stock levels"
  scanner = app "Scanner"
  labels = service "Label printer" { owner "Facilities" }
}
```

```{.run .result}
mermarch table elements owners.mermarch
```

`domain` is the part of the business an element belongs to. The layers and map views draw a column or a territory for each. If you don't set one, elements in a top-level group take that group's label, which is why Warehouse appears above. Everything else, such as `status`, `tone`, `tag` and `layer`, belongs only to the element you write it on.

## Status

`status` says how sure you are that something is there.

```mermarch
layout grid 3
a = service "Orders" "In use today" { status live }
b = service "Pricing" "Starts in July" { status planned }
c = service "Old feed" "Nobody has checked" { status unconfirmed }
```

| Value | Means | Drawn |
|---|---|---|
| `live` | It's there. The same as saying nothing | As usual |
| `planned` | Agreed, not built | A dashed edge, with a legend entry |
| `unconfirmed` | Someone said so and nobody has checked | A broken edge and a question mark, with a legend entry |

Use `unconfirmed` freely when you're mapping a system you didn't build. `mermarch table unconfirmed FILE` then lists every open question with its owner. Containers and [connections](connections.md) take a status as well.

## Tone

`tone` puts a small coloured dot on the card. It's for a quality or a stage, and has no legend entry, so use it where the label already says what it means.

```mermarch
layout grid 3
raw = dataset "Raw" { tone bronze }
clean = dataset "Clean" { tone silver }
ready = dataset "Ready" { tone gold }
up = service "Payments" { tone good }
slow = service "Search" { tone warn }
down = service "Reviews" { tone bad }
```

Rules can read it too, for example "no personal data where `tone` is gold". See [rules](rules.md).

## Tags

A tag is a word you choose. Give an element as many as you like, then use them to style, search on the interactive page, or write rules.

```mermarch
layout grid 2
style tag "peak" { look solid; accent "#7A3E00"; key "Busy in December" }

pay = service "Payments" { tag "peak", "card data" }
search = service "Search"
stock = database "Stock" { tag "peak" }
staff = app "Staff roster"
```

A tag isn't handed down to what's inside a container.

## Other facts

These work on every kind. None of them is drawn on the card, but they're in the interactive page, `mermarch model` and [rules](rules.md).

| Setting | Holds | Example |
|---|---|---|
| `cost` | Text | `cost "Medium"` |
| `region` | Text | `region "Sydney"` |
| `version` | Text | `version "8.4"` |
| `retention` | A length of time | `retention 7y` |
| `rto` | The longest it can be down | `rto 4h` |
| `rpo` | The most data it can lose, as time | `rpo 1h` |

Each kind adds more. A `database` can have `backup` and `holds`, a `pipeline` has `schedule` and `takes`. [Kinds](kinds.md) lists them all. A value that doesn't fit is an error, and so is a property the kind doesn't have:

```{.mermarch .fails}
load = pipeline "Load orders" { takes "a while" }
db = database "Orders" { bakcup "Nightly" }
```

A plain `box` has no kind to check against, so it takes any setting. That's useful while you work out what something is, and a reason to give it a kind once you know.

```{.mermarch .source}
thing = box "Label printer" { ports 9100, 80; colour black }
```

## Every setting

| Setting | Choices or value | More |
|---|---|---|
| `label`, `detail`, `tip` | Text with Markdown | Above, and [labels](labels.md) |
| `meta`, `product` | Plain text | Above |
| `status` | `live`, `planned`, `unconfirmed` | Above |
| `tone` | `bronze`, `silver`, `gold`, `good`, `warn`, `bad` | Above |
| `owner`, `domain` | Text, handed down | Above |
| `layer` | `intent`, `business`, `application`, `data`, `platform`, `governance` | Overrides the kind's own, for the [layers view](layers.md) |
| `tag` | One or more words | Above |
| `ref` | Names of sources | [References](labels.md#references-and-citations) |
| `layout` | `grid`, `grid 3`, `flow` | [Placing things](positions.md#layout) |
| `at` | Names of columns and bands | [Board](board.md) |
| `icon`, `picture`, `alt` | A file, or a name in an icon pack | [Icons](icons.md) |
| `look`, `shape`, `style` | How the card is drawn | [Styles](styles.md) |
| `class` | A classification such as `pii` | [Personal data](personal-data.md) |
| `grain`, `means`, `formula`, `unit` | What data means | [Data](data.md), [terms](terms.md) |

A setting that takes one value and gets two is an error, and so is a word nobody knows. Text with a space in it needs quotes. A single word doesn't.

## In practice

A small shop, with owners handed down, one planned part and one question still open. `tip` and `tag` add facts without adding clutter.

```{.mermarch .wide}
title "Shop platform"
direction right
style tag "card data" { border "#8A1C1C"; key "Handles card data" }

shopper = person "Shopper"
front = group "Storefront" {
  owner "Web team"
  web = app "Web shop" "Linux, 2 instances" { meta "app-shop-web" }
  search = service "Search" { status planned; tip "Replaces the search built into the web shop." }
  web -> search
}
core = group "Orders" {
  owner "Orders team"
  api = service "Orders API" { meta "app-shop-orders"; tag "card data" }
  db = database "Orders" { rpo 1h; backup "Every 6 hours" }
  api -[writes]-> db
}
courier = system "Courier" "Labels and tracking" { status unconfirmed }

shopper -> front.web -> core.api -> courier
```

## See also

- [Kinds](kinds.md) lists what you can write after `=`, with the settings of each.
- [Your own kinds](own-kinds.md) adds settings that are checked.
- [Connections](connections.md) joins elements together.
- [Labels](labels.md) covers Markdown, formulas and references.
- [Values and loops](values.md) makes many elements from a list.
