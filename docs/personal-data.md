# Personal data

A class such as `pii` marks sensitive data where it enters, and Mermarch works out everywhere it ends up.

Define the class once, then put it on a column.

```mermarch
show columns
class pii "Personal data"
cards = dataset "Library cards" {
  card_no: string key
  email: string { class pii }
}
notices = dataset "Overdue notices" {
  send_to: string { from cards.email }
  sent_at: timestamp { from none }
}
cards -[data]-> notices
```

Nobody wrote `pii` on `notices.send_to`. It's there because the column comes from one that has it. That's the point: people remember to mark the table they're designing, and forget the copy three steps downstream.

## Define classes

`class NAME "Label" { }` goes at the top level. It can hold `means` and `owner`.

```{.mermarch .part}
class pii "Personal data" { means "Anything about a person we could name"; owner "Privacy officer" }
class children "Children's data" { owner "Privacy officer" }
class commercial "Commercial in confidence" { owner "Legal" }
```

Make as many as you have different rules for, and no more. The names are yours. Nothing in Mermarch treats `pii` as special, and no class comes with it.

A class can go on:

- a column, `email: string { class pii }`, or several at once, `{ class pii, children }`
- an element, `class pii` in its braces, which covers every column and everything in it. Marking one of its columns as well changes nothing for the others, and only `masks` takes it off a column
- a [type](data.md#types), so every column of that type has it, along with any class of its own

A class you haven't defined is an error, so a typo can't hide anything:

```{.mermarch .fails}
class pii "Personal data"
cards = dataset "Library cards" { email: string { class pi } }
```

## How a class travels

This library's design is used for the rest of the page.

```{.mermarch file="library.mermarch"}
title "Loans and reminders"
class pii "Personal data" { owner "Privacy officer" }

desk = source "Loans desk" {
  members = dataset "Members" {
    member_id: string key
    email: string { class pii }
    birth_year: int { class pii }
    branch: string
  }
}
load = pipeline "Nightly load"
clean = dataset "Clean members" {
  tone silver
  member_id: string key { from desk.members.member_id }
  email: string { from desk.members.email }
  member_hash: string { from desk.members.email; how "sha256 with a secret"; masks pii }
  branch: string { from desk.members.branch }
}
loans = dataset "Loans by member" {
  tone gold
  member: string { from clean.member_hash }
  contact: string { from clean.email }
  branch: string { from clean.branch }
}
mailer = system "Email service"
board = report "Branch report"
desk.members -[data]-> load -[writes]-> clean -[data]-> loans
loans -[data]-> mailer
loans -[serves]-> board
```

A class follows [lineage](lineage.md):

- Along `from`, from column to column.
- Along lines that carry data, to elements that don't say what columns they have. The mailer and the report above list no columns, so all Mermarch knows is that they read a dataset with personal data in it.
- To the dataset, when any of its columns has it.
- Not along plain arrows, `grants` or `runs_on`, because data doesn't move along those.

Several classes travel separately. One can stop where another goes on.

## Masks

`masks pii` on a column says that whatever arrives, it isn't personal data any more. `member_hash` above has it, so `loans.member` is clear, while `loans.contact`, which comes from the plain email, isn't.

Say what makes that true in `how`. The two go into the table of columns together, where a privacy officer can read them.

One column can't have a class and mask it too, so that's an error.

A mask stops only the classes it names. Here a card number is hidden, and the row still tells you about a child:

```mermarch
show columns
class pii "Personal data"
class children "Children's data"
cards = dataset "Junior cards" {
  card_no: string { class pii, children }
}
visits = dataset "Visits" {
  card: string { from cards.card_no; how "tokenised"; masks pii }
}
cards -[data]-> visits
```

## Find where it ends up

Ask for the table of columns. The last column has every class, and says which were worked out.

```{.run .result}
mermarch table columns library.mermarch
```

`mermarch explain` says how a class got to an element, step by step.

```{.run}
mermarch explain library.mermarch loans
mermarch explain library.mermarch mailer
```

`mermarch trace` with `down` goes the other way, from one sensitive column to everything it reaches.

```{.run}
mermarch trace library.mermarch desk.members.email down
```

And a view draws it. Keep one in the file and it's there for every review.

```{.mermarch caption="Everywhere a member's email goes"}
include "library.mermarch"
trace desk.members.email down
show columns
```

## Make a rule about it

A list tells you where personal data is. A [rule](rules.md) says where it mustn't be, and fails the check when it gets there. `c has pii` is true whether someone wrote the class or Mermarch worked it out. This design fails, and nobody wrote `pii` on the column it names:

```{.mermarch .fails}
include "library.mermarch"
rule no_pii_in_gold "No personal data in gold" {
  for c in every column where c has pii and c.dataset.tone == gold
  says "{c} holds personal data in gold"
}
```

Two more that earn their keep: data that leaves for another company, and masks with no explanation. The library fails the first:

```{.mermarch .fails}
include "library.mermarch"
rule no_pii_outside "Personal data stays with us" {
  for s in every system where s has pii
  says "{s.label} receives personal data"
}
rule say_how "A mask says how" {
  for c in every column where count(c.masks) > 0
  needs c.how
  says "{c} masks something and doesn't say how"
}
```

The second rule finds nothing here, because `member_hash` says how. If the mailer needs the address, that's a decision for a person: [waive the rule](rules.md) for that one element, with a reason, a name and an end date.

To fix it instead, stop taking the email into gold. Change one line, and the class goes with it:

```{.mermarch caption="The contact column now holds a hash, and nothing after it has the class"}
show columns
class pii "Personal data"
members = dataset "Members" {
  member_id: string key
  email: string { class pii }
}
loans = dataset "Loans by member" {
  tone gold
  contact: string { from members.email; how "sha256 with a secret"; masks pii }
}
board = report "Branch report"
members -[data]-> loans -[serves]-> board
```

## When lineage is coarse

A column that doesn't say `from` could come from anything that arrives, so it gets every class that arrives.

```{.mermarch file="coarse.mermarch"}
show columns
class pii "Personal data"
members = dataset "Members" {
  email: string { class pii }
  branch: string
}
counts = dataset "Members by branch" {
  branch: string
  members: int
}
members -[data]-> counts
```

Both columns of `counts` are marked, though neither holds an email address. Mermarch won't guess in your favour. Say where they come from and the marks go:

```mermarch
show columns
class pii "Personal data"
members = dataset "Members" {
  email: string { class pii }
  branch: string
}
counts = dataset "Members by branch" {
  branch: string { from members.branch }
  members: int { from none; how "count of rows" }
}
members -[data]-> counts
```

`from none` is right for a count, a load time or a constant: something the pipeline makes. It isn't a way to quieten the check on a column that does carry someone's data.

The table of columns is then a list of work. Every row that says `(inferred)` and has a dash under "Comes from" is a column somebody should look at.

## What it can't do

- It believes you. A mask is a claim by whoever wrote it. A hash of an email address can often be reversed by hashing a list of addresses, and Mermarch can't tell a good one from a bad one.
- It doesn't scan data. A free-text column full of names is unmarked until someone marks it.
- It doesn't see combinations. A branch, a birth year and a job title can point to one person when none of them does alone. Put a class on the dataset when the rows together are sensitive.
- It checks the design and not the running system. For that you need the platform's own scanning, and this to say what it should find.

It isn't legal advice either. Whether something counts as personal data is a decision for people who know your obligations.

## See also

- [Lineage](lineage.md): how data is followed, and what `coarse` means.
- [Rules and controls](rules.md): waivers, and evidence for an auditor.
- [Access](access.md): who can read the data that has a class.
- [Privacy](privacy.md): a worked example of a whole privacy review.
