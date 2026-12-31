# Problems

Every error and warning code Mermarch can print, with what it means, an example that causes it and how to fix it.

Search this page for the code in square brackets at the end of a message. The examples have a mistake in them on purpose. A red box holds an error, and an amber one holds a warning, with the drawing you still get.

This example gives the errors E209 and E219:

```{.mermarch .fails file="hire.mermarch"}
docks = dataset "Docking stations"
trips = databse "Trips"
docks -[feeds]-> trips
```

## Reading a message

Each line has the file, the line number, the problem in words and a code. When a name is close to one that exists, the message suggests it.

| Part | What it tells you |
|---|---|
| `hire.mermarch:2` | The file and line. A problem with the whole drawing has no line |
| `warning:` | It isn't an error. Errors have no word in front |
| `note:` | Something was left out because you asked for that. It never fails a check |
| `[E209]` | The code. It stays the same when the wording changes, so scripts can rely on it |

Codes that start with E are errors, and W is for warnings. Three things change how they count:

- `--strict` makes every warning an error, apart from the note `W405`. It also adds `E604` and `W602`.
- `E8` errors are about the design, not the source. They fail `check`, but `render` still draws the file.
- `render` treats text that's too small as the warning `W406`. `check` treats it as the error `E405`.

The commands below use `check`, which reports the most. `mermarch check FILE --problems json` gives the same list with the code, line, column and length as separate values, which [checking designs in CI](ci.md) uses. In an editor, [the language server](editors.md) underlines them as you type.

Problems come in the order you'd read them, your file first and then the files it includes. One mistake can cause others further down. Fix the first message, then check again.

## Reading the text

These codes are about punctuation and structure. Mermarch reports what it can and keeps reading, so one run can list several.

### E101: a string has no closing quote

Text has to start and end with `"` on one line. Use `\n` for a line break inside it. This example gives the error E101:

```{.mermarch .fails}
shop = app "Web shop
till = app "Till"
```

### E102: an unexpected character

The character isn't part of the language here. Names use letters, numbers, `_` and `-`. Anything else goes in quotes. This example gives the error E102:

```{.mermarch .fails}
web -> api%
```

The same code covers signs from other languages, such as `-->`, `&&` or a single quote, and the message says what to write instead. If you're [coming from Mermaid](from-mermaid.md), expect a few.

### E103: something else was expected

The message says what should have come next and what was there. Often it's a missing quote, brace or name. This example gives the error E103:

```{.mermarch .fails}
include shop.mermarch
```

### E104: a brace is never closed

The message points at the `{` that has no partner, not at the end of the file. This example gives the error E104:

```{.mermarch .fails}
core = group "Core" {
  api = service "Orders API"
web = app "Web shop"
```

`mermarch fmt` can't lay out a file with this fault. Indent by hand until you see the block that runs on.

### E105: a loop without `in`

This example gives the error E105:

```{.mermarch .fails}
for city of ["Perth", "Hobart"] {
  shop[city] = app "Shop in {city}"
}
```

Write `for city in [...]`.

### E106: too few names, or a block that never ends

`row` and `column` place elements beside each other, so they need at least two names. This example gives the error E106:

```{.mermarch .fails}
web = app
api = service
web -> api
row web
```

`mermarch md` uses the same code when a ```` ```mermarch ```` block in a Markdown file has no closing fence.

### E107: a name can't be written that way

Declare one name at a time. Put an element inside another with braces, not dots. A name also needs some text, all on one line. A view, a module and a rule have a name without quotes, and then a label if you want one. This example gives the error E107:

```{.mermarch .fails}
core = group "Core"
core.api = service "Orders API"
```

`yes`, `no`, `true`, `false`, `and`, `or` and `not` already mean something, so `let`, `for` and `given` can't use them. A value's name can't start with a digit either.

### E108: a name on its own

A line that starts with a name has to declare it with `=`, connect it with an arrow, or set something. This example gives the error E108:

```{.mermarch .fails}
web = app "Web shop"
payments
```

### E109: a setting has no value

The message shows what the setting takes. Often it's a colour without quotes, because `#` starts a comment. This example gives the error E109:

```{.mermarch .fails}
theme { paper #FFFFFF }
web -> api
```

### E110: nested too deeply

Blocks, tests, lists and modules can go 64 deep. A file can be included through 32 others. Nobody reaches that by hand, so look for a script that writes the source, or files that include each other in a long chain.

### E111: a control character

The line holds a character that can't be drawn or seen, such as an escape code, a null or a space of no width. The message gives its number. Delete it, or retype the line. It often comes from pasting out of a PDF or a terminal.

### E112: a character code that doesn't exist

`\u{...}` writes a character by its number in hexadecimal. This example gives the error E112:

```{.mermarch .fails}
web = app "Orders \u{zz} stock"
```

### E113: a file that can't be laid out

`mermarch fmt` stops at an open string or bracket, because it can't tell what belongs where. It leaves the file as it was. Close the string or bracket, then run it again.

### W101: braces that aren't filled in

Braces in text hold the name of a value. A sum or a function is shown as you typed it, which is seldom what you want. This example gives the warning W101:

```{.mermarch .fails}
let sites = ["Perth", "Hobart"]
shops = app "Shops in {count(sites)} cities"
```

Give the result a name first, as in `let many = count(sites)`, and write `{many}`. For real braces, write `\{`.

### W102: a block attribute that's close to a known one

`mermarch md` found an attribute after ```` ```mermarch ```` that it doesn't know and that looks like a slip, such as `captoin` for `caption`. The [attributes](documents.md#what-a-block-can-say) are listed with what each one does. Attributes for other tools are left alone.

## Names and values

### E201: nothing to draw

The file has settings but no elements, connections or definitions. This example gives the error E201:

```{.mermarch .fails}
title "Bike hire"
```

### E202: a name in text or a test isn't defined

`{city}` in text reads a value from `let`, `for` or a module. Write `\{` when you want a brace. This example gives the error E202:

```{.mermarch .fails}
shop = app "Shop in {city}"
```

It also covers a field a value doesn't have, functions that don't exist, and a `let` that uses one further down.

A test about two plain words is the same mistake. Here the variable was left off, so nothing would ever match. This example also gives the error E202:

```{.mermarch .fails}
orders = dataset "Orders" { tone gold }
rule owned "Gold tables have an owner" {
  for d in every dataset where tone == gold
  needs d.owner
}
```

### E203: a list where text should be

This example gives the error E203:

```{.mermarch .fails}
let cities = ["Perth", "Hobart"]
shop = app "Shops in {cities}"
```

Join the list first, as in `let all = join(cities, ", ")`, or loop over it.

### E204: a number out of range

This example gives the error E204:

```{.mermarch .fails}
depth 0
web -> api { weight 9 }
```

### E205: a word that isn't one of the choices

The message lists them all. [Settings](settings.md) has the same lists. This example gives the error E205:

```{.mermarch .fails}
direction sideways
web = app "Web shop" { status retired }
```

### E206: a value is set twice

Values don't change once they're set, and a block or a named view gives each setting once: a `title`, a rule's `severity`, the `weight` of a line, or a field in a record. The same code appears when `extend` changes a setting that's already there, because only an environment can do that.

```{.mermarch .part file="copies.mermarch"}
let copies = 2
let copies = 3
web = app "Web shop" { owner "Shop team" }
extend web { owner "Data team" }
```

```{.run status=1}
mermarch check copies.mermarch
```

### E207: too much of something

A model can have 20,000 elements and 60,000 connections. One piece of text can be 100,000 characters and a range can hold 10,000 numbers. There's also a limit on the total work a file can ask for, so a mistake in a loop stops quickly. This example gives the error E207:

```{.mermarch .fails}
for n in range(1, 20000) {
  dock[n] = app "Dock {n}"
}
```

### E208: a name is used twice

```{.mermarch .part file="orders.mermarch"}
orders = database "Orders"
orders = dataset "Orders"
```

```{.run status=1}
mermarch check orders.mermarch
```

Two elements can share a name when they're in different containers. The same code covers terms, classes, kinds, modules, references and the columns of one dataset. A column can't share a name with an element in the same container either. In a loop, give each turn its own key, as in `shop[city]`.

### E209: there's no such kind

This example gives the error E209:

```{.mermarch .fails}
db = databse "Orders"
```

[Kinds and relations](kinds.md) lists the ones that come with Mermarch. If the name is right, the file that declares it isn't included.

### E210: a loop over something that isn't a list

This example gives the error E210:

```{.mermarch .fails}
for city in "Perth" {
  shop[city] = app "Shop in {city}"
}
```

### E211: a path that leaves the project folder

`include`, theme files and fonts can only name files inside the drawing's folder. Use `--dir` to start from a folder further up. [The project file](project-file.md) explains what can be read. This example gives the error E211:

```{.mermarch .fails}
include "../shared/network.mermarch"
```

### E212: an included file isn't there

This example gives the error E212:

```{.mermarch .fails}
include "payments.mermarch"
```

The path starts from the file that has the `include`. Capital letters count on most systems, so a file that works on a Mac can be missing on Linux.

### E213: a line is in the wrong place

Some settings belong at the top of the file, some inside an element, and some inside a rule or an environment. A file that's included into two containers gets this too, since it's read once. Make its contents a [module](modules.md) instead. This example gives the error E213:

```{.mermarch .fails}
tone gold
web = app "Web shop" { direction down }
```

### E214: a setting is written the wrong way

The message shows the form to use. It covers settings with too many values, a value where a block belongs, and blocks that lack something they need. This example gives the error E214:

```{.mermarch .fails}
view board
web = app "Web shop" { owner "Shop team", "Data team" }
```

A comma joins the values of one setting. Use `;` or a new line to start another. This example also gives the error E214:

```{.mermarch .fails}
web = app "Web shop" { tag shop, web, owner "Shop team" }
```

A setting has no colon. With one, it would be a column. This example also gives the error E214:

```{.mermarch .fails}
web = app "Web shop" { owner: finance }
```

A column can still have a setting's name. `owner: string` is a column, because `string` is a type of data. If the type is a word of your own, put the name in quotes, as in `"owner": staff_code`.

### E215: columns and keys together

`show columns` already includes the keys. This example gives the error E215:

```{.mermarch .fails}
show columns, keys
orders = dataset "Orders" { order_id: string key }
```

### E216: the setting doesn't exist here

An element takes the settings every element has, and the properties of its kind. This example gives the error E216:

```{.mermarch .fails}
orders = dataset "Orders" { colour "#0A6FB5" }
```

For your own properties, [declare a kind](own-kinds.md). To change colours, [write a style](styles.md). An element with no kind, such as one that an arrow made, takes any property.

### E217: nothing has that name

`only`, `focus`, `row`, `extend`, `use`, `follow`, `waive`, `ref`, `--env` and `--view` all name something that has to exist. This example gives the error E217:

```{.mermarch .fails}
warehouse = database "Warehouse"
only warehose
```

A name starts from where it's written and looks outwards. To reach inside another container, write the whole path, such as `core.api`. A module sees only what it makes and what it's given. An element that a loop made needs its key, such as `site[north]`.

### E218: volumes that can't be compared

`volume` sets how thick lines are, so all of them have to use one unit. Sizes in GB and TB mix, because both are bytes.

```{.mermarch .part file="volumes.mermarch"}
till -> orders { volume "40 GB/day" }
web -> orders { volume "2000 orders/day" }
```

```{.run status=1}
mermarch check volumes.mermarch
```

### E219: there's no such relation

This example gives the error E219:

```{.mermarch .fails}
api -[write]-> db
```

[Kinds and relations](kinds.md) lists them. If none fits, use a plain arrow and a label.

### E220: a container connected to its own contents

This example gives the error E220:

```{.mermarch .fails}
core = group "Core" {
  api = service "Orders API"
}
core -> core.api
```

Connect to the element that does the work, or move it out of the container.

The same code covers a column that comes from itself. It happens when a dataset has the same name as its source outside, because the nearest name wins. Give one of them another name.

### E221: listed twice, or in two places

```{.mermarch .part file="rows.mermarch"}
web -> api -> db
row web, api
row api, db
```

```{.run status=1}
mermarch check rows.mermarch
```

It also covers a board column named twice, a `row` across two containers, and a loop whose list repeats an item.

### E222: a term, class, entity or grain that isn't defined

This example gives the error E222:

```{.mermarch .fails}
orders = dataset "Orders" {
  grain order_no
  order_id: string key
  email: string { class pii }
}
```

Define the word once at the top level, such as `class pii "Personal data"`.

An arrow from an entity to a name that nothing has gives this too. It would have drawn a box, and hidden the mistake.

### E223: a label that can't be read

Labels take a little Markdown and maths. This is maths that isn't finished, or uses something that isn't supported. This example gives the error E223:

```{.mermarch .fails}
model = pipeline "Forecast" "Error is $\frac{a}$"
```

Write `\$` for a plain dollar sign when a label has two of them.

### E224: a module that uses itself

This example gives the error E224:

```{.mermarch .fails}
module branch {
  next = branch "Next branch"
}
first = branch "First branch"
```

### E225: a module wasn't given what it needs

This example gives the error E225:

```{.mermarch .fails}
module store {
  given city: text
  till = app "Till in {city}"
}
perth = store "Perth"
```

Set it in the braces, `perth = store "Perth" { city "Perth" }`, or give it a `default` in the module. The code also covers a value of the wrong sort, and elements written inside the braces of a call.

### E227: a test that doesn't work out

`if`, `where` and `needs` want yes or no, and both sides of a comparison have to be the same sort of value. This example gives the error E227:

```{.mermarch .fails}
let size = "large"
if size { web = app "Web shop" }
if 4h > "GRS" { db = database "Orders" }
```

### E228: a query in the wrong place

`every`, the relations and settings such as `web.owner` look at the finished model, so they only work in rules and patterns. This example gives the error E228:

```{.mermarch .fails}
orders = dataset "Orders"
for d in every dataset {
  copy[d] = dataset "Copy"
}
```

### E229: an arrow or a colon that can't be about entities

An arrow between two [entities](concepts.md) says one thing in one direction. It can't join an entity to an element, and an entity can't be a kind of itself. This example gives the error E229:

```{.mermarch .fails}
entity member "Member" { means "Anyone with a card" }
entity loan "Loan" { means "One book, borrowed once" }
desk = app "Front desk"
member <-> loan
desk -> loan
```

To say which system keeps the loans, point a column at the entity: `loan_id: string -> loan`.

### W201: a new name that's close to an old one

An arrow makes any element that isn't there yet. When the new name is close to one you have, it's probably a typing mistake. The same goes for a name that's inside a container, or outside the module you're in. This example gives the warning W201:

```{.mermarch .fails}
orders = service "Orders"
stock = service "Stock"
orders -> stock
web -> ordes
```

Declaring your elements and using `--strict` catches the rest. A column's type that's nearly one of [your own types](data.md#types) gives this too.

### W202: an element with no band on a board

This example gives the warning W202:

```{.mermarch .fails}
view board
columns "Sources", "Storage"
bands "Shops", "Online"
till = app "Till" { at "Sources", "Shops" }
lake = storage "Lake" { at "Storage" }
till -> lake
```

Add the band to `at`, such as `at "Storage", "Online"`.

### W203: a picture outside the project folder

This example gives the warning W203:

```{.mermarch .fails}
web = app "Web shop" { icon "../logos/shop.svg" }
```

Move the file into the folder, or make its folder an [icon pack](icons.md).

### W204: a picture with no words

People who can't see a picture need `alt`. This example gives the warning W204:

```{.mermarch .fails}
logo "shop.svg"
web -> api
```

## What the data means

[Terms and metrics](terms.md) explains these. Only `check`, `serve` and the language server look for them.

### E301: a formula mixes units

This example gives the error E301:

```{.mermarch .fails}
sales = dataset "Sales" {
  local: decimal(18, 2) { unit AUD }
  export: decimal(18, 2) { unit USD }
}
total = metric "Total sales" { formula "sum(local) + sum(export)" }
sales -[data]-> total
```

Convert one of them first, in a column that says so.

### E302: a balance is added up

A level at a point in time, such as stock on hand, is wrong when it's summed over dates. This example gives the error E302:

```{.mermarch .fails}
stock = dataset "Stock" {
  on_hand: int { balance yes }
}
total = metric "Stock held" { formula "sum(on_hand)" }
stock -[data]-> total
```

Use an average, or the last value of the period.

### E303: a metric's unit isn't what its formula gives

This example gives the error E303:

```{.mermarch .fails}
sales = dataset "Sales" { amount: decimal(18, 2) { unit AUD } }
total = metric "Total sales" { formula "sum(amount)"; unit USD }
sales -[data]-> total
```

### E304: one term, two formulas

This example gives the error E304:

```{.mermarch .fails}
term net_sales "Net sales" { means "Sales less refunds"; owner "Finance" }
sales = dataset "Sales" { amount: decimal(18, 2); refund: decimal(18, 2) }
online = metric "Online net sales" { formula "sum(amount)"; means net_sales }
shops = metric "Shop net sales" { formula "sum(amount) - sum(refund)"; means net_sales }
sales -[data]-> online
sales -[data]-> shops
```

Agree on one formula, or define a second term.

### W301 and W302: a term with no owner or no definition

This example gives the warnings W301 and W302:

```{.mermarch .fails}
term net_sales "Net sales"
```

### W303: a formula uses a column that isn't there, or could be two

This example gives the warning W303:

```{.mermarch .fails}
sales = dataset "Sales" { amount: decimal(18, 2) }
total = metric "Total sales" { formula "sum(ammount)" }
sales -[data]-> total
```

When two datasets that feed the metric have the column, write which, as in `sum(sales.amount)`.

### W304: a metric with no term

This only appears once the file defines at least one term. This example gives the warning W304:

```{.mermarch .fails}
term net_sales "Net sales" { means "Sales less refunds"; owner "Finance" }
sales = dataset "Sales" { amount: decimal(18, 2) }
total = metric "Net sales" { formula "sum(amount)" }
sales -[data]-> total
```

### W305: two entities joined without a word

This example gives the warning W305:

```{.mermarch .fails}
entity member "Member" { means "Anyone with a card" }
entity loan "Loan" { means "One book, borrowed once" }
member -> loan
```

Say how they relate, such as `member -[takes_out "one to many"]-> loan`.

### W306: an entity that no table holds

This appears once some table holds an entity. Point a column at it, or leave the warning as a note of what isn't built.

A table holds an entity when it has the entity's key. A key such as `id` or `code` is in too many tables to say that, so when more than one has it, a column has to point. This example gives the warning W306:

```{.mermarch .fails}
entity member "Member" { means "Anyone with a card"; key member_id }
entity loan "Loan" { means "One book, borrowed once"; key loan_id }
members = dataset "Members" { member_id: string key }
```

### W307: tables that disagree about how many

This example gives the warning W307:

```{.mermarch .fails}
entity member "Member" { means "Anyone with a card"; key member_id }
entity loan "Loan" { means "One book, borrowed once"; key loan_id }
member -[shares "many to many"]-> loan
loans = dataset "Loans" { loan_id: string key; member_id: string -> member }
```

Each row is one loan with one member. Change the words to "one to many", or keep the pairs in a table of their own, with `grain loan, member`.

## Drawing

### E400: the layout failed

No way of placing the elements worked. That's a fault in Mermarch. Try another view, or `only` with fewer elements, and [report it](https://github.com/thomasteoh/mermarch/issues) with a small example.

### E401: nothing to draw

The file only defines things, such as terms and rules. `check` accepts that. `render` can't, unless there are entities, or terms and `view meaning`.

```{.mermarch .part file="words.mermarch"}
term net_sales "Net sales" { means "Sales less refunds"; owner "Finance" }
```

```{.run status=1}
mermarch check words.mermarch
mermarch render words.mermarch -o words.svg
```

### E402: an icon pack lacks an icon

`mermarch icons FOLDER FILE` reports each icon a file uses and the pack doesn't have. When drawing, the same thing is the warning `W402`. [Commands](commands.md#icons) has an example.

### E403: a page or request couldn't be written

A fault inside Mermarch while it was writing an HTML page or answering the browser package. Report it with the source.

### E404: a PNG or PDF couldn't be made

Mermarch drew the SVG and couldn't turn it into the other format. The message gives the reason. Write an SVG, and convert that with another tool if you need to.

### E405: text too small to print

`check` works out how big the titles would be if the drawing were shrunk to fit on A4. Below 6 points most people can't read them. This example gives the error E405:

```{.mermarch .fails}
direction right
form -> check -> price -> book -> pay -> receipt -> load -> sail -> unload -> sign
```

Show less with `only`, `depth` or `lines`, or set `min_text` if the drawing is for a screen. [Showing less](showing-less.md) has the ways to do it.

### E499: Mermarch stopped

Only the [browser package](browser.md) gives this one. The drawing hit a fault, and the package has already started again. Carry on, and report it if you can.

### W401: the drawing isn't quite what you asked for

The view left something out or moved it, and says what. You also get this when two settings can't both count, such as `focus` beside `view layers`, when `only` and `lines` between them leave nothing to draw, and for a `layout` on an element that holds nothing. This example gives the warning W401:

```{.mermarch .fails}
view entities
orders = dataset "Orders" { order_id: string key }
refunds = dataset "Refunds"
refunds -[data]-> orders
```

### W402: a picture, icon or character is missing

The drawing is still made, with a neutral icon or none. For a character, it means the bundled font doesn't have it, so each reader's machine picks its own. This example gives the warning W402:

```{.mermarch .fails}
web = app "Web shop" { icon "shop/basket" }
post = app "Post 📮"
```

[Icons and pictures](icons.md) covers packs. For characters, use [a font that has them](themes.md).

### W403: a theme's font can't be read

The file is a font by its first bytes, but broken inside. Mermarch uses its own font instead. Export the font again as TTF or OTF.

### W405: a note about lines left out

You asked for only some line styles, so this says what isn't there. It never fails a check, even with `--strict`. This example gives the note W405:

```{.mermarch .fails}
lines data
web = app "Web shop"
api = service "Orders API"
orders = dataset "Orders"
web -> api
api -[writes]-> orders
```

### W406: text will be small on paper

What `render`, `md` and `serve` say where `check` says `E405`.

### W407: too much for one page or check

An interactive page leaves out the view of each element when there are more than 1,000 of them. In the same way, `check` stops reading environments that aren't in use once they come to over 50,000 elements. The message says how to check the rest.

### W408: words inside a picture

An SVG icon or logo spells words out in a font it doesn't carry. PNG and PDF leave those words out. Convert the text to outlines in the program that made the picture.

## Themes and styles

[Themes](themes.md) and [styles](styles.md) explain the settings.

### E500: a theme or font can't be opened

This example gives the error E500:

```{.mermarch .fails}
theme drak
web -> api
```

A name with a dot in it is a file, and any other is one of the themes that come with Mermarch. A theme file can be 1 MB and a font 8 MB.

### E501: not a colour

Colours are `#` and six digits, in quotes. This example gives the error E501:

```{.mermarch .fails}
style dataset { fill "gold" }
orders = dataset "Orders"
```

### E502: a theme can't hold that

This example gives the error E502:

```{.mermarch .fails}
theme clean { colour "#FFFFFF" }
web -> api
```

It also covers elements in a theme file, `extends` that isn't the first line, and more than 1,000 style rules.

### E503: too hard to read

Mermarch measures the contrast between each colour and what's behind it. Text needs 4.5 and lines need 3. The four line styles also have to differ without colour. This example gives the error E503:

```{.mermarch .fails}
theme clean { muted "#C8D0D8" }
web -> api
```

Darken the colour, or lighten what's behind it, until the number in the message is reached.

### E504: a theme extends itself

```{.mermarch .part file="day.mermarch"}
extends "night.mermarch"
```

```{.mermarch .part file="night.mermarch"}
extends "day.mermarch"
```

This example gives the error E504:

```{.mermarch .fails}
theme "day.mermarch"
web -> api
```

### E505: a style that isn't defined

This example gives the error E505:

```{.mermarch .fails}
style external { border "#B3541E" }
bank = system "Card payments" { style externl }
```

### W501: a style nothing uses, or a font without files

You get this for a style whose name is close to a kind, because it's likely you meant the kind. This example gives the warning W501:

```{.mermarch .fails}
style datset { fill "#FFF3D6" }
orders = dataset "Orders"
```

A style in the drawing itself also gets this when no element has its name, tag, owner or domain. A style with a name of your own does nothing until an element asks for it, with `style name` inside its braces. For a tag, write `style tag name { ... }`. This example also gives the warning W501:

```{.mermarch .fails}
style critical { fill "#F4E1E1" }
orders = database "Orders" { tag critical }
```

It also warns when a theme names a font without its files. Mermarch can't measure such a font, so words may not fit their cards.

## Kinds and connections

[Your own kinds](own-kinds.md) explains properties.

### E601: a kind or type that can't work

This example gives the error E601:

```{.mermarch .fails}
kind bakery.oven : compute {
  trays: integer
  owner: text
}
main = bakery.oven "Main oven"
```

Properties can be `text`, `number`, `yes_no`, `duration`, `size`, `date` or `one_of(...)`. They can't share a name with a setting every element has, and the name is one word, such as `floor_area`.

### E602: the wrong sort of value

This example gives the error E602:

```{.mermarch .fails}
recover = requirement "Back within a day" { rto soon }
```

It also covers a waiver whose `until` isn't a date.

### E603: something a kind needs is missing

This example gives the error E603:

```{.mermarch .fails}
kind bakery.oven : compute {
  site: text { needed yes }
}
main = bakery.oven "Main oven"
```

### E604: an element with no kind

Only with `--strict`. Every box has to be declared.

```{.mermarch .part file="sketch.mermarch"}
web = app "Web shop"
web -> api
```

```{.run status=1}
mermarch check sketch.mermarch
mermarch check sketch.mermarch --strict
```

### W601: a relation between the wrong kinds

This example gives the warning W601:

```{.mermarch .fails}
orders = dataset "Orders"
customers = dataset "Customers"
orders -[member_of]-> customers
```

The line is drawn anyway, but lineage and access may not follow it.

### W602: an arrow that could mean two things

Only with `--strict`, where it's an error. A plain arrow between two kinds takes the one relation that fits them. When there are several, name one.

```{.mermarch .part file="hosting.mermarch"}
orders = dataset "Orders"
lake = storage "Lake"
orders -> lake
```

```{.run status=1}
mermarch check hosting.mermarch --strict
```

### W603: a property with the name of a relation

In a rule, `s.stores` gives everything stored in `s`. A property called `stores` would hide that for this kind. This example gives the warning W603:

```{.mermarch .fails}
kind shop : app { stores: number }
main = shop "Main shop" { stores 3 }
```

Give the property another name, such as `store_count`.

## Data

[Lineage](lineage.md) and [data](data.md) cover the settings behind these.

### E701: a column that isn't there

This example gives the error E701:

```{.mermarch .fails}
raw = dataset "Raw orders" { order_id: string key }
clean = dataset "Clean orders" {
  order_id: string key { from raw.orderid }
}
```

### E702: classes reach too many places

A class follows columns downstream, and here there were too many paths to follow in reasonable time. Say where columns come from with `from`, so Mermarch doesn't have to assume every column feeds every other.

### E704: a promised time can't be met

Mermarch adds up `starts` and `takes` along the data lines and compares them with `ready_by`. This example gives the error E704:

```{.mermarch .fails}
load = pipeline "Nightly load" { starts "05:00"; takes 3h }
sales = report "Morning sales" { ready_by "07:00" }
load -[serves]-> sales
```

### E705: a contract promises what the data doesn't have

This example gives the error E705:

```{.mermarch .fails}
orders = dataset "Orders" { order_id: string }
feed = contract "Orders feed" { order_id: string; email: string }
crm = system "Customer system"
orders -[data]-> feed
feed -[data]-> crm
```

### W703: an incremental load with nothing to go by

This example gives the warning W703:

```{.mermarch .fails}
orders = dataset "Orders" { order_id: string key }
load = pipeline "Load orders" { mode incremental }
orders -[data]-> load
```

Mark a column with `watermark yes`, or say how changes arrive with `capture` on the source.

### W704: too many schedules to check

Some `ready_by` times weren't looked at. Check a smaller file, or one part of the design at a time.

### W706: no network path

Both ends run somewhere, and no `connects_to` line joins the two places. This example gives the warning W706:

```{.mermarch .fails}
orders = source "Orders"
load = pipeline "Load orders"
shop_server = compute "Shop server"
cloud = compute "Cloud cluster"
hub = network "Hub"
orders -[data]-> load
orders -[runs_on]-> shop_server
load -[runs_on]-> cloud
cloud -[connects_to]-> hub
```

It only appears once at least one of the two places has a `connects_to` line, so a file that doesn't describe networks stays quiet.

### W707: some column lines aren't drawn

Columns come from so many datasets that the lines between them were cut short. The lineage itself is complete, so `mermarch trace` still answers. Draw part of it with `only` or `trace`.

### W708: an environment leaves out a column's source

The column still says where it comes from, and that place isn't in this environment, so the lineage stops there. Give it another source in the same environment, or leave the column's dataset out too.

### W709: a name that means the nearer of two

A dataset and one outside it have the same name, and a column names it. The nearest wins, so the column comes from its own dataset. This example gives the warning W709:

```{.mermarch .fails}
orders = dataset "Orders from the shop" { email: string }
lake = group "Lake" {
  orders = dataset "Orders" {
    email: string
    contact: string { from orders.email }
  }
}
```

If that's right, write the whole path, `lake.orders.email`. If not, give one dataset another name.

## Governance

[Requirements and decisions](requirements.md), [rules](rules.md) and [access](access.md) explain these. Commands other than `check` print a one-line count instead of the full list.

### E801: a decision nobody has made

A requirement calls for a pattern, and no decision has chosen it. Mermarch never chooses for you. This example gives the error E801:

```{.mermarch .fails}
orders = database "Orders"
recover = requirement "Lose at most an hour" { rpo 1h }
recover -[applies_to]-> orders
pattern copy "Second copy" {
  for r in every requirement where r.rpo <= 1h
  for d in r.applies_to where d is database
  cost medium
  make {
    spare[d] = database "Copy of {d.label}"
    d -[data]-> spare[d]
  }
}
```

### E802: a decision that's out of date

The requirement or the design changed, so the chosen pattern doesn't apply any more. Here the target was relaxed to a day. This example gives the error E802:

```{.mermarch .fails}
orders = database "Orders"
recover = requirement "Lose at most a day" { rpo 24h }
recover -[applies_to]-> orders
pattern copy "Second copy" {
  for r in every requirement where r.rpo <= 1h
  for d in r.applies_to where d is database
  make { spare[d] = database "Copy of {d.label}" }
}
adr1 = decision "Keep a second copy" { addresses recover; choose copy; because "Restores take six hours" }
```

### E803: a decision chooses a pattern that doesn't exist

This example gives the error E803:

```{.mermarch .fails}
recover = requirement "Lose at most an hour" { rpo 1h }
adr1 = decision "Keep a second copy" { addresses recover; choose copy }
```

An option that isn't a pattern goes in quotes, such as `choose "Buy the hosted service"`.

### E804: a decision that doesn't say what it's for

This example gives the error E804:

```{.mermarch .fails}
orders = database "Orders"
recover = requirement "Lose at most an hour" { rpo 1h }
recover -[applies_to]-> orders
pattern copy "Second copy" {
  for r in every requirement where r.rpo <= 1h
  for d in r.applies_to where d is database
  make { spare[d] = database "Copy of {d.label}" }
}
adr1 = decision "Keep a second copy" { choose copy }
```

### E805: decisions that disagree

This example gives the error E805:

```{.mermarch .fails}
orders = database "Orders"
recover = requirement "Lose at most an hour" { rpo 1h }
recover -[applies_to]-> orders
pattern copy "Second copy" {
  for r in every requirement where r.rpo <= 1h
  for d in r.applies_to where d is database
  make { spare[d] = database "Copy of {d.label}" }
}
adr1 = decision "Keep a second copy" { addresses recover; choose copy }
adr2 = decision "Rely on backups" { addresses recover; choose "Restore from backup"; over copy }
```

### E806: a pattern makes one name twice

Each match needs its own key. This example gives the error E806:

```{.mermarch .fails}
orders = database "Orders"
stock = database "Stock"
recover = requirement "Lose at most an hour" { rpo 1h }
recover -[applies_to]-> orders
recover -[applies_to]-> stock
pattern copy "Second copy" {
  for r in every requirement where r.rpo <= 1h
  for d in r.applies_to where d is database
  make { spare = database "Copy of {d.label}" }
}
adr1 = decision "Keep a second copy" { addresses recover; choose copy }
```

Write `spare[d]`.

### E810 and W810: a broken rule

`E810`, or `W810` when the rule has `severity warning`. This example gives the error E810 and the warning W810:

```{.mermarch .fails}
rule owned "Every dataset has an owner" {
  for d in every dataset
  needs d.owner
  says "{d} has no owner"
}
rule described "Datasets say what they hold" {
  for d in every dataset
  needs d.detail
  severity warning
}
orders = dataset "Orders"
```

### E811: a waiver that isn't complete

This example gives the error E811:

```{.mermarch .fails}
rule owned "Every dataset has an owner" {
  for d in every dataset
  needs d.owner
}
orders = dataset "Orders"
waive owned on orders { because "Moving teams" }
```

### E812: a waiver that has ended

`check` compares `until` with today, or with the date you give as `--today`. This example gives the error E812:

```{.mermarch .fails today=2026-12-26}
rule owned "Every dataset has an owner" {
  for d in every dataset
  needs d.owner
}
orders = dataset "Orders"
waive owned on orders { because "Moving teams"; by "Head of data"; until "2026-06-30" }
```

### W811: a rule asks for a mark that nothing has

`has` looks for a class, a tag, a setting or a column. When there's nothing by that name in the design, the test can never hold, and a rule meant to stop something passes everything. This example gives the warning W811:

```{.mermarch .fails}
class pii "Personal data"
members = dataset "Members" { email: string { class pii } }
rule kept_out "No personal data" { for c in every column where c has pi }
```

### W813: a waiver that isn't needed

Nothing on the element breaks the rule, or nothing here has that name. You also get this for a waiver on a container that holds something the rule looks at, but not what the problem is about. This example gives the warning W813:

```{.mermarch .fails today=2026-12-26}
rule owned "Every dataset has an owner" {
  for d in every dataset
  needs d.owner
}
orders = dataset "Orders" { owner "Data team" }
waive owned on orders { because "Moving teams"; by "Head of data"; until "2027-06-30" }
```

### W814: a rule with nothing to check

The first `for` line of the rule matches nothing, so the rule passes without checking anything. Often it asks for the wrong kind. This example gives the warning W814:

```{.mermarch .fails}
rule owned "Every database has an owner" {
  for d in every database
  needs d.owner
}
orders = dataset "Orders"
```

Rules from an included file don't get this, and nor does a file with environments.

### W820: a control with no evidence

This example gives the warning W820:

```{.mermarch .fails}
control masking "Data masking" { framework "ISO 27001"; clause "A.8.11" }
orders = dataset "Orders"
```

### W830: access given straight to a person

This example gives the warning W830:

```{.mermarch .fails}
sam = person "Sales analyst"
sales = dataset "Daily sales" { tone gold }
sam -[grants]-> sales "read only"
```

### W831: access to raw data

This example gives the warning W831:

```{.mermarch .fails}
analysts = role "Analysts"
raw = dataset "Raw orders" { tone bronze }
analysts -[grants]-> raw "read only"
```

## Problems with a command

A wrong option or a missing file isn't about your source, so it has no code. The command stops with exit code 2.

```{.run status=2}
mermarch render shop.mermarch -o shop.svg
mermarch render hire.mermarch --them dark
mermarch rendr hire.mermarch
```

## See also

- [Checking designs in CI](ci.md)
- [Troubleshooting](troubleshooting.md), for drawings that work and look wrong
- [Settings](settings.md)
- [Commands](commands.md)
