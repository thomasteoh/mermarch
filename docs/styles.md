# Styles

A style changes how some elements look: their fill, border, shape, texture and icon, chosen by kind, tag, owner, status or name.

This one makes every dataset a cylinder.

```mermarch
direction right
style dataset { shape cylinder }
desk = app "Loans desk"
loans = dataset "Loans"
desk -[writes]-> loans
```

A style is a rule, not a setting on one box. When you add the next dataset it's a cylinder too, and nobody has to remember. Rules can go anywhere at the top level of a drawing, or in a [theme file](themes.md) that many drawings share.

## Pick the elements

What comes after `style` says which elements it's about.

| Write | It matches |
|---|---|
| `style dataset` | Every element of that kind, and of any kind built on it |
| `style tag "critical"` | Elements with that tag |
| `style layer data` | Elements in that layer |
| `style domain "Finance"` | Elements in that domain |
| `style owner "Data team"` | Elements with that owner |
| `style status planned` | Elements that are `live`, `planned` or `unconfirmed` |
| `style tone gold` | Elements with that tone |
| `style all` | Every element that holds nothing |
| `style containers` | Every element that holds others |
| `style quiet` | Elements that ask for it with `style quiet` |

Here are the ones that aren't about a name, all on one drawing.

```{.mermarch .wide}
direction right
style containers { fill "#FBF8F1"; border "#CDBB94" }
style all { shape round }
style tag "critical" { look solid; accent "#A3231A" }
style owner "Finance" { fill "#E9F3EA" }
style status planned { texture hatch }
style tone gold { accent "#8A6400"; look bar }

shop = group "Web shop" {
  site = app "Storefront"
  pay = service "Payments" { tag "critical" }
  site -> pay
}
books = group "Back office" {
  ledger = database "Ledger" { owner "Finance" }
  sales = dataset "Daily sales" { tone gold }
  tax = service "Tax return" { status planned; owner "Finance" }
  ledger -[data]-> sales -[data]-> tax
}
shop.pay -[writes]-> books.ledger
```

A few details worth knowing:

- A rule about a kind covers what's built on it. `style database` also matches `azure.sql_database`, and `style azure` matches every kind that starts with `azure.`.
- Domains and owners pass from a container to what's inside it, and a rule about either matches the elements inside. The container itself keeps its own look, or a group owned by Finance would hide its contents behind a block of colour.
- A rule about a tone, status, tag or kind does match a container.
- `style status live` matches every element without a status as well, as rules do. A container has to say `status live` itself.
- A container that [`depth`](showing-less.md) closes is drawn as a card. It takes the rules for `all` and then the ones for `containers`.
- `style owner ""` matches elements with no owner, and `style domain ""` those with no domain.
- `style entity` and `style term` match the cards for [entities](entities.md) and [terms](meaning.md). Rules for `all`, an owner or a domain match those cards too.

A kind that [you've declared](own-kinds.md) works the same way.

```mermarch
direction right
kind bakery.oven : compute { sku: text }
style bakery.oven { shape cut; accent "#B4540A" }
plan = app "Baking plan"
one = bakery.oven "Deck oven"
two = bakery.oven "Steam oven"
plan -> one
plan -> two
```

## Name a style

When nothing about an element says why it looks different, give the style a name of your own and ask for it.

```mermarch
direction right
style redesign { fill "#DCE8F2"; texture hatch; opacity 0.6; key "Being redesigned" }
style external { look outline; dash dashed; accent "#6A7682"; key "Outside our control" }

pay = system "Card payments" { style external }
orders = service "Orders"
stock = service "Stock" { style redesign }
orders -> pay
orders -> stock
```

An element can ask for several, as in `style redesign, external`. They're applied in the order the rules are written, so where they set the same thing the later rule wins. A name nobody defined is an error:

```{.mermarch .fails}
style redesign { texture hatch }
stock = service "Stock" { style redesing }
```

Rules in a theme or an included file can match nothing, because they're shared by drawings that differ. A rule in the drawing itself gets a warning when its name, tag, owner or domain matches nothing. The easy slip is to define a style and expect it to find an element or a tag of that name, and this warning catches it:

```{.mermarch .fails}
style storefront { fill "#FFF1CC" }
storefront = app "Storefront"
```

To use it, write `style storefront` inside the element's braces. A file with [environments](environments.md) doesn't get this warning, because one of them may add what the rule is for.

A rule that looks like a misspelt kind gets a warning with a suggestion, wherever it is:

```{.mermarch .fails}
style databse { shape cylinder }
orders = database "Orders"
```

## Every setting

| Setting | Choices | What it does |
|---|---|---|
| `look` | `card`, `bar`, `solid`, `outline`, `plain`, `tile`, `icon` | How the box is drawn |
| `shape` | `box`, `round`, `cylinder`, `cut`, `fold` | Its outline |
| `fill` | A colour | The background |
| `border` | A colour | The edge |
| `ink` | A colour | The words |
| `accent` | A colour | The icon, the stripe on a `bar`, the fill of a `solid` |
| `dash` | `solid`, `dashed`, `dotted`, `long` | The edge's line |
| `texture` | `none`, `hatch`, `crosshatch`, `dots`, `lines` | A pattern over the fill |
| `opacity` | 0.1 to 1 | How strong the fill is. Words and edges stay as they are |
| `icon` | A [built-in icon](icons.md), a file or one from a pack | The icon, in place of the kind's. An element's own still wins |
| `hide` | `icon`, `detail`, `meta`, `nothing` | Leaves parts off the box. Separate several with commas |
| `key` | Words in quotes | Adds the style to the legend |

`look` and `shape` can also go straight on an element. That's handy once, but a style is better the second time.

### Looks

```mermarch
layout grid 2
look1 = app "card" "The usual" { look card }
look2 = app "bar" "A stripe" { look bar }
look3 = app "solid" "Filled in" { look solid }
look4 = app "outline" "No fill" { look outline }
look5 = app "plain" "No edge" { look plain }
look6 = app "tile" "Icon on top" { look tile }
look7 = app "icon" "No box" { look icon }
```

`solid` shouts, so keep it for the few things a reader must not miss. `outline` and `plain` step back, which suits systems you don't own.

`icon` drops the box and draws the icon larger, with the words under it and the lines running up to it. It suits an overview or a network drawing, where the shape says more than the detail. Set it for everything at once:

```{.mermarch .wide}
direction right
style all { look icon }
land = storage "Landing files" { icon bucket; product "Azure Blob Storage" }
load = pipeline "Load files" { icon ingestion }
sales = database "Sales" { icon lakehouse; product "Databricks" }
board = report "Sales dashboard" { icon dashboard; product "Power BI" }
land -[data]-> load
load -[writes]-> sales
sales -[data]-> board
```

An element that lists its columns, has a picture or has no icon keeps its box, because there'd be nothing to hold it together. Containers always do.

### Shapes

```mermarch
layout grid 2
s1 = dataset "box" { shape box }
s2 = dataset "round" { shape round }
s3 = dataset "cylinder" { shape cylinder }
s4 = dataset "cut" { shape cut }
s5 = dataset "fold" { shape fold }
```

### Textures

A texture shows on paper and to readers who can't tell two colours apart. Small text darkens to stay readable over it.

```mermarch
layout grid 2
style t1 { texture hatch; accent "#0B6B3A" }
style t2 { texture crosshatch; accent "#0B6B3A" }
style t3 { texture dots; accent "#0B6B3A" }
style t4 { texture lines; accent "#0B6B3A" }
a = dataset "hatch" { style t1 }
b = dataset "crosshatch" { style t2 }
c = dataset "dots" { style t3 }
d = dataset "lines" { style t4 }
```

### Dashes

```mermarch
layout grid 2
for d in ["solid", "dashed", "dotted", "long"] {
  style tag d { dash d; border "#A3231A" }
  box[d] = app "{d}" { tag d }
}
```

### Fill, border, ink, accent and opacity

```mermarch
layout grid 2
style a1 { fill "#FFF1CC" }
style a2 { border "#C08A00" }
style a3 { ink "#7A1F1F" }
style a4 { accent "#7A1F1F" }
style a5 { fill "#7FB2D9" }
style a6 { fill "#7FB2D9"; opacity 0.3 }
a = app "fill" { style a1 }
b = app "border" { style a2 }
c = app "ink" { style a3 }
d = app "accent" { style a4 }
e = app "opacity 1" { style a5 }
f = app "opacity 0.3" { style a6 }
```

Leave `ink` out unless you need it. Mermarch then picks black or white, whichever reads better on the fill. If you set it and it can't be read, that's an error:

```{.mermarch .fails}
style app { fill "#FFE066"; ink "#FFFFFF" }
till = app "Till"
```

### Hide parts of a box

A box can carry an icon, a second line and a resource name. An overview may want neither of the last two, while the detailed drawing keeps them.

```mermarch
direction right
style all { hide meta, detail }
style tag "full" { hide nothing }
a = app "Hire app" "Linux, 2 instances" { meta "app-hire-01" }
b = app "Repairs app" "Linux, 1 instance" { meta "app-repair-01"; tag "full" }
a -> b
```

Each setting goes in a block once. A second `fill` in the same block is an error, not a change.

A setting that styles don't have is an error that lists the ones they do:

```{.mermarch .fails}
style app { colour "#A3231A" }
till = app "Till"
```

## When several rules match

An element can match many rules. They're applied from the general to the particular, and a later one changes only what it sets:

1. `all` or `containers`
2. Kind
3. `layer`
4. `domain`
5. `owner`
6. `tone`
7. `tag`
8. `status`
9. A style the element asks for by name
10. `look` and `shape` written on the element

Within one step, rules apply in the order they're written, with the theme's before the drawing's.

```mermarch
direction right
style tag "critical" { accent "#A3231A"; look bar }
style app { fill "#E9F3EA"; accent "#0B6B3A" }
style all { shape round }
stock = app "Stock"
till = app "Till" { tag "critical" }
stock -> till
```

Both boxes are round, from `all`. Both are green, from `app`. The till's icon and stripe are red, because a tag comes after a kind, even though the tag's rule is written first.

## Add a style to the legend

A colour that nobody explains is decoration. `key` puts the style in the legend, under the lines.

```mermarch
direction right
style tag "leaving" { fill "#F4E1E1"; dash dashed; key "Switched off this year" }
style tag "new" { fill "#E1F0E4"; key "New this year" }
old = app "Paper roster" { tag "leaving" }
new = app "Roster app" { tag "new" }
staff = team "Riders"
staff -> old
staff -> new
```

A key shows only when something in the drawing has the style, so a shared theme can have many keys and each drawing shows its own few.

Containers keep one shape and look, so the way things nest stays clear. For them `look`, `shape` and `hide` do nothing, and the rest works.

## In practice: status

`planned` and `unconfirmed` have marks of their own already: a dashed edge, and a question mark. A style makes them plain across a room. This is a freight firm's drawing for a design review.

```{.mermarch .wide}
title "Parcel tracking, design review"
direction right
style status planned { fill "#E3EEF8"; texture hatch; key "Not built yet" }
style status unconfirmed { fill "#FFF1CC"; key "To check with the owner" }

vans = source "Van scanners"
depot = source "Depot scanners" { status unconfirmed }
feed = queue "Scan events" { status planned }
track = service "Tracking" { status planned }
old = database "Parcel history"
site = app "Customer site"
vans -[data]-> feed
depot -[data]-> feed
feed -[data]-> track
track -[writes]-> old
site -> track "asks where it is"
```

When the queue is live, someone changes one word in the model, and the drawing, the [tables](tables.md) and the [comparison with last month](ci.md) all follow.

## In practice: owners

Colour by owner answers "who do I ring?" at a glance. A loop keeps the colours in one list.

```{.mermarch .wide}
title "Who runs what"
direction right
let owners = [
  { team: "Shops", fill: "#E9F3EA" },
  { team: "Bakery", fill: "#FBEBD9" },
  { team: "Finance", fill: "#E6E8F5" },
]
for o in owners {
  style owner o.team { fill o.fill; key o.team }
}
till = app "Tills" { owner "Shops" }
web = app "Order ahead" { owner "Shops" }
sales = dataset "Sales" { owner "Shops" }
plan = service "Baking plan" { owner "Bakery" }
stock = dataset "Flour and stock" { owner "Bakery" }
books = system "Accounts" { owner "Finance" }
till -[writes]-> sales
web -[writes]-> sales
sales -[data]-> plan
stock -[data]-> plan
sales -[data]-> books
```

The [interactive page](interactive.md) can colour by owner without any styles.

## See also

- [Themes](themes.md) set the colours and spacing of the whole page, and can carry styles.
- [Icons](icons.md) lists the built-in icons and how to use your own.
- [Your own kinds](own-kinds.md) give a style something exact to match.
- [Elements](elements.md) covers `tag`, `owner`, `domain`, `tone` and `status`.
