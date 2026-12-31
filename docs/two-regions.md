# Two regions

A disaster recovery design that starts from a requirement, compares two answers, records the choice, and lets the tool add the copies.

Spoke and Chain rents bikes from docks around a city. If its cloud region fails, riders can't return bikes and the calls start. The operations manager wants hiring back within an hour, with no more than five minutes of rides lost.

The brief:

- State the target as numbers: lose at most 5 minutes (`rpo`), be back within 1 hour (`rto`).
- Compare the ways to meet it, with the cost and downside of each on record.
- Say who decided, and why.
- Keep the second region out of development, where nobody needs it.

## Stage 1, the design and the target

Two regions, and two databases that the requirement applies to. The three patterns say what could be done about it: a live copy, a log sent every five minutes, and a nightly backup. Nobody has chosen yet.

```{.mermarch .source file="undecided.mermarch"}
title "Spoke and Chain bike hire"
direction down
lines requests, data

rider = person "Rider" "Phone app"
dns = gateway "Traffic manager" "Checks every 10 s" { owner "Platform team" }

east = group "East region" {
  owner "Platform team"; region "East"
  door = gateway "Web gateway" { public yes }
  api = service "Hire API" "4 instances"
  maps = storage "Map tiles" "Rebuilt weekly"
  hires = database "Hires" "Rides, payments"
  docks = database "Docks" "Where bikes are"
  door -> api
  api -[reads]-> maps
  api -[writes]-> hires
  api -[writes]-> docks
}
west = group "West region, standing by" {
  owner "Platform team"; region "West"
  door = gateway "Web gateway" { public yes }
  api = service "Hire API" "1 instance, grows to 4"
  maps = storage "Map tiles" "Rebuilt weekly"
  door -> api
  api -[reads]-> maps
}

rider -> dns
dns -> east.door "Normally"
dns -> west.door "If East fails"

recover = requirement "Hiring survives losing a region" { rpo 5m; rto 1h; priority must; owner "Operations" }
recover -[applies_to]-> east.hires
recover -[applies_to]-> east.docks

pattern live_copy "Live copy in the other region" {
  for r in every requirement where r.rpo <= 15m
  for d in r.applies_to where d is database
  cost high
  downside "Pays for a second database that mostly sits idle"
  make {
    copy[d] = database "{d.label}, copy" { detail "Under 1 min behind"; owner d.owner; region "West" }
    d -[data]-> copy[d]
    west.api -[reads]-> copy[d]
    copy[d] -[satisfies]-> r
  }
}
pattern log_ship "Database log, sent every five minutes" {
  for r in every requirement where r.rpo >= 5m
  for d in r.applies_to where d is database
  cost medium
  downside "Replaying the log takes most of an hour"
  make {
    log[d] = storage "{d.label}, log" "Sent every 5 minutes" { owner d.owner; region "West" }
    d -[data]-> log[d]
    log[d] -[satisfies]-> r
  }
}
pattern nightly "Nightly backup in the other region" {
  for r in every requirement where r.rpo >= 24h
  for d in r.applies_to where d is database
  cost low
  downside "Loses up to a day of rides"
  make {
    backup[d] = storage "{d.label}, backup" { detail "Kept 35 days"; owner d.owner; region "West" }
    d -[data]-> backup[d] "Nightly"
    backup[d] -[satisfies]-> r
  }
}
```

```{.run status=1}
mermarch check undecided.mermarch
```

`check` lists the two patterns that fit, with the price of each, and won't choose between them. The nightly backup isn't offered. Its condition needs an `rpo` of 24 hours or more, so nobody spends a meeting on an answer that can't meet the target.

The drawing shows an open decision as something still to do. This view follows the reasons rather than the traffic:

```{.mermarch .drawing file="open.mermarch" caption="An open requirement, before anyone has decided"}
include "undecided.mermarch"
lines operations
direction right
```

## Stage 2, the decision

Add a decision that addresses the requirement and chooses a pattern. The file below is the whole design with that added, plus two environments, a rule and some views.

```{.mermarch .source file="two-regions.mermarch"}
title "Spoke and Chain bike hire"
direction down
lines requests, data

rider = person "Rider" "Phone app"
dns = gateway "Traffic manager" "Checks every 10 s" { owner "Platform team" }

east = group "East region" {
  owner "Platform team"; region "East"
  door = gateway "Web gateway" { public yes }
  api = service "Hire API" "4 instances"
  maps = storage "Map tiles" "Rebuilt weekly"
  hires = database "Hires" "Rides, payments"
  docks = database "Docks" "Where bikes are"
  door -> api
  api -[reads]-> maps
  api -[writes]-> hires
  api -[writes]-> docks
}
west = group "West region, standing by" {
  owner "Platform team"; region "West"
  door = gateway "Web gateway" { public yes }
  api = service "Hire API" "1 instance, grows to 4"
  maps = storage "Map tiles" "Rebuilt weekly"
  door -> api
  api -[reads]-> maps
}

rider -> dns
dns -> east.door "Normally"
dns -> west.door "If East fails"

recover = requirement "Hiring survives losing a region" { rpo 5m; rto 1h; priority must; owner "Operations" }
recover -[applies_to]-> east.hires
recover -[applies_to]-> east.docks

pattern live_copy "Live copy in the other region" {
  for r in every requirement where r.rpo <= 15m
  for d in r.applies_to where d is database
  cost high
  downside "Pays for a second database that mostly sits idle"
  make {
    copy[d] = database "{d.label}, copy" { detail "Under 1 min behind"; owner d.owner; region "West" }
    d -[data]-> copy[d]
    west.api -[reads]-> copy[d]
    copy[d] -[satisfies]-> r
  }
}
pattern log_ship "Database log, sent every five minutes" {
  for r in every requirement where r.rpo >= 5m
  for d in r.applies_to where d is database
  cost medium
  downside "Replaying the log takes most of an hour"
  make {
    log[d] = storage "{d.label}, log" "Sent every 5 minutes" { owner d.owner; region "West" }
    d -[data]-> log[d]
    log[d] -[satisfies]-> r
  }
}
pattern nightly "Nightly backup in the other region" {
  for r in every requirement where r.rpo >= 24h
  for d in r.applies_to where d is database
  cost low
  downside "Loses up to a day of rides"
  make {
    backup[d] = storage "{d.label}, backup" { detail "Kept 35 days"; owner d.owner; region "West" }
    d -[data]-> backup[d] "Nightly"
    backup[d] -[satisfies]-> r
  }
}

adr4 = decision "Keep live copies in the West" {
  owner "Operations"
  addresses recover
  choose live_copy
  over log_ship
  because "Replaying the log took 52 minutes in a drill, too close to the hour"
}

environment dev "Development" { without west, recover, adr4 }
environment prod "Production" {}
use prod

rule kept "Every database in a serving region is copied or backed up" {
  for d in every database where d.region == "East"
  needs d.data
  says "{d} is only in one region"
}

view serving "Where riders go" { lines requests, data; direction right }
view reason "Why there are two copies" { lines all; why east.hires; direction right }
view test "Development" { use dev; lines requests, data; direction right }
view regions "By region" { as matrix; lines requests, data }
```

```{.mermarch .drawing caption="The two copies at the bottom came from the pattern"}
include "two-regions.mermarch"
```

There's no "Hires, copy" in the source. The decision chose `live_copy`, the pattern matched two databases, and it made one copy for each with its lines and its owner. Add a third database to the requirement and a third copy appears.

## Why is this here?

In two years someone will want to delete the idle database to save money. This is what they'll see first:

```{.run}
mermarch why two-regions.mermarch "copy[east.hires]"
mermarch explain two-regions.mermarch "copy[east.hires]"
```

The same thing as a drawing, from the live database's side:

```{.mermarch .drawing view=reason caption="why east.hires"}
include "two-regions.mermarch"
```

And as the table an auditor asks for:

```{.run .result}
mermarch table requirements two-regions.mermarch
```

## Development costs less

`environment dev` leaves out the second region, the requirement and the decision. With no decision there's no pattern, so the copies go as well.

```{.mermarch .drawing view=test caption="The development environment"}
include "two-regions.mermarch"
```

```{.run}
mermarch diff two-regions.mermarch --env prod dev
```

An environment is a list of differences. When you add a service to the design, both environments get it.

## Change one thing

The budget is cut, and operations agrees that a day of lost rides is tolerable after all. Change the requirement and leave the decision, and the check fails:

```{.mermarch .fails env=relaxed}
include "two-regions.mermarch"
environment relaxed "A looser target" {
  extend recover { rpo 24h; rto 24h }
}
```

The decision was right for the old numbers and it's stale now. Without this check the idle database would run on, justified by a target nobody holds.

With a day to play with, the nightly backup fits. Choosing it is a one-word change to `choose`. This is what it would build:

```{.mermarch .wide}
direction right
lines data
hires = database "Hires"
docks = database "Docks"
recover = requirement "Lose at most a day of rides" { rpo 24h }
recover -[applies_to]-> hires
recover -[applies_to]-> docks

pattern nightly "Nightly backup in the other region" {
  for r in every requirement where r.rpo >= 24h
  for d in r.applies_to where d is database
  cost low
  downside "Loses up to a day of rides"
  make {
    backup[d] = storage "{d.label}, backup" "Kept 35 days"
    d -[data]-> backup[d] "Nightly"
    backup[d] -[satisfies]-> r
  }
}
adr5 = decision "Nightly backups will do" {
  addresses recover
  choose nightly
  because "Riders can be refunded for a day"
}
```

## Taking over from a pattern

When one copy needs settings the pattern doesn't have, `eject` writes out what it made, as source you can edit:

```{.run}
mermarch eject two-regions.mermarch live_copy
```

## Variations to try

- Add a third region, and let the pattern make a copy in each with a loop inside `make`.
- Add a cost ceiling as a `constraint`, and have the decision address both.
- Write a rule that a database and its copy can't be in the same `region`.
- Add a `risk` for a failed switch, with its likelihood and impact.
- Put the date in the decision with `decided "2026-03-12"`.

## Limits

Mermarch compares the numbers you write. It doesn't test a failover, and "under 1 minute behind" on a card is a claim until somebody measures it.

## See also

- [Requirements, patterns and decisions](requirements.md) explains each part.
- [Environments](environments.md) covers `extend`, `without` and `--env`.
- [Moving off an old system](migration.md) uses environments for time instead of place.
