# A machine learning pipeline

Features, training, a registry, weekly forecasts and drift checks for a library system, with formulas in the labels and sources cited.

Riverbend Libraries buys extra copies of a book when people start queueing for it, which is usually too late. The plan is a small model that says each week how many copies to buy, title by title. The hard part isn't the model. It's knowing which version made a forecast, who approved it, and that borrowing history stays private.

The brief:

- Features are built once and used by training and by the forecast, so the two can't drift apart.
- A model reaches the buying screen only after a test and a person's approval.
- Nobody's borrowing history reaches the model.
- The formula and the thresholds are on the drawing, with a source for each.

## Stage 1, labels that carry maths

LaTeX goes between dollar signs in any label. `ref` defines a source once, and an element cites it with `[^name]` in a label or with a `ref` setting.

```{.mermarch .wide}
direction right
ref paper "Holds predict demand, 2024 study" "https://example.com/holds-study"
ref runbook "Forecast runbook, section 3" "https://example.com/runbook"

fit = pipeline "Fit the model" "$y_t = \beta_0 + \beta_1 h + \beta_2 y_{t-1}$ [^paper]"
score = job "Judge it" "Pass if $\text{MAPE} \le 20\%$" { ref runbook }
fit -[data]-> score
```

Only one-line maths works, and not every command is there. The error names the one that isn't:

```{.mermarch .fails}
fit = pipeline "Fit the model" "$\hat{y} = \beta_0 + \beta_1 h$"
```

## Stage 2, the whole loop

```{.mermarch .source file="machine-learning.mermarch"}
title "Riverbend Libraries, how many copies to buy"
direction right
depth 1
min_text 4.5

ref paper "Holds predict demand, 2024 study" "https://example.com/holds-study"
ref runbook "Forecast runbook, section 3" "https://example.com/runbook"

class personal "Borrowing history" { owner "Privacy lead" }

src = group "Library systems" {
  owner "Branches"
  loans = source "Loans" "Every checkout" {
    loan_id: string key
    card_no: string { class personal }
    title_id: string
    lent_at: timestamp { watermark yes }
  }
  holds = source "Holds" "People waiting" {
    hold_id: string key
    card_no: string { class personal }
    title_id: string
    placed_at: timestamp { watermark yes }
  }
  titles = source "Catalogue" "Books and prices" {
    capture "Whole list every week"
    title_id: string key
    genre: string
    price: decimal(8, 2) { unit AUD }
  }
}

prep = group "Features" {
  owner "Data team"
  build = pipeline "Weekly build" "Counts, then forgets who" { mode incremental; starts "01:00"; takes 40m }
  store = dataset "Feature store" "By title and week" {
    title_id: string key { from src.loans.title_id, src.holds.title_id, src.titles.title_id }
    week: date key { from src.loans.lent_at; how "start of week" }
    loans: int { from src.loans.loan_id; how "count" }
    readers: int { from src.loans.card_no; how "count of different cards"; masks personal }
    waiting: int { from src.holds.hold_id; how "count" }
    genre: string { from src.titles.genre }
  }
}

train = group "Training" {
  owner "Data science"
  split = pipeline "Split by time" "Test on the last 8 weeks"
  fit = pipeline "Fit the model" "$y_t = \beta_0 + \beta_1 h + \beta_2 y_{t-1}$ [^paper]"
  score = job "Judge it" "Pass if $\text{MAPE} \le 20\%$" { ref runbook }
}

registry = storage "Model registry" "Versions and scores" { owner "Data science" }
say_yes = person "Collections lead" "Approves a version"

serve = group "Using it" {
  owner "Data team"
  predict = pipeline "Weekly forecast" { starts "03:00"; takes 20m }
  out = dataset "Copies to buy" "By title and branch" { ready_by "06:00" }
  buy = app "Buying screen" { owner "Collections" }
}

watch = group "Watching it" {
  owner "Data science"
  drift = job "Drift check" "Alert if $\text{PSI} > 0.2$" { ref runbook }
  alerts = monitor "Model alerts"
}

src.loans -[data]-> prep.build
src.holds -[data]-> prep.build
src.titles -[data]-> prep.build
prep.build -[writes]-> prep.store
prep.store -[data]-> train.split -[data]-> train.fit -[data]-> train.score
train.score -[writes]-> registry "Only if it passes"
say_yes -[access]-> registry "Promotes"
registry -[data]-> serve.predict "Approved version"
prep.store -[data]-> serve.predict
serve.predict -[writes]-> serve.out
serve.out -[serves]-> serve.buy
serve.out -[data]-> watch.drift
watch.drift -[logs_to]-> watch.alerts

rule no_history "The model never sees who borrowed" {
  for c in every column where c has personal and c.dataset is dataset
  says "{c} would put borrowing history in front of the model"
}
control p7 "Keep borrowing private" { framework "Library privacy policy"; clause "7"; owner "Privacy lead"; evidence no_history, prep.build }

trace retrain "From loans to a new model" {
  src.loans -> prep.build "Counted by week" -> prep.store -> train.split "Oldest weeks to learn from" -> train.fit -> train.score "Tested on 8 unseen weeks" -> registry "Saved if it passes"
}

view training "How a model is made" { depth 2; only prep.store, train, registry, say_yes }
view serving "How it's used and watched" { depth 2; only prep.store, registry, serve, watch }
view retrain "From loans to a new model" { depth 2; direction down; only src.loans, prep, train, registry; follow retrain }
view features "What the model learns from" { depth 2; only src, prep.store; show columns; use bare }

environment full "Everything" {}
environment bare "Tables without the job" { without prep.build }
use full
```

The file's own drawing is the summary, because it sets `depth 1`:

```{.mermarch .drawing caption="The loop, closed to one box a stage"}
include "machine-learning.mermarch"
```

Two lines leave Features. One goes to training and the other straight to the weekly forecast. If the forecast had features of its own, they'd differ from the training ones within a month.

## How a model is made

```{.mermarch .drawing view=training caption="From features to the registry"}
include "machine-learning.mermarch"
```

The registry takes a model only if it passes, and the collections lead promotes a version. Drawn as an access line rather than a data line, the approval stands apart from the machinery.

The same steps with their notes, as a trace:

```{.mermarch .drawing view=retrain caption="The trace called retrain"}
include "machine-learning.mermarch"
```

## How it's used and watched

```{.mermarch .drawing view=serving caption="From the registry to the buying screen"}
include "machine-learning.mermarch"
```

Only one citation shows here, because the list keeps to the sources of what's drawn. A document that prints its own reference list can turn it off with `--no-refs`, and collect them with `refs`. It lists what a drawing cites, so name the view:

```{.run}
mermarch refs machine-learning.mermarch --view training
```

## What the model learns from

This view closes nothing and shows columns. It uses the `bare` environment, which leaves out the build job so the tables join up.

```{.mermarch .drawing view=features caption="Sources and features, column by column"}
include "machine-learning.mermarch"
```

The library card number is marked `class personal`. The `readers` feature counts different cards, and says `masks personal`, so the class stops there. Ask where the card number goes:

```{.run}
mermarch trace machine-learning.mermarch src.loans.card_no down
```

Only the first line names a column, and that's the one with the mask. The others are coarse. They say what's connected after that table, not that a card number arrives there.

## Can the forecast be on time?

The build starts at 01:00 and takes 40 minutes. The forecast starts at 03:00 and is due by 06:00. The check passes today, and fails if somebody makes the build much slower:

```{.mermarch .fails env=slow}
include "machine-learning.mermarch"
environment slow "More history" { extend serve.predict { takes 4h } }
```

## Change one thing

A data scientist adds a feature to catch readers who borrow a whole series, and it fails a rule:

```{.mermarch .fails}
include "machine-learning.mermarch"
extend prep.store {
  last_card: string { from src.loans.card_no; how "most recent" }
}
```

Nobody marked `last_card` as personal. The class came along the lineage, and the rule found it in a dataset. That's the case that slips past a review, because the new line looks harmless by itself.

## Variations to try

- Add a second model that competes with the first, and let both write to the registry.
- Add a line from drift alerts back to training, for retraining on demand. Give it `status planned` until it exists.
- Record why this formula was chosen with a [decision](requirements.md).
- Add a `metric` for forecast error with a `target`, next to the drift check.
- Change the look of everything still being tried with a named style.

## Limits

Mermarch doesn't train, run or time anything. The 20% threshold is a label, so if the code uses another number the drawing won't know.

## See also

- [Labels](labels.md) lists the LaTeX that works, with bold, code and line breaks.
- [Personal data](personal-data.md) covers classes and masks.
- [In your documents](documents.md) covers references in a report.
- [A lakehouse](lakehouse.md) shows where features usually come from.
