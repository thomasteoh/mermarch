# Tables

`mermarch table` writes facts from the model as a Markdown table: a glossary, a data dictionary, an asset list, an access register and more.

Give it a table's name and a file.

```{.mermarch file="small.mermarch"}
direction right
desk = app "Loans desk" { owner "Front of house" }
loans = database "Loans" { owner "Systems" }
desk -[writes]-> loans
```

```{.run .result}
mermarch table elements small.mermarch
```

A document that's typed by hand is right on the day it's typed. These come from the same file as the drawing, so when the model changes, both change.

## The tables

| Name | One row for each | Useful for |
|---|---|---|
| [`elements`](#elements) | Element | An inventory |
| [`connections`](#connections) | Line | An interface list |
| [`columns`](#columns) | Column | A data dictionary |
| [`glossary`](#glossary) | Term | A business glossary |
| [`entities`](#entities) | Entity | A conceptual model |
| [`relationships`](#relationships) | Relationship between entities | The verbs of that model |
| [`metrics`](#metrics) | Metric | A metric catalogue |
| [`requirements`](#requirements) | Requirement, goal or constraint | Traceability |
| [`controls`](#controls) | Control | An audit |
| [`access`](#access) | Grant | An access review |
| [`unconfirmed`](#unconfirmed) | Thing nobody has checked | A list of questions |

A wrong name lists the right ones:

```{.run status=2}
mermarch table glosary small.mermarch
```

A table always covers the whole model. Settings that narrow a drawing, such as `only` and `depth`, don't shorten it, because a register with rows missing is worse than none. An [environment](environments.md) does change it, since that's a different design: add `--env prod`.

## The model on this page

Every table below comes from this one file, about a library.

```{.mermarch .wide file="library.mermarch" caption="The library's reporting"}
title "Library reporting"
class pii "Personal data" { owner "Privacy officer" }
term loan "Loan" { means "One item borrowed once, renewals included"; owner "Lending"; also "issue" }
term active "Active member" { means "A member with a loan in the last year"; owner "Lending" }
entity member "Member" { means "Anyone with a card"; key member_id; owner "Front of house" }
entity loan "Loan" { means "One item borrowed once"; key loan_id; owner "Lending" }
member -["takes out" "one to many"]-> loan

desk = source "Loans desk" {
  owner "Front of house"
  loans = dataset "Loans" {
    grain loan_id
    loan_id: string key { means loan }
    member_id: string -> member
    email: string { class pii }
    due: date { null "not lent yet" }
  }
}
lake = group "Reporting" {
  owner "Systems"
  clean = dataset "Clean loans" {
    tone gold
    meta "reporting.loans"
    loan_id: string key { from desk.loans.loan_id; means loan }
    member: string { from desk.loans.email; how "sha256 with a secret"; masks pii }
    status: string { from none; how "worked out from the due date"; values "On loan", "Late" }
  }
  spare = storage "Second copy" { status planned }
}
loans = metric "Loans" { formula "count(distinct loan_id)"; means loan }
members = metric "Active members" { formula "count(distinct member)"; means active }
board = report "Monthly board pack" { owner "Director"; status unconfirmed }

desk.loans -[data]-> lake.clean "Nightly" { volume "2 GB/day" }
lake.clean -[data]-> lake.spare { status planned }
lake.clean -[data]-> loans -[serves]-> board
lake.clean -[data]-> members -[serves]-> board

asha = person "Asha"
branch = team "Branch managers"
readers = role "Report readers"
asha -[member_of]-> readers
branch -[member_of]-> readers
readers -[grants]-> lake.clean "read only"

keep = requirement "Lose at most a day of loans" { rpo 24h }
fast = requirement "Board pack by the 3rd" { priority should }
keep -[applies_to]-> lake.clean
lake.spare -[satisfies]-> keep
adr1 = decision "Copy to a second site" { addresses keep; choose "Nightly copy"; because "Tapes took two days to restore" }

rule no_pii "No personal data in reporting" {
  for c in every column where c has pii and c.dataset.tone == gold
}
control hide "Personal data is masked" { framework "ISO 27001"; clause "A.8.11"; owner "Privacy officer"; evidence no_pii, lake.clean.member }
control copies "Information is backed up" { framework "ISO 27001"; clause "A.8.13"; owner "Systems"; evidence lake.spare }
```

### Elements

```{.run .result}
mermarch table elements library.mermarch
```

The identifier is `meta`. An owner or domain passed down from a container shows on what's inside it, and a container that names no domain passes down its label. A dash means nobody has said.

### Connections

```{.run .result}
mermarch table connections library.mermarch
```

The last row is the decision, joined to what it addresses. A line that Mermarch worked out for itself says `(inferred)`.

### Columns

```{.run .result}
mermarch table columns library.mermarch
```

"Comes from" and "How" appear when any column in the file says `from`, and "Classes" when any has a [class](personal-data.md).

### Glossary

```{.run .result}
mermarch table glossary library.mermarch
```

### Entities

```{.run .result}
mermarch table entities library.mermarch
```

In a file that says how entities relate, the table also has the domain, what each is a kind of, and the elements that hold it.

### Relationships

```{.run .result}
mermarch table relationships library.mermarch
```

### Metrics

```{.run .result}
mermarch table metrics library.mermarch
```

### Requirements

```{.run .result}
mermarch table requirements library.mermarch
```

The gaps column is the reason to read this one. The second copy is planned, so nothing meets the first requirement yet, and nobody has said how the second will be met. Goals and constraints are listed with requirements. [Requirements and decisions](requirements.md) explains where each column comes from.

### Controls

```{.run .result}
mermarch table controls library.mermarch
```

Gaps are evidence that's broken, waived, planned or missing. [Rules and controls](rules.md) has more.

### Access

```{.run .result}
mermarch table access library.mermarch
```

People reached through a role inside a role are listed too. [Access](access.md) shows how.

### Unconfirmed

```{.run .result}
mermarch table unconfirmed library.mermarch
```

Everything with `status unconfirmed`, elements and lines, with the line to change once someone has checked. It makes a good last page for a draft: a list of what you still need to be told.

## Put a table in a document

In a Markdown file, a `mermarch` block with `table=NAME` becomes the table when you run `mermarch md`. The block can include a file, so the model stays in one place.

````{.markdown file="handbook.md"}
# Data handbook

These are the words we use, and what each one means.

```mermarch {table=glossary}
include "library.mermarch"
```

Figure 1 shows where the numbers come from.

```mermarch {#fig-reporting caption="Library reporting."}
include "library.mermarch"
```
````

```{.run}
mermarch md handbook.md
```

The table and the figure come from one file, and there's nothing to copy across. A name that isn't a table stops the build:

````{.markdown file="wrong.md"}
```mermarch {table=words}
include "library.mermarch"
```
````

```{.run status=1}
mermarch md wrong.md
```

[Documents](documents.md) covers the rest of what a block can do, and turning the result into Word or PDF.

## Use one somewhere else

- `-o glossary.md` writes to a file.
- `--json` gives a list with one entry a row, for a script or a spreadsheet. The names are the column headings.
- Pandoc turns the Markdown into Word, HTML or PDF.

```{.run}
mermarch table glossary library.mermarch --json
```

The `[]` in front is the list of problems, which goes to standard error and stays out of a file. Dashes come out as empty text, and the marks around code are gone.

If the file has a mistake in it, you get the mistake and no table. A broken [rule](rules.md) or an open decision doesn't stop it. You get the table, and a line saying how many there are.

## Limits

- The columns of each table are fixed. For a different set, take `--json`, or read the whole model with `mermarch model FILE`.
- Rows follow the order of the file. They can't be sorted or filtered here.
- An access table with more than 100,000 names in it is refused.

## See also

- [Documents](documents.md): drawings and tables in Markdown, Word and PDF.
- [Commands](commands.md): every option.
- [Governance](governance.md): requirements, rules and access on one system.
