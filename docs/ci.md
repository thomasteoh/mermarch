# Checking designs in CI

Run Mermarch on every change, so a design that breaks its own rules, or a report, is caught in review instead of in production.

The smallest useful check is one line:

```sh
mermarch check design/orders.mermarch --strict
```

It ends with 1 if anything's wrong, which fails the job. The rest of this page adds what's worth having next: tidy source, a comparison with the main branch, and drawings people can open without installing anything.

The examples use a freight firm's order design. It has a rule that every dataset has an owner:

```{.mermarch .wide file="orders.mermarch"}
title "Freight orders"
direction right

rule owned "Every dataset has an owner" {
  for d in every dataset
  needs d.owner
  says "{d} needs an owner"
}

bookings = dataset "Bookings" {
  owner "Booking team"
  id: int key
  weight_kg: decimal
}
loads = dataset "Truck loads" {
  owner "Depot team"
  day: date key
  total_kg: decimal { from bookings.weight_kg }
}
plan = report "Tomorrow's loads" { owner "Depot team" }
bookings -[derives]-> loads -[serves]-> plan
```

## What each command catches

| Command | Fails when |
|---|---|
| `mermarch check FILE --strict` | The design has an error or a warning, breaks a rule, or would print too small |
| `mermarch fmt --check FILES` | A file isn't laid out the standard way |
| `mermarch diff OLD NEW` | A change breaks something that depends on it |
| `mermarch render FILE -o OUT` | The file can't be drawn |

They all use the same exit codes, so a script can tell a bad design from a bad setup:

| Code | Meaning |
|---|---|
| 0 | All good |
| 1 | Something's wrong with the design |
| 2 | The command couldn't run: a missing file, or an option it doesn't know |

## Check the design

```{.run}
mermarch check orders.mermarch --strict
```

Nothing printed means nothing's wrong. Now someone adds a dataset and forgets the owner, and draws an arrow to a box they never declared:

```{.mermarch .part file="orders-new.mermarch"}
include "orders.mermarch"
delays = dataset "Late trucks" { day: date key }
loads -[derives]-> delays -> depots
```

```{.run status=1}
mermarch check orders-new.mermarch
mermarch check orders-new.mermarch --strict
```

`--strict` does two things. It turns warnings into errors, and it asks for a kind on every element. On a sketch that's a nuisance. On a design people build from, a box with no kind is often a typing mistake.

If you're bringing in an older design with many warnings, start without `--strict`, fix what's there, then turn it on. Notes, such as [W405](problems.md#w405-a-note-about-lines-left-out), never fail a check.

`check` takes one file. It reads every view and environment for wrong names and settings, but checks the rules and the size on paper for one of each. To cover more, call it more than once:

```sh
mermarch check design/orders.mermarch --strict
mermarch check design/orders.mermarch --strict --env test
mermarch check design/orders.mermarch --strict --view board
```

## Keep the layout tidy

```{.mermarch .part file="messy.mermarch"}
orders=database "Orders"
shop   = app "Web shop"
```

```{.run status=1}
mermarch fmt --check orders.mermarch messy.mermarch
```

`fmt --check` changes nothing. It takes any number of files and names each one to fix. It's worth having early, because a file with one layout gives small, readable diffs.

## Compare with the main branch

`diff` compares what two files mean. In a pull request, the old one is on the main branch.

Say a change renames a column and misses the place that uses it:

```{.mermarch .part file="changed.mermarch"}
title "Freight orders"
direction right

bookings = dataset "Bookings" {
  owner "Booking team"
  id: int key
  weight: decimal
}
loads = dataset "Truck loads" {
  owner "Depot team"
  day: date key
  total_kg: decimal { from bookings.weight_kg }
}
plan = report "Tomorrow's loads" { owner "Depot team" }
bookings -[derives]-> loads -[serves]-> plan
```

```{.run status=1}
mermarch diff orders.mermarch changed.mermarch
```

The line that starts with `!` is the break, and it's why the command fails. Added, removed and changed lines don't fail it, because most changes are meant. Put them where a reviewer will read them.

A line that starts with `*` says that a class of data, such as personal data, now reaches somewhere new. That doesn't fail either, so make sure people see it. If you want it to fail, write a [rule](rules.md) about where that data may go.

### Get the old version

If the design is one file, ask git for the old one:

```sh
git show origin/main:design/orders.mermarch > old.mermarch
mermarch diff old.mermarch design/orders.mermarch
```

A design with includes needs the whole folder from that time. Check it out beside the new one:

```sh
git worktree add --detach .base origin/main
mermarch diff .base/design/orders.mermarch design/orders.mermarch
git worktree remove --force .base
```

Both need the main branch to be there. Most CI systems fetch only the newest commit, so ask for the full history.

## One script for all of it

Keep the steps in a script in the repository. People can then run the same thing before they push, and it works in any CI system. This one expects drawings in `design` and shared parts in `design/parts`:

```sh
#!/bin/sh
# Checks every design, and compares it with the main branch.
set -u
bad=0
mermarch fmt --check design/*.mermarch design/parts/*.mermarch || bad=1

git worktree add --quiet --detach .base origin/main
for f in design/*.mermarch; do
  mermarch check "$f" --strict || bad=1
  if [ -f ".base/$f" ]; then
    echo "== $f"
    mermarch diff ".base/$f" "$f" || bad=1
  fi
done
git worktree remove --force .base
exit $bad
```

It carries on after a failure and reports everything at once. Shared parts only get the layout check, because a part often can't stand alone. Each drawing that includes one checks it.

## GitHub Actions

```yaml
name: Designs
on:
  pull_request:
    paths: ["design/**"]
permissions:
  contents: read
jobs:
  check:
    runs-on: ubuntu-latest
    env:
      MERMARCH_VERSION: 0.1.0
    steps:
      - uses: actions/checkout@v7
        with:
          fetch-depth: 0
      - name: Install Mermarch
        run: |
          curl -fsSL https://thomasteoh.github.io/mermarch/install.sh | sh
          echo "$HOME/.local/bin" >> "$GITHUB_PATH"
      - name: Check the designs
        run: sh ci/designs.sh
```

`fetch-depth: 0` brings the main branch, which the comparison needs. The job needs no permissions beyond reading.

`MERMARCH_VERSION` stops a new release from changing your results on a day you changed nothing. Move it when you choose to. The install script checks what it downloads against the release's checksums. To check that a file was built by the project's own workflow as well, download it from the release yourself and run `gh attestation verify FILE --repo thomasteoh/mermarch`.

### Put problems on the lines they're about

`--problems json` writes the problems as one list, on standard error:

```{.run status=1}
mermarch check orders-new.mermarch --problems json
```

| Field | Holds |
|---|---|
| `severity` | `error`, `warning` or `note` |
| `code` | The code to look up in [errors and warnings](problems.md) |
| `at` | `file`, `line`, `col` and `len`, all counted from 1 |
| `message` | What's wrong |
| `suggest` | A close match for a misspelt name, if there is one |

With no problems, the list is empty. A few lines of `jq` turn it into GitHub's own format, and each problem then shows beside the line in the pull request:

```sh
mermarch check design/orders.mermarch --strict --problems json 2> problems.json || bad=1
jq -r '.[] | "::\(if .severity == "note" then "notice" else .severity end) file=\(.at.file),line=\(.at.line),col=\(.at.col)::\(.message) [\(.code)]"' problems.json
```

If the command ends with 2, the file holds a plain message instead of JSON.

### Show reviewers what changed

A job can write to its own summary page, with no extra permission. This puts the comparison there:

```yaml
      - name: Say what changed
        if: always()
        run: |
          git worktree add --quiet --detach .base "origin/$GITHUB_BASE_REF"
          {
            echo '```diff'
            mermarch diff .base/design/orders.mermarch design/orders.mermarch
            echo '```'
          } >> "$GITHUB_STEP_SUMMARY" || true
```

## Other CI systems

Nothing here depends on GitHub. Any system that runs a shell on Linux or macOS can do it:

```sh
export MERMARCH_VERSION=0.1.0 MERMARCH_DIR="$PWD/.tools"
curl -fsSL https://thomasteoh.github.io/mermarch/install.sh | sh
export PATH="$MERMARCH_DIR:$PATH"
git fetch origin main
sh ci/designs.sh
```

The program is a single file with nothing else to install, not even fonts. If your build machines can't reach the internet, keep a copy of the release file where they can.

## Publish the drawings

Draw them again after each merge and nobody has to wonder which picture is current.

```sh
mkdir -p out
for f in design/*.mermarch; do
  name=$(basename "$f" .mermarch)
  mermarch render "$f" -o "out/$name.svg" || exit 1
  mermarch render "$f" -o "out/$name.html" || exit 1
done
```

The SVG is for wikis and documents. The HTML file is the [interactive page](interactive.md), complete in one file, so any place that serves files can host it.

On GitHub, this keeps the folder with the run:

```yaml
      - uses: actions/upload-artifact@cf430e030ddbb5b0abf93d22962f4752f3646cd9 # v7.0.2
        with:
          name: drawings
          path: out
```

Leave `--strict` off when you render HTML. The page also draws a map, and may warn about that map even if you never asked for one. You've already checked the design in the step before.

The same source always gives the same bytes. If you commit drawings to the repository, draw them again in CI and run `git diff --exit-code` to find any that are out of date.

To build a report with drawings in it, see [diagrams in documents](documents.md). A mistake in a drawing fails that build too.

## Dates

A [waiver](rules.md) lets one thing break a rule until a date. After that date the check fails, with no change to the file:

```{.mermarch .part file="waived.mermarch"}
include "orders.mermarch"
trial = dataset "Fuel trial" { day: date key }
waive owned on trial { because "Ends in summer"; by "Depot team"; until 2027-02-28 }
```

```{.run status=1}
mermarch check waived.mermarch --today 2026-12-26
mermarch check waived.mermarch --today 2027-03-01
```

Run the check on a schedule as well as on changes, or an expired waiver waits for whoever happens to edit the design next, and fails their work instead:

```yaml
on:
  schedule:
    - cron: "17 21 * * 0"
```

Today is taken in UTC. `--today` with a date a month ahead tells you what's about to run out.

## See also

- [Commands](commands.md), for every option.
- [Errors and warnings](problems.md), for what each code means.
- [Rules](rules.md), to write checks of your own.
