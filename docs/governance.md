# Governance

Requirements, decisions, rules, exceptions, controls and access live in the same file as the design, so a check can compare them.

Most teams keep these in a document, a spreadsheet and somebody's memory. Each is right on the day it's written. When they sit beside the design, `mermarch check` reads all of them on every change and says which ones no longer agree.

This page follows one system all the way through. Each part links to the page with the details.

## The system

A freight firm tracks its trucks. Positions come in from the trucks, get cleaned, and end up in a table that customers and planners read.

```{.mermarch file="tracking.mermarch"}
title "Delivery tracking"
class pii "Personal data" { owner "Privacy officer" }

trucks = source "Truck computers" {
  owner "Fleet"
  pings = dataset "Positions" {
    truck: string key
    seen_at: timestamp key
    driver: string { class pii }
    place: string
  }
}
clean = dataset "Clean positions" {
  tone silver; owner "Data team"
  truck: string key { from trucks.pings.truck }
  driver: string { from trucks.pings.driver }
  place: string { from trucks.pings.place }
}
eta = dataset "Arrival times" {
  tone gold; owner "Data team"
  truck: string key { from clean.truck }
  arrives: timestamp { from trucks.pings.seen_at, clean.place; how "last position and route" }
}
portal = app "Customer portal" { owner "Customer team" }

trucks.pings -[data]-> clean -[data]-> eta
eta -[serves]-> portal
```

It's a normal design with columns and [lineage](lineage.md). Nothing in it says why it's this way or what it has to live up to.

## Say what it must do, and what was decided

A `requirement` holds the number the business cares about. A `pattern` is one way to meet it, and a `decision` picks a pattern and says why.

```{.mermarch .wide file="decisions.mermarch"}
include "tracking.mermarch"
fresh = requirement "Lose at most an hour of arrivals" { rpo 1h; priority must }
fresh -[applies_to]-> eta

pattern second_copy "Copy in another region" {
  for r in every requirement where r.rpo <= 1h
  for d in r.applies_to where d is dataset
  cost medium
  downside "Storage costs double"
  make {
    spare[d] = dataset "Copy of {d.label}" { owner d.owner }
    d -[data]-> spare[d]
    spare[d] -[satisfies]-> r
  }
}
adr1 = decision "Keep a second copy of arrival times" {
  addresses fresh
  choose second_copy
  over "Work them out again from raw positions"
  because "Working out one day again took six hours"
}
```

The copy is in the drawing because of the decision. Take the decision out and the check asks for one. Relax the requirement and it says the decision is out of date. Ask why the copy is there and the answer comes back in one command:

```{.run}
mermarch why decisions.mermarch "spare[eta]"
```

[Requirements and decisions](requirements.md) covers patterns, stale decisions and choices that aren't patterns.

## Set the rules, and agree the exceptions

A `rule` is something every design has to follow. A `waive` is an exception with a reason, a name and an end date.

```{.mermarch .source file="rules.mermarch" today=2026-12-26}
include "decisions.mermarch"

rule owned "Everything has an owner" {
  for d in every dataset
  needs d.owner
  says "{d.label} has no owner"
}
rule pii_stops "Personal data stops at raw" {
  for c in every column where c has pii and c.dataset.tone
  says "{c.path} still has personal data"
}
waive pii_stops on clean.driver {
  because "Fatigue checks need the driver until the new rosters start"
  by "Privacy officer"
  until "2027-02-28"
}
```

Nobody marked `clean.driver` as personal data. The class was put on the column where it enters, and it followed the lineage. The waiver lets this one through, for now:

```{.run}
mermarch check rules.mermarch --today 2026-12-26
```

On 1 March the same file fails, with nobody touching it:

```{.run status=1}
mermarch check rules.mermarch --today 2027-03-01
```

[Rules and controls](rules.md) has the whole rule language and a set of rules to copy. [Personal data](personal-data.md) shows how classes travel and where masks fit.

## Say who can read it

People join roles, and roles are granted data.

```{.mermarch .wide file="access.mermarch" view=readers caption="view readers"}
direction right
include "rules.mermarch"
planner = person "Route planner"
support = team "Customer support"
readers = role "Arrival readers"
planner -[member_of]-> readers
support -[member_of]-> readers
readers -[grants]-> eta "Read only"
view readers "Who reads arrival times" { only planner, support, readers, eta }
```

```{.run}
mermarch access access.mermarch eta --today 2026-12-26
```

[Access](access.md) covers roles inside roles, grants on folders, and the two warnings that need no rule.

## Show it to an auditor

A `control` ties a clause to the rules and elements that prove it.

```{.mermarch .source file="governed-tracking.mermarch" today=2026-12-26}
include "access.mermarch"
control p1 "Personal data is kept to where it's needed" {
  framework "Privacy policy"; clause "3.2"; owner "Privacy officer"
  evidence pii_stops
}
control p2 "Someone answers for every table" {
  framework "Data policy"; clause "1.1"; owner "Data team"
  evidence owned
}
control p3 "Arrival times survive the loss of a region" {
  framework "Continuity plan"; clause "5"; owner "Data team"
  evidence spare[eta], adr1
}
```

Then three registers come out of the one file. Nobody fills them in.

```{.run .result}
mermarch table controls governed-tracking.mermarch --today 2026-12-26
```

```{.run .result}
mermarch table requirements governed-tracking.mermarch --today 2026-12-26
```

```{.run .result}
mermarch table access governed-tracking.mermarch --today 2026-12-26
```

The waiver shows up as a gap against clause 3.2, with its end date. An auditor finds out from the register, and so do you.

[Tables](tables.md) keeps these up to date inside a document.

## What fails a check

| Found | Outcome |
|---|---|
| A broken rule, unless it's `severity warning` | Fails |
| A requirement with patterns that fit and no decision | Fails |
| A decision whose pattern no longer applies | Fails |
| A waiver past its date, or missing a part | Fails |
| A waiver that nothing needs | Warns |
| A control with no evidence | Warns |
| A grant to a person, or on bronze data | Warns |

None of these stop the design being drawn. Other commands print how many problems there are and carry on. Add `--strict` when warnings should fail too, and run the check on every change with [CI](ci.md).

## Where to start

On an existing design, one thing at a time:

1. Put `owner` on everything, and add the rule that insists on it.
2. Mark personal data at the source, and look at where it ends up.
3. Write down the next decision you make, with what you turned down. Leave the old ones until someone asks.
4. Add requirements that have a number in them.
5. Add controls when an audit is coming.

Rules that every design should follow go in a file of their own, which each design [includes](modules.md).

## Limits

- All of this describes a design. Mermarch doesn't look at what's deployed, so a clean check means the plan holds together.
- It records that someone said yes, not that they had the right to. Your review of the change does that.
- No standard or compliance pack comes with it, because each one is a legal reading that needs someone to own it.

## See also

- [Requirements and decisions](requirements.md)
- [Rules and controls](rules.md)
- [Access](access.md)
- [Privacy](privacy.md): a longer worked example about personal data.
- [Lakehouse](lakehouse.md): a full data platform.
