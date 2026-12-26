# The language

Every form in the language on one page, each with a short example and a link to the page that covers it properly.

```mermarch
direction right
shop = app "Online shop"
orders = database "Orders"
sales = report "Sales"

shop -[writes]-> orders
orders -[data]-> sales
```

One pattern covers almost everything:

| Form | Example |
|---|---|
| An element | `name = kind "Label" "Detail" { settings }` |
| A setting | `owner "Shop team"` |
| A connection | `a -[relation]-> b "Label" { settings }` |
| Something that isn't drawn | `view name "Label" { settings }` |

A `#` or `//` starts a comment. Settings end at the end of the line, or at a `;` when you want several on one line. Text goes in double quotes.

## Cheat sheet

| To do this | Write | More |
|---|---|---|
| Name an element | `web = app "Portal"` | [Elements](elements.md) |
| Put things in a container | `shop = group "Shop" { web = app }` | [Elements](elements.md#containers) |
| Point at something inside | `shop.web` | [Elements](elements.md#paths) |
| Connect two things | `web -> db` | [Connections](connections.md) |
| Say what a line means | `web -[writes]-> db` | [Connections](connections.md#relations) |
| Connect several in a row | `a -> b -> c` | [Connections](connections.md#chains) |
| Mark something as planned | `status planned` | [Elements](elements.md#status) |
| Number the labels | `labels numbered` | [Connections](connections.md#numbered-steps) |
| Cite a source | `ref name "Title" "address"` | [Labels](labels.md#references-and-citations) |
| Name a value | `let days = 30` | [Values](values.md) |
| Repeat something | `for s in stores { }` | [Values](values.md#loops) |
| Leave something out | `if s.big { }` | [Values](values.md#conditions) |
| Reuse a shape | `module store { given name: text }` | [Modules](modules.md) |
| Read another file | `include "parts.mermarch"` | [Modules](modules.md#including-files) |
| Add a kind | `kind acme.oven : compute { }` | [Your own kinds](own-kinds.md) |
| Describe dev and prod | `environment dev { }` | [Environments](environments.md) |
| Choose the direction | `direction right` | [Positions](positions.md#direction) |
| Line things up | `row a, b` | [Positions](positions.md#row-and-column) |
| Describe a table | `orders = dataset { id: int key }` | [Data](data.md) |
| Show part of the design | `view name { only shop }` | [Views](views.md) |
| Check the design | `rule name { for needs says }` | [Rules](rules.md) |
| Change the look | `theme soft` | [Themes](themes.md) |

## Elements

An element has a name, a kind, and up to two pieces of text. A container is an element with others inside its braces.

```{.mermarch .wide}
direction right
shop = group "Online shop" {
  owner "Shop team"
  web = app "Storefront" "Two copies" { meta "shop-web-01" }
  db = database "Orders" { tone gold; tag critical }
  next = service "Gift cards" { status planned }
  web -[writes]-> db
}
```

| Setting | What it does |
|---|---|
| `label`, `detail` | The two lines of text, the same as the two strings |
| `meta "..."` | A resource name or ID, in a fixed-width font |
| `tip "..."` | Extra words on the interactive page |
| `status` | `live`, `planned` or `unconfirmed` |
| `tone` | `bronze`, `silver`, `gold`, `good`, `warn` or `bad`, as a small dot |
| `owner`, `domain` | Who has it and what it's about. Containers hand these down |
| `layer`, `tag` | Facts for views, styles and rules. Containers don't hand these down |
| `icon`, `picture`, `alt` | Your own images, covered in [icons](icons.md) |
| `layout` | How a container arranges what's inside |

The kinds that come with Mermarch are listed under [kinds](kinds.md).

## Connections

```{.mermarch .wide}
direction right
buyer = person "Buyer"
web = app "Storefront"
db = database "Orders"
sales = report "Sales"

buyer -> web "places an order"
web -[writes]-> db { weight 4 }
db -[data]-> sales "Nightly" { status planned }
```

| Arrow | Meaning |
|---|---|
| `a -> b` | A line from `a` to `b` |
| `a <- b` | The same line, written from the other end |
| `a <-> b` | Both ways |
| `a -- b` | Joined, with no direction |
| `a -[reads]-> b` | A line with a relation, which picks its style |

There are four line styles, for requests, data, access and operations. The [table of relations](connections.md#relations) says which relation draws which. `head` and `tail` change the ends, and `weight` or `volume` sets the width.

## Labels

Labels take bold, italic, code, line breaks and one-line LaTeX. A `ref` defines a source once, and `[^name]` cites it.

```{.mermarch .wide}
direction right
ref method "Forecast method" "https://example.com/forecast"
sales = dataset "Daily sales" "**7 years**, one row per `store_id`"
model = service "Forecast" "$y_t = \\alpha x_t$ [^method]"
sales -[data]-> model
```

[Labels](labels.md) has the full list, and how to print a character that would otherwise mean something.

## Values, loops and conditions

`let` names a value, `for` repeats, and `if` leaves things out. A name in braces inside text is replaced by its value.

```{.mermarch .wide}
direction right
let stores = [{ id: "north", ovens: 1 }, { id: "south", ovens: 3 }]
office = database "Head office"

for s in stores {
  till[s.id] = app "Till, {s.id}" "Ovens: {s.ovens}"
  till[s.id] -[data]-> office
  if s.ovens > 1 {
    spare[s.id] = app "Spare till, {s.id}"
    spare[s.id] -[data]-> office
  }
}
```

A loop names each element by its value, so `till[south]` keeps its name when the list grows.

| Group | Words |
|---|---|
| Compare | `==`, `!=`, `<`, `<=`, `>`, `>=` |
| Combine | `and`, `or`, `not`, `in` |
| Functions | `count`, `lower`, `upper`, `replace`, `join`, `range` |

There's no arithmetic. [Values](values.md) explains each operator and function, and how to write sizes, times and dates.

## Modules and includes

A module is a shape you use more than once. `given` lists what it needs.

```{.mermarch .wide}
direction right
module store {
  given ovens: number { default 1 }
  till = app "Till"
  stock = database "Stock" "Ovens: {ovens}"
  till -[writes]-> stock
}
north = store "North store"
south = store "South store" { ovens 3 }
```

`include "parts.mermarch"` reads another file, which can hold modules, kinds, themes or part of the design. When you rename something, `moved old to new` tells `mermarch diff` that it's the same element. Both are in [modules](modules.md).

## Your own kinds

A kind builds on another and can add settings of its own, which are checked.

```mermarch
kind bakery.oven : compute {
  trays: number { needed yes }
  fuel: one_of(gas, electric) { default electric }
}
deck = bakery.oven "Deck oven" { trays 12 }
```

Misspell a setting and you're told.

```{.mermarch .fails}
kind bakery.oven : compute {
  trays: number
}
deck = bakery.oven "Deck oven" { tray 12 }
```

The property types are in [your own kinds](own-kinds.md#property-types).

## Environments

An environment lists what's different from the shared design.

```{.mermarch .wide}
direction right
web = app "Storefront"
db = database "Orders"
copy = storage "Second copy"
web -[writes]-> db -[data]-> copy

environment dev "Development" { without copy }
environment prod "Production" { extend web { detail "Four copies" } }
use prod
```

`use` picks the one to draw, and `--env dev` picks another from the command line. See [environments](environments.md).

## Positions

You never write coordinates. Arrows set the order, the order you declare things settles ties, and elements with no arrows pack into a grid. `row` and `column` line things up when you need them to.

```{.mermarch .wide}
direction right
web = app "Storefront"
api = service "Orders API"
db = database "Orders"
ids = identity "Sign-in"
logs = monitor "Logs"
web -> api -> db
column web, ids
column api, logs
```

| Setting | What it does |
|---|---|
| `direction right`, `direction down` | Which way the arrows run. `LR` and `TB` also work |
| `row a, b` | Puts elements side by side |
| `column a, b` | Stacks them |
| `layout grid 3` | Arranges what's in a container in three columns |
| `layout flow` | Lets the arrows arrange it |

If a rule can't hold, you get a warning with its line number. [Positions](positions.md) covers what to do then.

## Data and meaning

A dataset lists its columns, and each column can say where it comes from. A `class` marks data that needs care.

```{.mermarch .wide}
direction right
show columns
class pii "Personal data"

orders = dataset "Orders" {
  order_id: int key
  email: string { class pii }
  amount: decimal(18, 2) { unit AUD }
}
clean = dataset "Clean orders" {
  order_id: int key { from orders.order_id }
  buyer: string { from orders.email; how "sha256"; masks pii }
  amount: decimal(18, 2) { from orders.amount; unit AUD }
}
```

| Word | What it adds | More |
|---|---|---|
| `class` | A label for sensitive data that follows it downstream | [Personal data](personal-data.md) |
| `type` | A column type of your own | [Data](data.md) |
| `from`, `how` | Where a column comes from and what was done to it | [Lineage](lineage.md) |
| `term` | An agreed meaning for a word | [Terms](terms.md) |
| `metric` | A measure and its formula | [Terms](terms.md) |
| `entity` | A thing the business keeps records about | [Entities](entities.md) |

## Views and look

A view is a question asked of the same design. The file can hold as many as you like, and `--view` draws one of them.

```{.mermarch .wide view=orders_only}
theme soft
web = app "Storefront"
shop = group "Orders" {
  api = service "Orders API"
  db = database "Orders"
  api -[writes]-> db
}
web -> shop.api

view orders_only "The orders group" {
  only shop
  direction right
}
```

| Word | What it does | More |
|---|---|---|
| `view` | Names a way of looking at the design | [Views](views.md) |
| `as` | Picks a kind of drawing, such as `layers` or `map` | [Views](views.md) |
| `only`, `depth`, `lines` | Show less | [Showing less](showing-less.md) |
| `trace`, `follow`, `why` | Follow data or reasons through the design | [Traces](traces.md) |
| `interact` | Sets up the interactive page | [Interactive pages](interactive.md) |
| `theme`, `style` | Colours, type and line styles | [Themes](themes.md), [styles](styles.md) |
| `title`, `logo` | Go at the top of the drawing | [Settings](settings.md) |

## Reasons and rules

Requirements, decisions and policies are elements like any other. A rule checks the design each time you run `mermarch check`.

```{.mermarch .source file="rules.mermarch"}
orders = database "Orders"
stock = database "Stock" { owner "Store team" }

rule owned "Every database has an owner" {
  for d in every database
  needs d.owner
  says "{d} has no owner"
}
```

```{.run status=1}
mermarch check rules.mermarch
```

| Word | What it does | More |
|---|---|---|
| `requirement`, `decision` | Say what the design must do and what was chosen | [Requirements](requirements.md) |
| `pattern` | Adds the same answer wherever a requirement applies | [Requirements](requirements.md) |
| `rule`, `waive` | Check the design, and record an agreed exception | [Rules](rules.md) |
| `policy`, `control` | Record what governs the design and the evidence for it | [Governance](governance.md) |
| `role`, `grants` | Say who can reach what | [Access](access.md) |

## Limits

- There's no recursion and no endless loop, so every file finishes.
- A file can't read the network or the clock. Checks that depend on today's date, such as a waiver running out, take it from `--today` when you give one.
- An `include` can't leave the drawing's folder.
- The same source always makes the same drawing, on any machine.

## See also

- [Your first drawing](start.md) installs Mermarch and draws something.
- [Tutorial](tutorial.md) uses most of these forms in one design.
- [Settings](settings.md) lists every setting in one place.
- [Problems](problems.md) explains every message and its code.
