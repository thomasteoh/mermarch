# Interactive page

One HTML file that lets a reader search a model, follow its lines, switch views and share what they found.

A printed figure answers the question you thought of. The interactive page is for the ones you didn't. Give the output a name that ends in `.html`:

```{.mermarch .source file="kiosk.mermarch"}
counter = group "Counter" {
  kiosk = app "Order kiosk"
}
kitchen = group "Kitchen" {
  orders = database "Orders"
  screen = app "Kitchen screen"
}
counter.kiosk -[writes]-> kitchen.orders "Each order"
kitchen.orders -[data]-> kitchen.screen "Within a second"
```

```run
mermarch render kiosk.mermarch -o kiosk.html
```

Open that file in any browser. It holds the drawing, the fonts and everything the page does, so there's nothing to install and nothing to host.

## Try one

This is a town library's lending system, with owners, statuses, tags, columns and a named trace. It's the real page, in a frame. Every control below works here.

```{.mermarch .interactive file="lending.mermarch"}
title "Town library lending"
direction right

reader = person "Reader"
desk = person "Desk staff"

front = group "At the branch" {
  owner "Branches"
  machine = app "Loan machine" "Scans a card and a book" { status live; tag "public" }
  site = app "Library website" "Search, reserve, renew" { status live; tag "public" }
}

core = group "Lending" {
  owner "Lending team"
  loans = service "Loans" "Who has what, and until when" {
    status live
    tip "Every loan and return goes through here. If it stops, the machines keep going for an hour and catch up later."
  }
  store = database "Loan records" { status live }
  holds = service "Reservations" "Finds the nearest copy" { status planned }
}

stats = group "Reports store" {
  owner "Data team"
  raw = dataset "Loan events" "One row per loan or return" {
    tone bronze
    loan_id: string key
    book_id: string
    branch: string
    happened: timestamp
  }
  books = dataset "Books" "One row per title" {
    tone silver
    book_id: string key
    title: string
    copies: integer
  }
  busy = dataset "Busy titles" "One row per title per week" {
    tone gold
    grain book_id, week
    book_id: string
    week: date
    loans: integer
    waiting: integer
  }
}

buying = report "What to buy next" "Ready each Monday" { owner "Collections" }
mail = system "Mail sender" { status unconfirmed }

reader -[calls]-> front.machine "Borrow"
reader -[calls]-> front.site "Reserve"
front.machine -[calls]-> core.loans "Lend this book"
front.site -[calls]-> core.holds
front.site -[calls]-> core.loans "Renew"
core.holds -[calls]-> core.loans
core.loans -[writes]-> core.store
core.loans -[calls]-> mail "Due soon"
core.store -[data]-> stats.raw "Every hour"
stats.raw -[data]-> stats.busy
stats.books -[data]-> stats.busy
stats.busy -[data]-> buying "Sunday night"
desk -[calls]-> core.loans

trace borrow "From a loan to a new copy" {
  reader -> front.machine "A reader borrows a book" -> core.loans "The loan is checked"
  core.loans -> core.store "And kept" -> stats.raw "Copied across each hour"
  stats.raw -> stats.busy "Counted by title" -> buying "The busy ones get a second copy"
}

view overview "The library at a glance" { depth 1 }
view reports "Where the buying list comes from" { trace buying up }
```

Five things to try, about a minute's work:

1. Point at Loan records. The lines around it light up and dots run along them, the way the data goes.
2. Click Busy titles. Everything that leads to it and follows from it stays, and the rest fades. The details open beside the drawing.
3. Choose Owner under "Colour by".
4. Double-click Loans to put it in the middle, with what's near it.
5. Pick "From a loan to a new copy" under "Walk through", and press the right arrow key.

## Every control

A control only appears when there's something for it to do. A file with no named trace has no "Walk through".

| Control | What it does | When it's there |
|---|---|---|
| Board, Flow, Layers and the rest | Redraws the same model in that [view](views.md) | Each view that has something to show. Concepts needs entities with relationships, kinds or domains, Entities needs columns or entities, Meaning needs terms, Board needs columns to put cards in |
| Show | Everything, or one of your named views | The file has named views |
| Detail | How many levels are open, from Overview to Everything | In Flow, when there's more than one level |
| Colour by | Fills cards by layer, domain, owner, status or a tag | Always, with the facts your model uses |
| Trace | Which way a click follows: both ways, what leads here, or what follows | Every view but Focus |
| Animate | Dots on the lines: on hover, always or off | Always |
| Walk through | Steps along a named trace | The file has a `trace` with a name |
| Find | Jumps to an element | Always |
| Back | Returns to the element that was in the middle before | In Focus, once you've moved |
| Line styles, in the footer | Hides or shows requests, data, access or operations | More than one style is drawn |
| −, + and Fit | Zoom, and fit the drawing to the window | Always |

Drag to move the drawing and use the wheel to zoom. On a touch screen, drag with one finger and pinch with two.

The page opens on the view the file asks for. A file with `view layers` opens on Layers, and the others are one click away.

## Point at something

A card's tooltip gives its name, its `tip` or detail, kind, owner and status, how many columns it has and up to four metrics. A line's tooltip gives its labels, volume and style, and up to five of the columns that go along it, such as `email → buyer, sha256`. That's the place for a sentence that matters but would crowd the card:

```{.mermarch .interactive}
oven = service "Oven control" "Two per bakery" {
  owner "Facilities"
  tip "Holds the last recipe if it loses the network, so a batch that's started always finishes."
}
recipes = database "Recipes"
log = dataset "Bake log"
recipes -[data]-> oven "Each morning" { tip "About 40 recipes. Changes made after 4am wait until tomorrow." }
oven -[data]-> log "Each batch" { volume "300 MB/day" }
```

While you point, the lines at that card light up, the rest fades, and dots move along the bright ones in the direction things go. A `reads` arrow is worth trying, because there the dots run against the arrowhead: the reader asks, and the data comes back.

Nobody can point at a printed page. If a reader has to know it, put it in the title, the detail or a label, and leave the tip for the background.

## Click to follow

Click a card to pick it. The page then follows everything connected to it, step after step, and fades the rest. "Trace" decides the direction:

- **What leads here** answers "why is this number wrong?"
- **What follows** answers "what breaks if I turn this off?"
- **Both ways** is the start, and shows the two together.

A panel opens with what the model knows: kind, layer, owner, status, tags, references, columns, metrics, and lists of what it comes from and goes to. The names in those lists are buttons, so you can move along a chain without going back to the drawing. "Focus on this" does what a double-click does.

Click the same card again, click an empty spot, or press Escape to clear it.

## Look into a column

The drawing says how many columns a table has and leaves it there. The rest is in the panel. Click a card, then a column in its list, and the column opens to show:

- its `note`, and the [term](terms.md) it stands for, with the definition and owner
- its class, what it hides, the values it can hold and what an empty one means
- the columns it comes from and the columns made from it, each a button that goes there

```{.mermarch .interactive}
class pii "Personal data"
term net_sales "Net sales" { means "Sales less refunds, without tax"; owner "Finance" }

till = dataset "Till sales" {
  sale_id: string key
  email: string { class pii; note "Only if the buyer wants a receipt" }
  amount: decimal(18, 2) { unit AUD }
}
load = pipeline "Nightly load"
clean = dataset "Clean sales" {
  sale_id: string key { from till.sale_id }
  buyer: string { from till.email; how "sha256"; masks pii }
  amount: decimal(18, 2) { from till.amount; means net_sales; unit AUD }
}
daily = dataset "Sales by day" {
  total: decimal(18, 2) { from clean.amount; how "summed" }
  buyers: int { from clean.buyer; how "counted once each" }
}
extract = dataset "Extract for the accountant" { line: string }
till -[data]-> load -[writes]-> clean -[data]-> daily
clean -[data]-> extract
```

Click Clean sales and then `amount`. Only the tables and lines on that column's path stay bright, and each card on it names the column it uses. A dashed label starting with "perhaps" or "any column" means nobody has said which column it is, as with the extract. That's [coarse lineage](lineage.md#coarse-lineage), and `from` settles it. "Trace" picks the direction, as it does for a card.

"Find" takes a column as well. Type `clean.amount` and press Enter. To print the same path, use [`trace`](lineage.md#follow-it-up-or-down) with `show columns`.

## Colour by a fact

"Colour by" is how to ask a whole model one question at once. By owner, a missing owner stands out, because cards with no value get a grey of their own, called "Not set". By status, you see how much of a plan is already running. A tag gets its own entry in the list for each tag in the file.

There are eight tints. With more than eight values they repeat, so for a model with 20 owners colour by domain, or use Find. The colours are only on the page. To colour a printed figure, write a [style](styles.md).

## Find a name

Type part of a name in "Find" and pick from the list, or press Enter for the first match. An ID works too, so `core.loans` gets there when three things are called Loans. The page moves to the card and picks it.

## Focus

Double-click a card, or pick it and choose Focus, to redraw the model with that card in the middle. What leads to it is on the left and what follows is on the right, three steps out. Click another card and the drawing moves to it, so you can walk through a system one part at a time. Back retraces your steps. To leave, choose any other view.

Set the distance when you make the page:

```{.run}
mermarch render lending.mermarch --hops 2 -o near.html
```

Choose Focus with nothing picked and it starts from the best connected card. [Focus view](focus.md) covers what goes where.

## Walk through a trace

A [named trace](traces.md) becomes a guided walk. The page outlines the two ends of a step, shows your note for it, keeps the path so far bright and fades the rest. The left and right arrow keys move along it, and so do the buttons.

It suits a talk or the first page of a handover, because the same file is the slide and the thing people explore afterwards. To open on the first step, put `follow` in the file:

```{.mermarch .interactive}
include "lending.mermarch"
follow borrow
```

Changing the view keeps your place. Start the walk in Flow, choose Transit, and you're on the same step on another drawing.

## Send somebody what you see

As you use the page, its address changes to match. Copy the address, send it, and the other person opens the same view with the same card picked. You can write these by hand too, which is handy in a wiki or a ticket:

| Address ends in | It opens |
|---|---|
| `#view=flow&depth=1` | The overview |
| `#view=flow&pick=stats.busy&way=up` | Busy titles, and what leads to it |
| `#view=flow&pick=clean&column=amount` | One column, and its path |
| `#view=layers&colour=owner` | Layers, coloured by owner |
| `#view=focus&root=core.loans` | Focus on Loans |
| `#view=named&name=reports` | A named view |
| `#view=flow&walk=borrow&step=3` | The third step of a walk |

Every key it knows:

| Key | Values |
|---|---|
| `view` | `board`, `flow`, `layers`, `map`, `concepts`, `entities`, `matrix`, `transit`, `meaning`, `focus` or `named` |
| `name` | A named view, with `view=named` |
| `depth` | The level of detail, with `view=flow`. `0` is everything |
| `root` | The element in the middle, with `view=focus` |
| `pick` | The element that's picked |
| `column` | A column of the picked element, by name |
| `way` | `both`, `up` or `down` |
| `lines` | The line styles to show, such as `Request,Data`. The others are `Access` and `Operations`, and the capitals count |
| `colour` | `layer`, `domain`, `owner`, `status`, or `tag:` and a tag |
| `flow` | `hover`, `always` or `off` |
| `walk` and `step` | A named trace, and the step to open on |

Elements go by ID, so a link survives a change of title and breaks if you rename the ID. Then the page opens without the pick, and nothing worse happens.

The link holds what to show and not the drawing itself. The other person needs the file, or a place on your network that serves it.

## Settings

`interact` sets how a page behaves for the first time someone opens it. It goes in the file, in a named view or in a [theme](themes.md):

```{.mermarch .interactive}
queue = queue "Print jobs"
press = service "Press"
bind = service "Binding"
pack = service "Packing"
van = system "Delivery van"
queue -[data]-> press -[data]-> bind -[data]-> pack -> van
interact { tooltips brief; flow always; reach 2; speed slow }
```

| Setting | Values | Default | What it does |
|---|---|---|---|
| `tooltips` | `full`, `brief`, `off` | `full` | `brief` gives the name and a line or two. `off` gives none |
| `flow` | `hover`, `always`, `off` | `hover` | When dots move along the lines |
| `highlight` | `on`, `off` | `on` | If pointing at a card lights its lines up |
| `reach` | A whole number, or `all` | `1` | How many steps out from the card the light goes |
| `speed` | `slow`, `normal`, `fast` | `normal` | How fast the dots move |

`flow always` suits a screen on a wall and gets tiring on a desk. `reach all` turns pointing into a trace, which works for a small pipeline and lights up everything in a large one.

None of these change a picture. An SVG or a PDF of the same file comes out as it did before.

A value that doesn't fit is an error, as anywhere else:

```{.mermarch .fails}
queue = queue "Print jobs"
press = service "Press"
queue -> press
interact { reach far; tooltips loud }
```

## Put it in another page

It's an ordinary file, so an `iframe` shows it. That's how the frames on this page are made:

```html
<iframe src="lending.html#view=flow&depth=1" title="Library lending"
        width="100%" height="620" loading="lazy"></iframe>
```

In a frame, the wheel scrolls the page around it, and zooms with Ctrl held down, or Cmd on a Mac. Otherwise a reader who's scrolling past would get stuck in the drawing.

Give it 600 pixels or more of height, because the controls take the first 100. On a narrow page, send people to the file itself with a link.

In Markdown you can skip the `iframe`. The pandoc filter and `mermarch md` both take a setting for it, described in [documents](documents.md).

## Work offline, and behind a strict policy

The page loads nothing. The fonts, logo and icons are inside it, and its own security policy blocks every request. You can open it from a USB stick or attach it to a ticket. It sends nothing back, and it doesn't count who's reading.

That cuts both ways. The page holds the whole model, including anything a named view leaves out and every `tip` and owner. A view hides things from the eye and nothing else. If somebody shouldn't see part of a design, make them a file without it.

Scripts have to be allowed. Some wikis and mail systems strip them out of attachments, and there you'd send a PDF or an SVG with a link to the page.

## Size limits

The page carries every view already drawn, so it grows with the model. Most are well under 1 MB.

| What | The limit | What happens past it |
|---|---|---|
| Focus | 1,000 elements | The page leaves Focus out and `render` says so |
| `flow always` | 300 lines in one drawing | Dots move only when you point |
| Detail | Five levels, and Everything | Deeper levels open together, under Everything |
| Transit | A drawing the view can't fit | The page leaves that button out |

Big models are what the page is for, but a reader still needs a way in. Give it a [named view or two](showing-less.md) and open on one of them:

```run
mermarch render lending.mermarch --view overview -o start.html
```

## Keys and screen readers

Tab moves from card to card, and each one reads out its name. Enter or Space picks it, or moves to it in Focus. Escape clears. The left and right arrows step through a walk.

If somebody's computer is set to reduce motion, no dots move, whatever `flow` says. Printing the page prints the drawing without the controls.

## When something's off

| You see | Why | What to do |
|---|---|---|
| A view button is missing | There's nothing for that view | Add columns, terms or a board, whichever it needs |
| No "Walk through" | A `trace x up` has no name or steps | Write a [named trace](traces.md) |
| The wheel does nothing | The page is in a frame | Hold Ctrl or Cmd |
| Dots don't move | `flow off`, reduced motion, or over 300 lines | Set "Animate", or show less |
| A link opens on the wrong thing | An ID changed | Copy a new link |
| A tooltip isn't there on paper | Tooltips are only on the page | Put the words in the detail |

## See also

- [Views](views.md) and [show less](showing-less.md), for the views you give your reader.
- [Traces](traces.md), for walks.
- [Editors](editors.md), for `mermarch serve`, the same page redrawn as you type.
