# Coming from Mermaid

Side-by-side equivalents for people who know Mermaid flowcharts, what differs, how to export to Mermaid and what gets lost, and when Mermaid is the better choice.

If you've written a Mermaid flowchart, you can already read this. In Mermaid:

```text
flowchart LR
  rider --> app --> api
  api -->|unlock| bike
```

In Mermarch:

```mermarch
direction LR
rider -> app -> api
api -> bike "unlock"
```

One dash fewer, and the label comes last. The larger difference is what the text means. Mermaid's text describes a chart. Mermarch's describes a system, and a chart is one of the things it can make.

## Side by side

| To write | Mermaid flowchart | Mermarch |
|---|---|---|
| Direction | `flowchart LR`, `flowchart TB` | `direction LR` or `direction right`, `direction TB` or `direction down` |
| An arrow | `a --> b` | `a -> b` |
| A chain | `a --> b --> c` | `a -> b -> c` |
| A label on a line | `a -->\|text\| b` | `a -> b "text"` |
| A line with no head | `a --- b` | `a -- b` |
| Both ways | `a <--> b` | `a <-> b` |
| Backwards | `b --> a` | `b -> a`, or `a <- b` |
| A dotted or thick line | `a -.-> b`, `a ==> b` | Say what it means, such as `a -[access]-> b` or `a -[data]-> b` |
| A node's text | `a["Web shop"]` | `a = app "Web shop"` |
| A shape | `db[("Orders")]` | `db = database "Orders"` |
| A container | `subgraph one ... end` | `one = group "One" { ... }` |
| A class of nodes | `classDef hot fill:#f96` then `class a hot` | `style hot { fill "#FFDDCC" }` then `style hot` in the element |
| A comment | `%% words` | `# words` |
| A line break | `<br/>` | `<br>` or `\n` |
| Bold and italics | Markdown strings | `**bold**`, `*italic*` in any label |

Lines end with a new line or `;` in both. If a `-->`, `subgraph` or `%%` slips in, the message says what to write instead.

## Nodes and shapes

Mermaid has you pick a shape. Mermarch has you say what the thing is, and the icon follows.

```text
flowchart LR
  r(["Rider"]) --> a["Phone app"]
  a --> s["Rental service"]
  s --> d[("Trips")]
```

```mermarch
direction right
r = person "Rider"
a = app "Phone app"
s = service "Rental service"
d = database "Trips"
r -> a -> s
s -[writes]-> d
```

That pays off later. Because `d` is a database and the line writes to it, the tool can answer "what gets data from the rental service?" A cylinder and an arrow can't. If you do want a shape, [styles](styles.md) has `shape cylinder` and four others.

## Subgraphs and groups

```text
flowchart LR
  subgraph street["On the street"]
    bike["Bike lock"]
    dock["Dock"]
  end
  subgraph cloud["Cloud"]
    api["Rental service"]
  end
  bike --> api
  dock --> api
```

```mermarch
direction right
street = group "On the street" {
  bike = system "Bike lock"
  dock = system "Dock"
}
cloud = group "Cloud" {
  api = service "Rental service"
}
street.bike -> cloud.api
street.dock -> cloud.api
```

Two differences matter here.

- **Names live inside their group.** In Mermaid, `bike` is the same node everywhere. In Mermarch, from outside the group it's `street.bike`, so two groups can each have an `api`.
- **A plain name makes a new box.** Write `bike -> cloud.api` at the top level and you get a second box called `bike`. Mermarch warns when a new name looks like one you already have. `--strict` refuses any box without a kind, which catches the rest.

## Styling

Mermaid styles nodes and lines one at a time, or through a class. Mermarch styles what things are, or how they're tagged, and can put the reason in the legend.

```text
flowchart LR
  a["Payments"]:::hot --> b["Rentals"]
  classDef hot fill:#8A1C1C,color:#fff
```

```mermarch
direction right
style tag "critical" { look solid; accent "#8A1C1C"; key "Critical" }
a = service "Payments" { tag "critical" }
b = service "Rentals"
a -> b
```

There's no equivalent of `linkStyle`. A line's look comes from its relation, so blue always means data. You can change what every data line looks like in a [theme](themes.md).

## What you gain

| In Mermarch | Where |
|---|---|
| Checked names, with a suggestion when you mistype | [Problems](problems.md) |
| Loops, conditions, modules and shared files | [Values and loops](values.md), [modules](modules.md) |
| Many views of one model | [Views](views.md) |
| Columns, lineage and personal data | [Data](data.md) |
| Rules that fail a build | [Rules](rules.md) |
| The same output on every machine, as SVG, PNG or PDF | [In your documents](documents.md) |
| `row`, `column` and grids when the layout matters | [Placing things](positions.md) |

## Export to Mermaid

Some places draw Mermaid and nothing else. GitHub does it in a README, for example. Write a `.mmd` file, or ask for the format:

```{.mermarch file="hire.mermarch"}
title "Bike hire"
direction right
rider = person "Rider"
cloud = group "Cloud" {
  api = service "Rental service" "2 instances"
  trips = database "Trips"
  api -[writes]-> trips
}
bill = system "Billing" { status unconfirmed }
rider -> cloud.api "Unlocks a bike"
cloud.trips -[data]-> bill "Nightly"
```

```{.run}
mermarch render hire.mermarch --format mermaid
```

For a whole Markdown document, `mermarch md notes.md -o out.md --format mermaid` turns each block into a Mermaid block.

### What survives

| Carries over | Is lost |
|---|---|
| Elements, containers and nesting | Icons, logos and pictures |
| Labels, details and `meta` | Bold, italics and code inside labels |
| Direction | Grids. A `row` or `column` becomes an invisible link, which is only a hint |
| Data lines as thick, access and operations as dotted, with their colours | The difference between those two, except by colour |
| Fill, border and text colours | Textures, looks, tones and the legend |
| Arrow, circle and bar ends | Open, hollow, diamond and many ends, which become arrows |
| `unconfirmed`, as words | `planned`, which looks like anything else |
| The first web address cited on an element | Numbered steps and other references |
| Columns and formulas, when `show` asks for them | Views such as layers, map and matrix. You always get a flowchart |

There's no importer. A Mermaid flowchart is short enough to retype, and you'd want to say what each box is anyway.

## Moving a chart across

1. Copy the arrows and turn `-->` into `->`. Move each label to the end of its line. You have a drawing already.
2. Turn each `subgraph` into a group, and use paths for names inside it.
3. Give the boxes kinds. `mermarch check FILE --strict` lists the ones you missed.
4. Name the relations on lines that move data.
5. Replace colours with tags and one style for each tag.

## When Mermaid is the better choice

Use Mermaid when:

- You need a sequence diagram, a state machine, a Gantt chart, a pie chart or a Git graph. Mermarch draws structure and data. A request path can carry [numbered steps](connections.md#numbered-steps), but it isn't a sequence diagram.
- The chart has to draw itself in a GitHub README or a wiki that supports Mermaid, with no build step and no image files.
- It's a decision tree, or any flowchart that isn't about a system. Diamonds and "yes" and "no" branches are what flowcharts are for.
- It's a throwaway, and the people reading it already know Mermaid.

Use Mermarch when the drawing describes something that exists or will, when more than one person needs to see it, or when it has to stay right for longer than a meeting. The two sit happily in one document, because each only touches its own blocks.

## See also

- [Get started](start.md) installs it and draws a first file.
- [The language on one page](language.md) is the cheat sheet.
- [Connections](connections.md) covers every arrow and relation.
- [Placing things](positions.md) explains how the layout is decided.
