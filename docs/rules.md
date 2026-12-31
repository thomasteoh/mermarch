# Rules and controls

Write down what every design has to follow, and Mermarch checks it each time the file changes.

A rule says what to look at, what must be true, and what to tell the person who broke it. One of these databases fails it:

```{.mermarch .fails}
orders = database "Orders" { owner "Shop team" }
stock = database "Stock"
rule owned "Every database has an owner" {
  for d in every database
  needs d.owner
  says "{d.label} has no owner"
}
```

Set the owner of the stock database and the message goes. Rules run in every command, and one that's broken makes `mermarch check` fail, which is how you stop a change in [CI](ci.md). A broken rule doesn't stop the drawing. You still want to see what's wrong.

## The parts of a rule

| Line | What it does |
|---|---|
| `for x in ...` | What to look at, and a name for each one |
| `where ...` | On the end of a `for` line, which ones count |
| `needs ...` | What must be true. Write several and each is checked |
| `says "..."` | The message, with values in `{ }`. Without it, Mermarch uses the rule's title |
| `severity warning` | Warn, and let `check` pass. The other choice is `error`, which it is if you don't say |

At least one `for` is needed. Leave out `needs` and every match is a problem, which suits "never do this". This rule has `severity warning`, so a match is a warning and not an error:

```{.mermarch .fails}
site = app "Web shop"
books = database "Accounts"
site -[reads]-> books
rule no_books "Apps go through the finance service, not to its database" {
  for a in every app
  for d in a.reads where d is database
  severity warning
}
```

`mermarch check --strict` turns warnings into errors. A new rule on an old design finds a lot on its first day, so start it as a warning and drop the `severity` line once the list is short.

The braces in a message take a value such as `{d.label}` or `{c.dataset.owner}`. A function call in there, such as `{count(d.reads)}`, comes out as it's typed.

## What to look at

| Write | And you get |
|---|---|
| `every database` | Every element of that kind, and of kinds built on it |
| `every any` | Every element, whatever its kind |
| `every column` | Every column of every dataset |
| `every entity` | Every [entity](concepts.md), such as Customer |
| `d.columns` | The columns of one dataset |
| `d.entities` | The entities that its columns stand for |
| `e.tables` | The elements that hold an entity |
| `d.reads`, `r.applies_to` | What a line of that kind goes to |
| `d.read_by`, `d.governed_by` | The same line, from the other end |
| `[web, core.api]` | The elements you name |
| `core.inside` | What a container holds |

A plain arrow, `->`, has no kind, so a rule can't look for it. Write `-[calls]->` or another kind from [Connections](connections.md) on the lines your rules care about.

Without quotes, a name in a rule is an element, so `[web, api]` is two elements and `d != core.trips` leaves one out. Write the whole path, as you would anywhere else. A name that isn't there is an error:

```{.mermarch .fails}
core = group "Core" { trips = database "Trips" }
logs = database "Logs"
rule owned "Every database but one has an owner" {
  for d in every database where d != trips
  needs d.owner
}
```

Two `for` lines work through every combination, and the second can use the first's name. This one checks gold tables for personal data, and fails because it finds some:

```{.mermarch .fails}
class pii "Personal data"
members = dataset "Loyalty members" {
  email: string { class pii }
}
gold = dataset "Visits by member" {
  tone gold
  contact: string { from members.email }
  visits: int { from none }
}
rule masked "No personal data in gold" {
  for d in every dataset where d.tone == gold
  for c in d.columns where c has pii
  says "{c.path} is personal data in a gold table"
}
```

Nobody marked `contact` as personal. The class came down the lineage, and a column that masks it wouldn't be caught. [Personal data](personal-data.md) has more on that.

### Entities

A rule can hold the business's own ideas to a standard. This one asks for an owner before anyone builds a table, and `visit` fails it:

```{.mermarch .fails}
entity member "Member" { means "Anyone with a loyalty card"; owner "Marketing" }
entity visit "Visit" { means "One trip through the door" }
member -[makes "one to many"]-> visit
rule agreed "Every entity has an owner" {
  for e in every entity
  needs e.owner and e.means
  says "{e.label} has nobody to say what it means"
}
```

`waive agreed on visit { ... }` works as it does for elements. An element called `visit` would come first.

## What you can test

| Test | True when |
|---|---|
| `d.owner` | It's set |
| `not d.owner` | It isn't |
| `d.status == live`, `!=` | It's this, or it's anything but. An element with no status is `live` |
| `d.version >= "1.10"` | Versions compare part by part, so 1.10 comes after 1.9 |
| `r.rpo <= 1h`, `<`, `>`, `>=` | Numbers, sizes, lengths of time and dates, each compared as what it is |
| `d has pii` | It has that tag, class, setting or column |
| `d.tags has "critical"`, `d.columns has email` | The list holds it, or holds a column with that name |
| `d is database` | It's that kind, or built on it |
| `d == core.trips` | It's that element |
| `d governed_by policy` | It has a line of that kind to that element, or to something of that kind. A line to or from a container counts for everything in it |
| `count(d.columns) > 0` | `count`, `lower`, `upper`, `replace` and `join` work here |
| `a and b`, `a or b`, `( )` | As you'd expect |

A setting that isn't there compares as false. `d.rpo <= 1h` is false for a database with no `rpo`, and so is `d.rpo > 1h`. Only `!=` is true, except that a missing setting equals `""`. When you want to catch the ones with nothing set, test for that first: `needs d.rpo and d.rpo <= 1h`.

An element has these facts, and any setting its kind has: `name`, `label`, `path`, `kind`, `detail`, `meta`, `product`, `owner`, `domain`, `layer`, `tone`, `status`, `tags`, `class`, `icon`, `tip`, `parent`, `inside`, `columns`, `grain`, `unit`, `formula` and `means`.

A column has `name`, `label`, `path`, `dataset`, `type`, `key`, `unit`, `means`, `note`, `entity`, `null`, `values`, `balance`, `watermark`, `how`, `class` and `masks`.

An entity has `name`, `label`, `means`, `owner`, `domain`, `key`, `parent`, `related` and `tables`. `related` is every entity it has a relationship with, either way round.

`yes` and `true` are the same answer, and so are `no` and `false`. A status, tone, layer or `one_of` property can only be one of its words, so a rule that compares it with any other word, such as `d.tone == glod`, is an error.

Leave off the name and the word means something else, so that's an error:

```{.mermarch .fails}
orders = database "Orders"
rule owned "Every database has an owner" {
  for d in every database
  needs owner
}
```

A rule in the drawing's own file gets a warning when its first `for` line matches nothing, because it passes without checking anything:

```{.mermarch .fails}
orders = dataset "Orders"
rule owned "Every database has an owner" { for d in every database; needs d.owner }
```

Only `every` gets this. There's no warning when a rule without `needs` finds nothing to complain about, when the rule comes from an included file, or when the file has environments, since one may add what the rule is for.

A rule is read in full before it runs, so a mistake shows up even when nothing matches yet. A class, tag or setting that nothing has gets a warning, because `c has pi` would quietly pass every column:

```{.mermarch .fails}
class pii "Personal data"
members = dataset "Members" { tone gold; email: string { class pii } }
rule masked "No personal data in gold" {
  for c in every column where c has pi and c.dataset.tone == gold
}
```

A kind that doesn't exist is an error too. The kind for anything at all is `any`, so `element` is an error:

```{.mermarch .fails}
orders = database "Orders"
rule owned "Every database has an owner" { for d in every element; needs d.owner }
```

## A library to start from

A bakery chain keeps its rules in one file, and every design includes it. Take the ones you need.

```{.mermarch .part file="rules.mermarch"}
class pii "Personal data"
term takings "Takings" { means "Money through the till, tax included" }
rule owned "Everything that runs has an owner" {
  for e in every any where e is app or e is service or e is database or e is dataset
  needs e.owner
  says "{e.label} has no owner"
}
rule described "Gold tables say what a row is" {
  for d in every dataset where d.tone == gold
  needs d.grain
  says "{d.label} doesn't say what one row is, so give it a grain"
}
rule explained "Gold columns say what they mean" {
  for d in every dataset where d.tone == gold
  for c in d.columns
  needs c.means
  says "{c.path} has no meaning written down"
  severity warning
}
rule masked "No personal data in gold" {
  for d in every dataset where d.tone == gold
  for c in d.columns where c has pii
  says "{c.path} is personal data in a gold table"
}
rule kept "Personal data has a time limit" {
  for d in every database where d has pii
  needs d.retention and d.retention <= 730d
  says "{d.label} holds personal data and needs a retention of two years or less"
}
rule front_door "People come in through the gateway" {
  for p in every person
  for t in p.calls
  needs t is gateway or t is app
  says "{p.label} goes straight to {t.label}"
}
rule own_data "A database has one writer" {
  for d in every database
  needs count(d.written_by) <= 1
  says "more than one thing writes to {d.label}"
}
rule watched "Critical systems are monitored" {
  for e in every any where e.tags has "critical"
  needs e monitored_by monitor
  says "{e.label} is critical and nothing monitors it"
}
rule backed_up "Databases say how they're backed up" {
  for d in every database
  needs d.backup
  says "{d.label} has no backup"
  severity warning
}
rule no_dead_ends "Nothing live leans on something retired" {
  for e in every any
  for t in e.calls where t has retired
  says "{e.label} still uses {t.label}, which is retired"
}
rule decided "Every requirement has a decision" {
  for r in every requirement
  needs r addressed_by decision
  says "nobody has decided how to meet {r.label}"
  severity warning
}
```

Here's a design that breaks every one of them:

```{.mermarch .wide file="bakery.mermarch" caption="The bakery's ordering system"}
include "rules.mermarch"
direction right
baker = person "Shop manager"
till = app "Till" { owner "Shops team"; tag "critical" }
web = app "Order ahead"
loyalty = database "Loyalty" { owner "Shops team"; class pii; retention 3650d }
fax = service "Fax gateway" { owner "Shops team"; tag "retired" }
sales = dataset "Daily sales" {
  tone gold; owner "Data team"
  shop: string { from none }
  member: string { class pii; from loyalty }
  total: decimal(18, 2) { means takings; unit AUD; from none }
}
fast = requirement "Orders ready in 10 minutes"
fast -[applies_to]-> web
baker -[calls]-> till
baker -[calls]-> loyalty
till -[writes]-> loyalty
web -[writes]-> loyalty
web -[calls]-> fax
loyalty -[data]-> sales
```

```{.run status=1}
mermarch check bakery.mermarch
```

Keep each rule short enough to argue about. A rule that tests five things gives a message about one of them, and people waive the lot.

## Agree an exception

Some designs break a rule for a good reason. A `waive` line says so, with who agreed and when it ends.

```{.mermarch .source file="waived.mermarch" today=2026-12-26}
orders = database "Orders" { owner "Shop team" }
old = database "Old orders"
rule owned "Every database has an owner" { for d in every database; needs d.owner; says "{d.label} has no owner" }
waive owned on old {
  because "It's switched off in March, when the last report moves"
  by "Head of data"
  until "2027-03-31"
}
```

| Part | What it's for |
|---|---|
| `waive RULE on ELEMENT` | One rule, for one element or one column. On a container, it covers problems about anything inside |
| `because` | The reason |
| `by` | Who agreed |
| `until` | The last day it counts |

A problem is about what the first `for` line matched. If a rule has a second one, such as `for r in d.granted_to`, a waiver on a container of roles doesn't excuse the datasets they reach. Name the role itself, or the dataset.

All three are needed, since an exception with no end is a rule change nobody admitted to. Leaving one out is an error:

```{.mermarch .fails}
old = database "Old orders"
rule owned "Every database has an owner" { for d in every database; needs d.owner }
waive owned on old { because "It's going soon" }
```

When the date passes, the check fails again. Nobody has to remember. `--today` lets you see that ahead of time:

```{.run}
mermarch check waived.mermarch --today 2027-03-31
```

```{.run status=1}
mermarch check waived.mermarch --today 2027-04-01
```

Without `--today` Mermarch uses today's date in UTC. A waiver that's no longer needed gets a warning, so the list doesn't fill with old ones:

```{.mermarch .fails today=2026-12-26}
old = database "Old orders" { owner "Data team" }
rule owned "Every database has an owner" { for d in every database; needs d.owner }
waive owned on old { because "It's going soon"; by "Head of data"; until "2027-03-31" }
```

## Controls: show an auditor

A `control` joins a clause of a standard, or of your own policy, to what proves it: rules, and elements of the design.

```{.mermarch .source file="controls.mermarch" today=2026-12-26}
include "waived.mermarch"
watch = monitor "Uptime alerts" { owner "Shop team" }
vault = secret "Key vault" { status planned }
control c1 "Someone is responsible for every store" {
  framework "House policy"; clause "2.1"; owner "Head of data"
  evidence owned
}
control c2 "Faults are noticed" {
  framework "House policy"; clause "4.3"; owner "Shop team"
  evidence watch
}
control c3 "Keys are kept apart" {
  framework "House policy"; clause "5.1"; owner "Shop team"
  evidence vault
}
```

| Setting | What it says |
|---|---|
| `framework`, `clause` | Which document, and where in it |
| `owner` | Who answers for it |
| `evidence` | The names of rules and elements, with commas between |

The table is the register. The gaps come from the model: a rule that's broken, a rule that's waived and until when, or evidence that's planned.

```{.run .result}
mermarch table controls controls.mermarch --today 2026-12-26
```

A control with no evidence stays in the table with "No evidence" beside it, and `check` warns about it:

```{.mermarch .fails}
control c4 "Suppliers are reviewed" { framework "House policy"; clause "6.2" }
```

No standard comes with Mermarch. Type in the clauses that apply to you, and keep them in a file your designs include.

## Limits

- Rules check what's written down. A design that passes can still be deployed wrongly.
- Evidence is a pointer, and whether it's enough is up to the auditor.
- A rule can't go inside an [environment](environments.md). It covers them all, but `mermarch check` looks at the design without one unless you add `--env NAME`. Check each environment you care about.
- A waiver covers an element or a column. To leave a whole group of things out, use `where` in the rule.

## See also

- [Requirements and decisions](requirements.md): patterns use the same `for` lines.
- [Access](access.md): rules about who can read what.
- [Personal data](personal-data.md): classes and masks.
- [Continuous integration](ci.md): run the check on every change.
