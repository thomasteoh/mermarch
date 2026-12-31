# Requirements and decisions

Record what a system has to do, the ways to do it, and who chose which, and Mermarch keeps the three in step with the design.

A requirement is an element like any other. It carries values as well as words.

```mermarch
direction right
recover = requirement "Lose at most an hour of orders" { rpo 1h }
orders = database "Orders"
spare = database "Orders, second region" { status planned }
recover -[applies_to]-> orders -[data]-> spare
spare -[satisfies]-> recover
```

You can stop there. A drawing that says why the second database exists is worth having. The rest of this page goes further: the options that could meet a requirement, a decision between them, and a check that the decision still makes sense a year later.

## What you can record

| Kind | It's for | Its own settings |
|---|---|---|
| `requirement` | Something the system must do | `priority` (`must`, `should`, `could`, `wont`), `availability`, `latency`, `measure` |
| `constraint` | A limit nobody can move, such as a budget. It's a requirement too | The same |
| `goal` | What the organisation is after | `measure`, `target` |
| `capability` | Something the organisation can do, such as "Take orders" | |
| `risk` | What could go wrong | `likelihood`, `impact` (`low`, `medium`, `high`) |
| `decision` | A choice and its reason | `addresses`, `choose`, `over`, `because`, `decided` |

All of them, and every other element, also take `rto`, the longest it can be down, `rpo`, the most data it can lose, and `cost`, `region`, `version` and `retention`. `rto`, `rpo` and `retention` are lengths of time such as `4h` or `30d`, and can be compared.

Four relations join them to the design:

| Relation | From | To |
|---|---|---|
| `applies_to` | A requirement, goal or constraint | What it's about |
| `satisfies` | Anything | The requirement it meets |
| `realises` | An application | The capability it provides |
| `addresses` | A decision | What it settles. Write it as a setting, not a line |

```{.mermarch .wide}
direction down
sell = capability "Take orders online"
grow = goal "Double online sales" { measure "Orders a week"; target "4,000" }
fast = requirement "Pages load in a second" { latency 1s; priority must }
cap = constraint "Two people to run it"
loss = risk "Sold out on the first day" { likelihood medium; impact high }
site = app "Web shop"
cache = service "Page cache"
site -[realises]-> sell
fast -[applies_to]-> site
fast -[satisfies]-> grow
cache -[satisfies]-> fast
cap -[applies_to]-> site
site -> cache
```

A relation between the wrong things gets a warning. A typo in a value is an error:

```{.mermarch .fails}
fast = requirement "Pages load in a second" { latency "quick"; priority high }
```

## Write down the options

A `pattern` is a way to meet a requirement. It says when it applies, what it costs, and what it would add to the design.

Here's the start of a design, with one requirement.

```{.mermarch file="shop.mermarch"}
title "Web shop orders"
site = app "Web shop" { owner "Shop team" }
orders = database "Orders" { owner "Data team" }
stock = database "Stock" { owner "Data team" }
site -[writes]-> orders
site -[reads]-> stock
recover = requirement "Lose at most an hour of orders" { rpo 1h }
recover -[applies_to]-> orders
```

And two patterns that could meet it:

```{.mermarch .part file="patterns.mermarch"}
pattern second_copy "Live copy in another region" {
  for r in every requirement where r.rpo <= 1h
  for d in r.applies_to where d is database
  cost medium
  downside "Storage costs double"
  make {
    spare[d] = database "Copy of {d.label}" { owner d.owner; region "Second region" }
    d -[data]-> spare[d] "Within minutes"
    spare[d] -[satisfies]-> r
  }
}
pattern snapshots "Hourly snapshots" {
  for r in every requirement where r.rpo >= 1h
  for d in r.applies_to where d is database
  cost low
  downside "Restoring takes half a day"
  make {
    snap[d] = storage "Snapshots of {d.label}" { owner d.owner; retention 14d }
    d -[data]-> snap[d] "Every hour"
    snap[d] -[satisfies]-> r
  }
}
```

| In a pattern | What it does |
|---|---|
| `for x in ...` | What to look for. Several lines work through every combination. At least one is needed |
| `where ...` | Which of them count |
| `cost`, `downside` | Words shown when someone has to choose |
| `make { }` | What it adds. Anything a model can hold, using the names from `for` |

`every KIND` lists everything of a kind, and `r.applies_to` follows a line. [Rules](rules.md) use the same words, and that page lists them all.

Each match makes its own elements, so give them a name with the match in it, such as `spare[d]`. Three databases then get three copies with names that stay put.

A pattern makes nothing until someone chooses it, even when it's the only one that fits. A tool that added a second database by itself would be adding a bill by itself.

## An open choice

With patterns that fit and no decision, `mermarch check` fails and says what's to be chosen, with the costs:

```{.mermarch .fails}
include "shop.mermarch"
include "patterns.mermarch"
```

It still draws. The choice appears as a planned decision, so nobody in the review can miss it.

```{.mermarch caption="Nobody has chosen yet"}
include "shop.mermarch"
include "patterns.mermarch"
```

## Decide

A `decision` says what it addresses, what was chosen, and why.

```{.mermarch file="decided.mermarch" caption="With the decision made"}
include "shop.mermarch"
include "patterns.mermarch"
adr1 = decision "Keep a live copy of orders" {
  addresses recover
  choose second_copy
  over snapshots
  because "A restore from snapshots took five hours in the March test"
  decided 2026-04-14
}
```

The database "Copy of Orders" is now in the model. Nobody typed it. It takes part in lineage, rules, tables and every view like anything else.

| Setting | What it says |
|---|---|
| `addresses` | The requirements, elements or columns this is about. Separate several with commas |
| `choose` | A pattern's name, or an option in words |
| `over` | What was turned down, the same way |
| `because` | The reason, in quotes |
| `decided` | A date |

Record what you turned down. Six months on, "why didn't we use snapshots?" is asked more often than "why did we do this?".

### Options in words

Not every choice adds something to the design. Put an option in quotes, in a few words, and it needs no pattern.

```mermarch
direction right
pay = system "Card payments"
site = app "Web shop"
site -> pay
adr2 = decision "Pay a provider to take cards" {
  addresses pay
  choose "Hosted card page"
  over "Our own card form"
  because "Card numbers never reach our servers"
}
```

One word on its own is taken for a pattern's name, so a typo is an error:

```{.mermarch .fails}
include "shop.mermarch"
include "patterns.mermarch"
adr1 = decision "Keep a live copy" { addresses recover; choose second_copi }
```

It's an error for two decisions to disagree about a pattern:

```{.mermarch .fails}
orders = database "Orders"
recover = requirement "Lose at most an hour of orders" { rpo 1h }
recover -[applies_to]-> orders
include "patterns.mermarch"
adr1 = decision "Keep a live copy" { addresses recover; choose second_copy }
adr3 = decision "Keep costs down" { addresses recover; choose snapshots; over second_copy }
```

Options in words aren't compared like this. Mermarch can't tell whether two phrases mean the same thing.

A decision that addresses something and chooses nothing is still open. It's an error until someone settles it, which makes it a good way to write down who's thinking about what:

```{.mermarch .fails}
include "shop.mermarch"
include "patterns.mermarch"
adr1 = decision "How to protect orders" { addresses recover; owner "Data team" }
```

## When the ground shifts

Say the shop relaxes the requirement from one hour to a day. The live copy was chosen for a one-hour limit, and its pattern no longer applies. The decision is stale, and the check fails:

```{.mermarch .fails}
site = app "Web shop"
orders = database "Orders"
site -[writes]-> orders
recover = requirement "Lose at most a day of orders" { rpo 24h }
recover -[applies_to]-> orders
include "patterns.mermarch"
adr1 = decision "Keep a live copy of orders" { addresses recover; choose second_copy; because "The March test" }
```

The copy goes from the drawing at the same time, because nothing makes it now. Someone chooses again: `snapshots` fits, and costs less.

The same happens if someone moves the orders to a file store, so there's no database for the pattern to match, or if an [environment](environments.md) leaves out what the decision addresses. This is what a folder of decision records can't do. They stay as they were written while the system moves on.

## Ask why something is there

`mermarch why` lists the reasons behind an element, nearest first.

```{.run}
mermarch why decided.mermarch "spare[orders]"
```

Asked about a platform, it goes through what runs on it: a compute platform is there for the apps on it, and they're there for a capability. A view shows the same as a drawing.

```{.mermarch caption="why spare[orders]"}
include "decided.mermarch"
why spare[orders]
```

`mermarch explain` answers a narrower question: what put this in the file? It names the line, module or pattern, then the decision and the requirement.

```{.run}
mermarch explain decided.mermarch "spare[orders]"
mermarch explain decided.mermarch site
```

Quote a name with square brackets in it, or your shell may take them for its own.

## Take over from a pattern

A pattern's elements can't be changed one at a time, because they're made afresh each time. When one of them needs to differ, `mermarch eject` writes what the pattern made as ordinary source.

```{.run}
mermarch eject decided.mermarch second_copy
```

Paste that into the file, take the pattern out, and change it as you like. The decision has to change too, since the pattern it chose has gone: put the choice in words. After that a change to the requirement no longer reaches these elements, so eject when you must, and not by habit.

`extend` doesn't reach what a pattern made, so this is an error:

```{.mermarch .fails}
include "decided.mermarch"
extend spare[orders] { tag "critical" }
```

If every copy should have the tag, put it in the pattern's `make` and stay with the pattern.

## The register

```{.run .result}
mermarch table requirements decided.mermarch
```

"Met by" comes from `satisfies`, "Decided by" from decisions that have chosen something, and "Gaps" lists requirements that nothing meets, that apply to nothing, or whose answer isn't live yet.

A rule can insist on it. Here, every requirement has to have a decision, and one fails:

```{.mermarch .fails}
include "decided.mermarch"
quick = requirement "Checkout in under two seconds" { latency 2s }
quick -[applies_to]-> site
rule settled "Every requirement has a decision" {
  for r in every requirement
  needs r addressed_by decision
  says "nobody has decided how to meet {r.label}"
}
```

## Limits

- A pattern sees only what people wrote, and never what another pattern made. The order of patterns can't matter, and one can't set off another.
- `satisfies` is a claim. Mermarch doesn't work out whether the copy is within an hour.
- Costs are words. Nothing adds them up.
- One decision settles a pattern for all it addresses. To choose differently for two databases, write a decision for each, and have it address the database.

## See also

- [Rules and controls](rules.md): the words for `for`, `where` and `needs`.
- [Environments](environments.md): the same design with and without the second region.
- [Two regions](two-regions.md): a worked example of recovery requirements.
- [Tables](tables.md): the register in a document.
