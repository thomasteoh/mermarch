# How it thinks

The ideas behind Mermarch: one model with many views, typed elements and relations, two directions of lineage, stable names, and places set by rules.

Most diagram tools store a picture. Mermarch stores facts about a system, then works out a picture each time you ask. Here's a lending library, described once:

```{.mermarch .wide file="library.mermarch"}
title "Library lending"
direction right

quick = requirement "Borrow a book in under a minute"
lend = capability "Lend books"

member = person "Member"
desk = app "Self-service desk"
api = service "Lending service"
loans = dataset "Loans" "One row per loan" { owner "Front desk" }
server = compute "Branch server"
popular = report "Popular titles" { owner "Collections" }

member -> desk -> api
api -[writes]-> loans
loans -[serves]-> popular "Weekly"
api -[realises]-> lend
api -[satisfies]-> quick
api -[runs_on]-> server
loans -[stored_in]-> server
```

Everything below uses that file.

## One model, many views

A model answers more questions than one drawing can. A developer wants the request path, an auditor wants to know where records go, and a manager wants to know what it's all for. Drawing three diagrams means keeping three diagrams up to date. In Mermarch they're three views of the same facts.

```{.mermarch .drawing caption="The same file with view layers. Purpose is at the top and platform at the bottom."}
include "library.mermarch"
view layers
```

```{.mermarch .drawing caption="The same file with only the data lines."}
include "library.mermarch"
lines data
```

A view chooses what to show and how to arrange it. It can't add a fact, so two views never disagree. When you rename an element, every drawing, table and check follows. [Views](views.md) lists the ways to draw a model.

## Elements, relations and layers

An **element** is a thing: a person, an app, a table, a requirement. Its **kind** says which. A **relation** joins two elements and says how: one calls the other, writes to it, runs on it.

Every kind belongs to a **layer**, and each layer answers a question.

| Layer | Question it answers | Examples |
|---|---|---|
| `intent` | Why does this exist? | `goal`, `requirement`, `decision`, `risk` |
| `business` | Who is it for? | `person`, `team`, `role`, `capability`, `process` |
| `application` | What does the work? | `app`, `service`, `system`, `job`, `report` |
| `data` | What is known? | `dataset`, `pipeline`, `database`, `queue`, `metric` |
| `platform` | What does it run on? | `compute`, `storage`, `network`, `secret`, `identity` |
| `governance` | What rules apply? | `policy`, `control` |

Kinds and relations are typed so the tool can do more than draw. It knows that `writes` moves data and `runs_on` doesn't, so it can follow data without wandering onto a server. It knows a requirement can be satisfied, so it warns when a line says something that makes no sense:

```{.mermarch .fails}
desk = app "Self-service desk"
api = service "Lending service"
desk -[satisfies]-> api
```

You don't have to be exact from the start. An undeclared name is a plain `box`, and a plain `->` is a request. Add types when a question needs them. `--strict` insists on them everywhere, which suits a design that's about to be approved.

## Two directions of lineage

"Where does this come from?" has two meanings, and mixing them gives useless answers.

**Sideways, data moves.** It goes from a source through tables to a report. This direction answers "where did this number come from?" and "what breaks if I change this table?"

```{.run}
mermarch trace library.mermarch popular up
mermarch impact library.mermarch loans
```

**Vertically, purpose is met.** A requirement is met by an app, which runs on a server. This direction answers "why do we have this?" and "what would we lose if it went?"

```{.run}
mermarch why library.mermarch server
```

The server doesn't feed the report, so it isn't in the first answer. The report doesn't justify the server, so it isn't in the second. The two directions cross where data meets the software that handles it. [Lineage](lineage.md) covers the first and [requirements](requirements.md) the second.

## Lines mean what they say

A line between two groups is one fact about the groups. It isn't shorthand for a line from everything in one to everything in the other. A trace that goes through such a line says so by marking the step `coarse`, because the model doesn't know which table fed which.

That's a general habit. When a fact is missing, the tool says it's missing. It doesn't guess, fill in an owner, or assume that silence means yes. A setting with a default is marked as a default, and a line the tool worked out from your columns is marked as inferred.

## Every element has a name that lasts

An element's ID is its path: where it sits, then its own name. In a loop, the value goes in brackets.

```mermarch
for b in ["central", "harbour"] {
  branch[b] = group "Branch, {b}" {
    desk = app "Desk"
    loans = dataset "Loans"
    desk -[writes]-> loans
  }
}
```

The two tables are `branch[central].loans` and `branch[harbour].loans`. The key is the value and not its position, so adding a branch at the front of the list renames nothing. That matters because other things use the ID: commands, links in the interactive page, waivers, and `diff`, which compares two versions.

If you do rename something, leave a line that says so, and `diff` reports a rename and not a loss.

```{.mermarch .part}
moved branch[harbour] to branch[port]
```

## The same source, the same drawing

Mermarch has no clock, no network, no random numbers and no settings hidden on your machine. The same files and the same version of the tool give the same output, byte for byte, on your laptop and in a build. That's why you can commit drawings beside their source and trust the difference in a pull request.

What the model means never depends on the order of the lines. Here are the same facts, written backwards:

```{.mermarch .source file="one.mermarch"}
desk = app "Desk"
loans = dataset "Loans"
desk -[writes]-> loans
```

```{.mermarch .source file="two.mermarch"}
desk -[writes]-> loans
loans = dataset "Loans"
desk = app "Desk"
```

```{.run}
mermarch diff one.mermarch two.mermarch
```

Order does settle ties in where things are drawn, so moving a line can move a card. It can't change an answer.

The one thing that depends on the day is a due date, such as the end of a waiver. `--today 2026-12-26` fixes that too.

## Rules place things, not coordinates

There's no way to say "put this at x 240". A position like that is right until someone adds a card, and then a person has to move everything else. You state what matters instead, and the tool finds places that fit.

```mermarch
direction right
desk -> api -> loans
backup = storage "Backup"
column loans, backup
```

Usually the arrows are enough. When they aren't, say `row`, `column`, `layout grid 2`, or name the columns of a [board](board.md). If a rule can't be kept, you get a warning with its line number and not a silent change. [Placing things](positions.md) explains how it decides.

What you lose is the last few pixels. You can't nudge a card. In return the drawing survives the next twenty edits.

## Readable by default

The tool makes some choices for you, and argues about others.

- Four line styles cover every relation: request, data, access and operations. A reader learns four things.
- Colours that are hard to read against each other are an error.
- A drawing whose titles would print under 6 points on A4 fails `mermarch check`.
- Names are never cut short without a warning.

## What it deliberately doesn't do

| It won't | Because |
|---|---|
| Read your cloud, database or code | A model of what you meant is only useful if it can differ from what's there. It also means no credentials |
| Run a formula or a query | It checks that a formula makes sense. It never sees your data |
| Take coordinates | They stop being right with the next edit |
| Offer recursion or endless loops | Every file finishes, however it's written |
| Draw sequence charts, timelines or state machines | It describes structure. [Mermaid](from-mermaid.md) does those well |
| Prove that a control works | It records a claim and who made it. A person still has to test it |
| Choose a design for you | A pattern offers options. Nothing is made until someone records a decision |

## See also

- [Tutorial](tutorial.md) uses these ideas on one system.
- [Elements](elements.md) and [connections](connections.md) are the two halves of a model.
- [Placing things](positions.md) goes through the rules in order.
- [Kinds](kinds.md) lists every kind and its layer.
