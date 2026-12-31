# Access

Draw who can read what, and Mermarch answers "who can see this?" through every team, role and folder in between.

People join a `role`, the role is granted data, and the question is a command.

```{.mermarch file="small.mermarch"}
direction right
priya = person "Priya"
analysts = role "Analysts"
trips = dataset "Trips by day" { tone gold }
priya -[member_of]-> analysts
analysts -[grants]-> trips "Read"
```

```{.run}
mermarch access small.mermarch trips
```

This is the design of your access. Mermarch doesn't connect to a database or a directory, so it can't tell you what someone changed by hand last week. It's for agreeing who should get in, and for having something to compare the real settings against.

## The words

| Write | It means |
|---|---|
| `ann = person "Ann"` | Someone, or a job title |
| `ops = team "Operations"` | A team. Put people inside its braces and they're its members |
| `readers = role "Lake readers"` | A set of rights. A group in your directory is a role |
| `ann -[member_of]-> readers` | A person, team or role joins a role |
| `readers -[grants]-> lake "Read only"` | The role gets data or a platform. The words on the line are the rights |

Name job titles, not people, unless the drawing stays private. "Shift supervisor" still makes sense after someone leaves.

The arrow for `grants` goes from the role to the data. Backwards, or between the wrong things, is a warning:

```{.mermarch .fails}
analysts = role "Analysts"
trips = dataset "Trips by day" { tone gold }
trips -[grants]-> analysts
```

## Teams, and roles inside roles

A bike hire scheme has a lake with three layers. The rest of the page uses this file.

```{.mermarch .wide file="hire.mermarch" caption="Who gets what in the hire scheme's lake"}
title "Who can read the lake"
direction right

data = team "Data team" {
  engineer = person "Data engineer"
  modeller = person "Data modeller"
}
manager = person "Fleet manager"
supervisor = person "Shift supervisor"

builders = role "Lake builders"
analysts = role "Analysts"
readers = role "Dashboard readers"

lake = group "Lake" {
  raw = dataset "Raw trips" { tone bronze }
  clean = dataset "Clean trips" { tone silver }
  daily = dataset "Trips by day" { tone gold }
  raw -[data]-> clean -[data]-> daily
}

data -[member_of]-> builders
data.modeller -[member_of]-> analysts
analysts -[member_of]-> readers
manager -[member_of]-> readers
supervisor -[member_of]-> readers

builders -[grants]-> lake.clean "Read and write"
analysts -[grants]-> lake.clean "Read only"
readers -[grants]-> lake.daily "Read only"
```

`analysts -[member_of]-> readers` puts one role inside another. Analysts get everything readers get, and their own grant as well. So one line on the drawing, from `readers` to the daily table, lets in two people and everyone who's an analyst:

```{.run}
mermarch access hire.mermarch lake.daily
```

Each line says who, how they got there, what they can do, and which line of the file did it. Someone who can get in two ways is listed twice, because closing one way leaves the other open:

```{.run}
mermarch access hire.mermarch lake.clean
```

The data team is one arrow. The team is listed, and then both people in it. Roles that contain each other in a circle are fine too. Each is counted once.

## Grants on something bigger

A grant on a container covers everything in it, now and later. This is handy, and it's how a bronze table ends up readable by people nobody thought of.

```{.mermarch .wide file="wide.mermarch"}
include "hire.mermarch"
contractors = role "Contractors"
fixer = person "Contract developer"
fixer -[member_of]-> contractors
contractors -[grants]-> lake "Read only"
```

Ask about the raw table, and the contract developer is there, with the grant on `lake` named as the reason. The line before it counts a warning, which is [further down](#what-check-warns-about).

```{.run}
mermarch access wide.mermarch lake.raw
```

It works the other way too. Ask about the whole lake, and the answer includes people who can read only part of it, and says which part:

```{.run}
mermarch access wide.mermarch lake
```

A role nobody has joined is still listed, since the right exists and the next person to join gets it. Ask about something nobody's been granted, and it says so.

```{.mermarch .source file="empty.mermarch"}
include "hire.mermarch"
finance = role "Finance"
fees = dataset "Fees" { tone gold }
refunds = dataset "Refunds" { tone gold }
finance -[grants]-> fees "Read only"
```

```{.run}
mermarch access empty.mermarch fees
```

```{.run}
mermarch access empty.mermarch refunds
```

Add `--json` to feed the answer to something else.

## What `check` warns about

Two habits get a warning without you writing a rule.

A grant straight to a person is easy to forget when they change jobs, so it's a warning:

```{.mermarch .fails}
priya = person "Priya"
trips = dataset "Trips by day" { tone gold }
priya -[grants]-> trips "Read"
```

So is a grant on bronze data, or on something that holds it. Bronze is as it arrived, with whatever personal data came along, so this gets a warning:

```{.mermarch .fails}
contractors = role "Contractors"
lake = group "Lake" {
  raw = dataset "Raw trips" { tone bronze }
  daily = dataset "Trips by day" { tone gold }
}
contractors -[grants]-> lake "Read only"
```

Granting to a `team` is fine. A team is a group, and people come and go from it.

## The access table

`mermarch table access` lists every grant and everyone it reaches, for the review someone does twice a year.

```{.run .result}
mermarch table access hire.mermarch
```

Compare two versions of the file with `mermarch diff` and the review is only what changed. [Tables](tables.md) shows how to keep the table in a document.

## Rules about access

[Rules](rules.md) can follow grants, and they see roles inside roles:

| In a rule | What it lists |
|---|---|
| `d.granted_to` | Whoever was granted it, and every role inside those roles |
| `r.grants` | What a role was granted, and what it gets from the roles it's in |
| `r.members` | Every person, team and role in it, at any depth |
| `p.member_of` | Every role and team someone is in, at any depth |

People who get in through a role aren't in `d.granted_to`, so `p.grants` on a person means something was granted straight to them. For the people, add `for p in r.members`. This design breaks all three rules, and the ones without `severity warning` are errors:

```{.mermarch .fails}
class pii "Personal data"
analysts = role "Analysts"
contractors = role "Contractors"
lake = group "Lake" {
  members = dataset "Members" { tone silver; email: string { class pii } }
}
analysts -[grants]-> lake.members "Read only"
contractors -[grants]-> lake "Read only"
rule pii_roles "Personal data only goes to the analysts" {
  for d in every dataset where d has pii
  for r in d.granted_to
  needs r.name == "analysts"
  says "{r.label} can read {d.label}, which holds personal data"
}
rule rights "Contractors get one table at a time" {
  for r in every role where r.name == "contractors"
  for d in r.grants
  needs d is dataset
  says "{r.label} are granted all of {d.label}"
}
rule used "Every role has someone in it" {
  for r in every role
  needs r.members
  says "nobody is in {r.label}, so take it out"
  severity warning
}
```

Put a role inside the analysts and the first rule fails that too, with no change to it:

```{.mermarch .fails}
class pii "Personal data"
analysts = role "Analysts"
temps = role "Temps"
members = dataset "Members" { tone silver; email: string { class pii } }
temps -[member_of]-> analysts -[grants]-> members "Read only"
rule pii_roles "Personal data only goes to the analysts" {
  for d in every dataset where d has pii
  for r in d.granted_to
  needs r.name == "analysts"
  says "{r.label} can read {d.label}, which holds personal data"
}
```

A rule sees the grant on the lake as a grant on everything in the lake, so nobody gets around it by granting the folder.

## Draw it

Access lines tangle a drawing that's already about something else. Keep them in the file and give them a view of their own.

```{.mermarch .wide file="views.mermarch" view=readers caption="view readers"}
include "hire.mermarch"
view readers "Who sees the daily figures" { focus lake.daily; hops 2 }
```

A [matrix](matrix.md) does better once there are more than a handful of roles: roles down the side, data across the top.

## Limits

- `mermarch access` follows `member_of` and `grants`. An `access` or `reads` line is about software, and isn't counted.
- There's no "deny". A grant can't be cancelled by another line, so draw what people end up with.
- Rights are words. Mermarch doesn't know that "Read and write" is more than "Read only".
- Rights to one column or some rows can't be drawn. Make a dataset for the view people are given, and grant that.
- A report built on a table isn't a grant on the table. Someone who reads the report sees its data, and `mermarch access` for the table won't list them. [Impact](lineage.md) finds the reports.

## See also

- [Personal data](personal-data.md): where the data you're protecting ends up.
- [Rules and controls](rules.md): checks, waivers and controls.
- [Tables](tables.md): the access register in a document.
- [Governance](governance.md): access beside the rest.
