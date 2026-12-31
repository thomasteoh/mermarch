# Personal data, start to finish

A loyalty club's personal data followed from the join form to deletion, with classes, masks, rules, waivers, controls and who can read what.

Marquee Cinemas runs a loyalty club. Members scan a card when they buy a ticket, so the company knows who watched what. Programming wants to know which films suit which suburb. Marketing wants a mailing list. Neither needs to know that one person saw one film.

The brief:

- Know every place a name, email or card number ends up.
- Analysts work with visits and never with members.
- Exceptions are allowed when someone signs for them, and they run out.
- When a member leaves, their data goes within 30 days.

## Stage 1, a class follows the data

Mark a column once, where it's collected. The mark travels along `from` to every column built from it, until one says `masks`.

```{.mermarch .wide}
direction right
show columns
class pii "Personal data" { owner "Privacy lead" }

tills = source "Ticket sales" {
  card_no: string { class pii }
  film: string
}
raw = dataset "Raw visits" {
  card_no: string { from tills.card_no }
  film: string { from tills.film }
}
visits = dataset "Visits" {
  visitor: string { from raw.card_no; how "keyed hash"; masks pii }
  film: string { from raw.film }
}
```

Nobody wrote `class pii` on the raw table. It's there because of where the column came from.

## Stage 2, the whole club

The full file uses two classes. `pii` says who someone is. `habits` is what they watched, which is sensitive in a different way and is masked in a different place.

```{.mermarch .source file="privacy.mermarch"}
title "Marquee Cinemas loyalty club"
direction down
lines data, requests, operations

class pii "Personal data" { means "Says who someone is"; owner "Privacy lead" }
class habits "Viewing habits" { means "What someone watched"; owner "Privacy lead" }

member = person "Club member"

collect = group "Collected" {
  owner "Membership team"
  form = app "Join form" "Asks for consent"
  tills = source "Ticket sales" "Scanned cards" {
    card_no: string { class pii }
    film: string { class habits }
    sold_at: timestamp { watermark yes }
    spend: decimal(8, 2) { unit AUD }
  }
  members = database "Members" "Kept until they leave" {
    card_no: string key { class pii }
    name: string { class pii }
    email: string { class pii }
    postcode: string
    left_on: date { null "still a member" }
  }
}

lake = group "Warehouse" {
  owner "Data team"
  visits = dataset "Visits" "Kept 13 months" {
    tone silver; retention 395d
    visitor: string { from collect.tills.card_no; how "keyed hash, key changed yearly"; masks pii }
    film: string { from collect.tills.film }
    postcode: string { from collect.members.postcode }
    spend: decimal(8, 2) { unit AUD; from collect.tills.spend }
  }
  films = dataset "Films by suburb" "No group under 20" {
    tone gold
    postcode: string { from lake.visits.postcode }
    film: string { from lake.visits.film; how "counts of 20 or more"; masks habits }
    visits: int { from lake.visits.visitor; how "count" }
    spend: decimal(10, 2) { unit AUD; from lake.visits.spend; how "sum" }
  }
  mailing = dataset "Newsletter list" "Members who said yes" {
    tone gold; retention 30d
    email: string { from collect.members.email }
    name: string { from collect.members.name }
  }
}

use_it = group "Used for" {
  plan = report "What to show where" { owner "Programming" }
  news = system "Newsletter service" "Another company" { owner "Marketing" }
}
erase = job "Erase leavers" "Daily, within 30 days" { owner "Data team"; starts "04:00" }

shift = role "Data analysts"
desk = role "Membership desk"
mkt = role "Marketing"
ana = team "Data team"
staff = team "Membership team"
promo = team "Marketing team"

member -> collect.form
member -> collect.tills "Scans a card"
collect.form -[writes]-> collect.members
collect.tills -[data]-> lake.visits
collect.members -[data]-> lake.visits
lake.visits -[data]-> lake.films
collect.members -[data]-> lake.mailing "Consent is yes"
lake.films -[serves]-> use_it.plan
lake.mailing -[data]-> use_it.news "Weekly"
erase -[operations]-> collect.members
erase -[operations]-> lake.mailing

ana -[member_of]-> shift
staff -[member_of]-> desk
promo -[member_of]-> mkt
shift -[grants]-> lake.visits "read"
shift -[grants]-> lake.films "read"
desk -[grants]-> collect.members "read and change"
mkt -[grants]-> lake.films "read"
mkt -[grants]-> lake.mailing "read"

rule pii_in_gold "No personal data in gold" {
  for c in every column where c has pii and c.dataset.tone == gold
  says "{c} holds personal data in gold"
}
rule kept_too_long "Warehouse tables with personal data have a time limit" {
  for c in every column where c has pii and c.dataset is dataset
  needs c.dataset.retention
  says "{c} is personal, and its table has no `retention`"
}
waive pii_in_gold on lake.mailing.email {
  because "Members ticked the newsletter box, and the list is rebuilt weekly"
  by "Privacy lead"
  until "2027-06-30"
}
waive pii_in_gold on lake.mailing.name {
  because "Used in the greeting"
  by "Privacy lead"
  until "2027-06-30"
}

control c1 "Collect with consent" { framework "Club privacy promise"; clause "1"; owner "Membership team"; evidence collect.form }
control c2 "Mask before analysis" { framework "Club privacy promise"; clause "2"; owner "Data team"; evidence pii_in_gold }
control c3 "Delete on request" { framework "Club privacy promise"; clause "3"; owner "Data team"; evidence erase, kept_too_long }

view email "Where an email address goes" { trace collect.members.email down; show columns; direction right }
view habits "Where viewing habits go" { trace collect.tills.film down; show columns; direction right }
view who "Who can read what" { lines access; direction right }
view grid "Access as a grid" { as matrix; lines access }
```

```{.mermarch .drawing caption="Collection at the top, use at the bottom"}
include "privacy.mermarch"
```

The access lines are left out of this drawing with `lines`, and have views of their own below.

## Where an email address goes

```{.mermarch .drawing view=email caption="Downstream of collect.members.email"}
include "privacy.mermarch"
```

The newsletter list still says `pii`, and it leaves the company on the last line. That's the drawing to have open when someone asks what the newsletter service holds.

## Where viewing habits go

```{.mermarch .drawing view=habits caption="Downstream of collect.tills.film"}
include "privacy.mermarch"
```

The card number is hashed on the way into Visits, so `visitor` has no class. The film keeps its `habits` mark until the last table, where counts of 20 or more hide it.

Both masks are claims. A keyed hash can be undone by whoever has the key, and Mermarch can't judge that. It records who said so and shows it in the columns table:

```{.run .result}
mermarch table columns privacy.mermarch
```

## Rules, and exceptions to them

`pii_in_gold` fails for any personal column in a gold table. The newsletter list breaks it on purpose, so there are two waivers, each with a reason, a name and an end date. With those in place the file passes. The note says which boxes the default drawing leaves out, and it isn't a problem:

```{.run}
mermarch check privacy.mermarch --today 2026-12-26
```

Six months later, with nothing in the file changed:

```{.run status=1}
mermarch check privacy.mermarch --today 2027-07-01
```

An expired waiver brings the original problem back, so somebody has to look at it again. That's the difference between an exception and a hole.

## Who can read what

```{.mermarch .drawing view=who caption="Teams join roles, and roles are granted data"}
include "privacy.mermarch"
```

```{.run}
mermarch access privacy.mermarch lake.mailing
mermarch access privacy.mermarch lake.visits
```

The access review wants a table, and it's the same facts:

```{.run .result}
mermarch table access privacy.mermarch
```

Grant data to roles and not to people. `check` warns about a direct grant, because those are the ones left behind when somebody changes jobs.

## Controls and evidence

A control is a clause you have to meet, and evidence is a rule or an element that shows you do.

```{.run .result}
mermarch table controls privacy.mermarch
```

Waivers appear as gaps. The auditor would have found them anyway. A control with no evidence gets a warning:

```{.mermarch .fails}
include "privacy.mermarch"
control c4 "Tell members about a breach" { framework "Club privacy promise"; clause "4"; owner "Privacy lead" }
```

## Change one thing

Marketing asks for a birthday offers table, built from the members database, and it fails two rules:

```{.mermarch .fails today=2026-12-26}
include "privacy.mermarch"
offers = dataset "Birthday offers" {
  tone gold
  email: string { from collect.members.email }
  first_name: string { from collect.members.name }
}
```

Two rules object to each column: personal data in gold, and no time limit on the table. The fix isn't in the wording. Either the table takes a segment instead of a person, or someone signs a waiver and sets `retention`.

## Deletion

`erase` runs daily and touches the two places that hold names. Visits isn't on its list. It holds a hash whose key changes yearly, and its rows go after 13 months. If a lawyer disagrees, that's one more line in the file and one more job to build.

To find every place a leaver's details could be, ask the model:

```{.run}
mermarch trace privacy.mermarch collect.members.name down
```

## Variations to try

- Remove `masks pii` from `visitor` and run `check`. Then follow which reports it reaches.
- Add a class for children's accounts, with a rule that bans it from the newsletter service.
- Write a rule that every element fed personal data from another company's system needs a [contract](integration.md).
- Point an environment at a test copy and leave the members database out of it.
- Swap `retention 30d` for something longer than the promise, and write a rule that catches it.

## Limits

This is a model of what you intend. It doesn't scan your tables for personal data, it isn't legal advice, and no set of clauses comes with the tool.

## See also

- [Personal data](personal-data.md) covers classes and masks in detail.
- [Rules and waivers](rules.md) covers the rule language.
- [Access](access.md) covers roles and grants.
- [A lakehouse](lakehouse.md) follows columns for their numbers instead.
