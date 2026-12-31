# Values and loops

Name a value once, build elements from lists, and leave parts out with conditions. Every operator, function and kind of value is here.

A loop makes one thing for each item in a list. This makes three branches of a library:

```mermarch
let branches = ["central", "harbour", "hill"]

for b in branches {
  branch[b] = app "Desk, {b}"
}
catalogue = database "Catalogue"
branch[central] -> catalogue
```

Use loops when parts repeat because of a rule, such as one per branch. If there are two of something and always will be, writing it twice is easier to read.

## Values with let

`let name = value` gives a value a name. It can be text, a number, a list or a record, which is a set of named fields.

```{.mermarch .wide}
let region = "West"
let days = 30
let formats = ["Print", "Audio"]
let main = { id: "central", desks: 4 }

store = database "Loans, {region}" "Kept {days} days" { meta "db-loans-{main.id}" }
desk = app "Desks" "{main.desks} at {main.id}"
desk -> store
```

- Lists and records can go inside each other, and over several lines. A comma after the last item is fine.
- A `let` sees the ones above it. The rest of the block sees all of them, whatever the order.
- A name means one thing. Giving it a second value is an error, inside a block as well.
- Inside braces, it exists only there. In an included file, only in that file.

Giving a value twice in one place is an error:

```{.mermarch .fails}
let days = 30
let days = 60
store = database "Loans" "Kept {days} days"
```

## Putting values in text

`{name}` in quotes is replaced by the value, spaces inside the braces make no difference, and `{main.id}` reaches into a record. It works in labels, settings, quoted names and line labels.

The braces hold a name and nothing more. There's no sum, function or condition inside them. If you write one, it's shown as you typed it, with a warning. Work the value out first:

```mermarch
let branches = ["central", "harbour", "hill"]
let many = count(branches)
let names = join(branches, ", ")
all = group "{many} branches" { desk = app "Desks" "{names}" }
```

A list or a record can't go into text whole. Write `\{` when you want the brace itself.

### Without quotes

As a setting's value, a single word needs no quotes, and if it's the name of a value, you get the value. That's handy, and once in a while a surprise:

```{.mermarch .source}
let team = "Front desk"
a = app "Desk" { owner team }     # Front desk
b = app "Kiosk" { owner "team" }  # the word team
```

Words that a setting is limited to always mean themselves, so `status planned` is planned whatever a value is called.

A value can hold the name of an element, and an arrow or a setting that needs an element follows it. These two lines are the same as writing both arrows out:

```mermarch
till = app "Till"
web = app "Web shop"
orders = database "Orders"
for a in [till, web] { a -> orders }
```

What a value can't do is read another element's settings. `owner web.owner` is an error, because the answer would depend on the order of the lines. Put the owner in a `let` and use it in both places.

A kind can't be a value, so `x = k` always means a kind called `k`.

## Loops

`for name in list { ... }` runs its block once for each item. The list can be a value, a list written on the spot, or a `range`.

```mermarch
let branches = [
  { id: "central", name: "Central", desks: 2 },
  { id: "hill", name: "Hill Road", desks: 1 },
]
for b in branches {
  site[b.id] = group "{b.name}" {
    for n in range(1, b.desks) {
      desk[n] = app "Desk {n}"
    }
    server = compute "Server"
  }
}
```

### Names in a loop

Two elements in one place can't share a name, so a loop adds a key in brackets: `site[b.id]`. Use the key from outside to reach one of them, as in `site[central].desk[2]`. A key of two values has a comma, as in `shelf[floor, side]`.

Pick a key that will still be right in a year. `site[hill]` stays the same element when you add a branch above it, so comparisons, waivers and links keep working. A position in the list doesn't.

Each turn needs its own key, so a list that repeats an item is an error. So is using a whole record as the key. This loop has the first error:

```{.mermarch .fails}
for b in ["central", "hill", "central"] {
  site[b] = app "Desk, {b}"
}
```

You can also put the value in a quoted name: `"site {b}" = app`. Brackets are better, because they keep the name and the key apart.

### Leaving items out

`where` skips items that don't pass a test.

```mermarch
let branches = [
  { id: "central", kiosk: yes },
  { id: "harbour", kiosk: no },
  { id: "hill", kiosk: yes },
]
for b in branches where b.kiosk {
  kiosk[b.id] = app "Kiosk, {b.id}"
}
```

### Lines and other things in a loop

A loop can hold connections, settings, `row`, `if` and other loops. It can't hold definitions that belong to the whole file, such as kinds, rules or views.

```mermarch
direction right
let floors = ["ground", "first"]
gate = service "Gate"
for f in floors {
  scan[f] = app "Scanner, {f}"
  scan[f] -> gate "{f} floor"
}
```

## Conditions

`if` picks a block. `else if` and `else` are optional.

```mermarch
let desks = 12

desk = app "Desks" "{desks} in all"
if desks > 20 {
  store = database "Loans" "Three copies"
} else if desks > 5 {
  store = database "Loans" "Two copies"
} else {
  store = database "Loans"
}
desk -> store
```

### Operators

| Operator | True when | Example |
|---|---|---|
| `==`, `!=` | The values are the same, or aren't | `b.id != "hill"` |
| `<`, `<=`, `>`, `>=` | One is smaller or larger | `b.desks >= 2` |
| `has` | A list holds an item, or a record has a field | `b.formats has audio` |
| `and`, `or`, `not` | Both, either, or the opposite | `b.kiosk and not b.closed` |
| `( )` | Groups a test | `(a or b) and c` |

`and` is worked out before `or`. A field that's `yes` or `true` can stand alone as a test. So can any other field, and then it's true when it has something in it and isn't `no` or `false`.

[Rules](rules.md) and patterns have three more, because they run after everything is declared: `is` tests a kind, a relation such as `governed_by` tests a connection, and `every dataset` lists elements. You can't use those here.

### Text isn't a test

A bare word that isn't yes, no or a value can't be a test, and neither can a comparison of two such words. Both are errors, which catches a mistyped name:

```{.mermarch .fails}
let kiosk = yes
if kioks { k = app "Kiosk" }
desk = app "Desk"
```

## Numbers, sizes, times and dates

A value is compared by what it's worth and not by how it's written. `1h` equals `60m`, and `9` is less than `10`.

| Kind | Written | Notes |
|---|---|---|
| Number | `4`, `2.5` | No commas. `007` is a code, not a number |
| Length of time | `90s`, `45m`, `4h`, `30d`, `2w`, `7y`, `"1h 30m"`, `"6 months"` | `ms` works too. `m` is minutes. A month is 30 days and a year 365 |
| Size | `"40 GB"`, `"900 MB/day"` | `B`, `kB`, `MB`, `GB`, `TB`, `PB`, in thousands. A `/day` has to match on both sides |
| Date | `2026-12-26` | Year, month, day. Impossible dates are text |
| Time of day | `"05:00"` | 24 hours, two digits each. In quotes, because of the colon |
| Yes or no | `yes`, `no` | `true` and `false` are the same |
| Text | `"Hill Road"`, `hill` | One word needs no quotes. Can only be equal, not larger |

```mermarch
let keep = 7y
let holds = "1.2 TB"
let opened = 2026-03-01

if keep > 2000d { archive = storage "Archive" "Over 2000 days" }
if holds >= "900 GB" { large = storage "Large store" "{holds}" }
if opened < 2026-06-30 { audit = report "First year review" }
```

Comparing two values of different kinds is an error, because the answer would mean nothing:

```{.mermarch .fails}
let keep = 30d
if keep > 7 { archive = storage "Archive" }
desk = app "Desk"
```

There's no arithmetic. `n + 1` and `n-1` are errors, and so is a number below zero in a `let`. A design rarely needs sums, and leaving them out keeps every value where you can read it.

## Functions

| Function | Gives | Example |
|---|---|---|
| `count(list)` | How many items, or fields in a record | `count(["a", "b"])` is `2` |
| `range(n)` | The numbers from 1 to `n` | `range(3)` is `1, 2, 3` |
| `range(a, b)` | The numbers from `a` to `b`, both included | `range(0, 2)` is `0, 1, 2` |
| `join(list, by)` | Text, with `by` between the items | `join(["a", "b"], " and ")` is `a and b` |
| `replace(text, from, to)` | Text with every `from` changed | `replace("hill-road", "-", "_")` is `hill_road` |
| `lower(text)`, `upper(text)` | Text in one case | `upper("hill")` is `HILL` |

A range that goes down, such as `range(4, 2)`, is empty. Functions can go inside each other.

```mermarch
let names = ["Hill Road", "Harbour"]
for n in names {
  let id = lower(replace(n, " ", "-"))
  site[id] = compute "{n}" { meta "srv-{id}-01" }
}
```

A function that doesn't exist is an error:

```{.mermarch .fails}
let n = cuont(["a", "b"])
desk = app "Desk"
```

## Limits

Every file finishes, whatever's in it. There are no endless loops, no recursion, no clock and no random numbers, so the same file always makes the same drawing.

| Limit | At most |
|---|---|
| Elements in a model | 20,000 |
| Connections | 60,000 |
| Numbers in a range | 10,000 |
| Characters in a piece of text | 100,000 |
| Lists inside lists | 64 deep |
| Steps in all | 1,000,000, which only loops inside loops can reach |

## In practice

A library network from one list. Larger branches get a server of their own, and the rest share one.

```{.mermarch .wide}
title "Library network"
direction right
let branches = [
  { id: "central", name: "Central", desks: 6, open: 2019-02-01 },
  { id: "harbour", name: "Harbour", desks: 2, open: 2024-08-12 },
  { id: "hill", name: "Hill Road", desks: 1, open: 2026-05-04 },
]
let total = count(branches)

hub = group "Head office, serving {total} branches" {
  shared = compute "Shared server"
  catalogue = database "Catalogue"
  shared -[data]-> catalogue
}
for b in branches {
  site[b.id] = group "{b.name}" {
    desk = app "Desks" "{b.desks} in use"
    if b.desks > 5 {
      server = compute "Branch server" { meta "srv-{b.id}-01" }
      desk -> server
    }
    if b.open >= 2026-01-01 { tag "new" }
  }
  if b.desks > 5 {
    site[b.id].server -[data]-> hub.catalogue "Every hour"
  } else {
    site[b.id].desk -> hub.shared
  }
}
style tag "new" { fill "#EAF3E6"; key "Opened this year" }
```

## See also

- [Modules](modules.md) names a shape and reuses it.
- [Labels](labels.md) covers what text can hold.
- [Rules](rules.md) uses the same tests on a finished model.
- [Environments](environments.md) changes a design without conditions.
