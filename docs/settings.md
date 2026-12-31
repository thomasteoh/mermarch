# Settings

Every word you can set in a Mermarch file, grouped by where it's allowed, with its values and what happens if you leave it out.

A setting is a word and a value. There's no equals sign, because `=` declares an element.

```mermarch
title "Loans desk"
direction right
desk = app "Loans desk" { owner "Lending team"; status planned }
books = database "Books on loan" { icon "folder" }
desk -[writes]-> books { weight 3 }
```

Here `title` and `direction` belong to the file, `owner`, `status` and `icon` to an element, and `weight` to a connection. Settings on one line are separated by semicolons.

The place matters. A word that's right in one place is an error in another, and the message says where it belongs:

```{.mermarch .fails}
desk = app "Loans desk" {
  direction down
}
```

A word nobody knows is an error, with the closest match:

```{.mermarch .fails}
desk = app "Loans desk" { onwer "Lending team" }
```

## At the top of a file

These describe the drawing as a whole.

| Setting | Values | If you leave it out | More |
|---|---|---|---|
| `title` | Text. It names the file and the page, and a standalone picture shows it | No title | [Language](language.md) |
| `alt` | Text for people who can't see the drawing | It's written from the model | [Language](language.md) |
| `logo` | A picture | No logo | [Themes](themes.md) |
| `theme` | `clean`, `blueprint`, `dark`, `print`, `soft`, a file, or a block | `clean`, or what the [project file](project-file.md) says | [Themes](themes.md) |
| `interact` | A block, [below](#interact) | The defaults below | [Interactive](interactive.md) |
| `min_text` | A size in points, such as `5` | 6 | [Below](#smaller-text) |
| `legend` | `bottom`, `top`, `left`, `right`, `none` | `bottom` | [Pictures that stand alone](standalone.md) |
| `caption` | Text, for a standalone picture | No caption | [Pictures that stand alone](standalone.md) |
| `footer` | 1 to 6 texts, for a standalone picture | No footer | [Pictures that stand alone](standalone.md) |
| `border` | `on`, `off`, for a standalone picture | `on` | [Pictures that stand alone](standalone.md) |
| `use` | The name of one environment | None. `--env` wins over it | [Environments](environments.md) |

These choose what's drawn.

| Setting | Values | If you leave it out | More |
|---|---|---|---|
| `view` | `flow`, `layers`, `map`, `board`, `concepts`, `entities`, `matrix`, `transit`, `meaning`, `focus` | `flow` | [Views](views.md) |
| `depth` | A number of levels of containers, or `all` | `all` | [Showing less](showing-less.md) |
| `only` | Names, or `all` | Everything | [Showing less](showing-less.md) |
| `focus` | A name | Nothing | [Focus](focus.md) |
| `hops` | A number of steps from the focus | 3 | [Focus](focus.md) |
| `lines` | `requests`, `data`, `access`, `operations`, `all`, or several | `all` | [Showing less](showing-less.md) |
| `follow` | The name of a trace, or `none` | Nothing | [Traces](traces.md) |
| `show` | `columns`, `keys`, `formulas`, `none` | Boxes without columns | [Data](data.md) |
| `labels` | `inline`, `numbered` | Numbered once there are more than six labels, or a long one | [Labels](labels.md) |

And these say where things go.

| Setting | Values | If you leave it out | More |
|---|---|---|---|
| `direction` | `right`, `down` | Whichever prints larger on a page | [Positions](positions.md) |
| `layout` | `grid`, `grid 3`, `flow` | `flow` | [Positions](positions.md) |
| `row`, `column` | Two or more names | Nothing is lined up | [Positions](positions.md) |
| `columns`, `bands` | Names in quotes, for the board | A board needs `columns` | [Board](board.md) |

`direction` also takes the letters Mermaid uses: `LR`, `TB` and `TD`. Other directions aren't supported.

Set `direction` yourself once a drawing is in a document. Left alone, adding one box can flip the whole drawing on its side, because the other direction now prints larger.

## Things you define at the top

Each of these starts a definition. They belong at the top level, outside any element.

| Word | What it defines | More |
|---|---|---|
| `kind` | A kind of element of your own | [Your own kinds](own-kinds.md) |
| `type` | A column type | [Your own kinds](own-kinds.md) |
| `module` | A part you can use many times | [Modules](modules.md) |
| `environment` | How one copy of the system differs | [Environments](environments.md) |
| `view NAME "Title" { }` | A saved drawing | [Views](views.md) |
| `trace` | A numbered story, or a column to follow | [Traces](traces.md) |
| `style` | How some elements look | [Styles](styles.md) |
| `term` | What a business word means | [Terms](terms.md) |
| `entity` | A thing the business keeps records about | [Entities](entities.md) |
| `class` | A kind of sensitive data | [Personal data](personal-data.md) |
| `rule` | A check of your own | [Rules](rules.md) |
| `waive` | One exception to a rule | [Rules](rules.md) |
| `control` | A clause of a standard and its evidence | [Governance](governance.md) |
| `pattern` | A way to meet a requirement | [Requirements](requirements.md) |
| `ref` | A source to cite | [Labels](labels.md) |
| `moved A to B` | A new name for an old element | [Commands](commands.md) |

`include`, `let`, `for`, `if` and `else` can go at the top or inside a container. See [modules](modules.md) and [values](values.md).

## On an element

Any element takes these.

| Setting | Values | If you leave it out | More |
|---|---|---|---|
| `label` | Text | The name | [Elements](elements.md) |
| `detail` | Text | No second line | [Elements](elements.md) |
| `meta` | Plain text, such as an ID | Nothing | [Elements](elements.md) |
| `product` | Plain text, such as PostgreSQL | The kind's product, or nothing | [Elements](elements.md) |
| `tip` | Text for the interactive page | Nothing | [Elements](elements.md) |
| `owner` | Text | The container's owner | [Elements](elements.md) |
| `domain` | Text | The container's domain | [Map](map.md) |
| `status` | `live`, `planned`, `unconfirmed` | `live` | [Elements](elements.md) |
| `tone` | `bronze`, `silver`, `gold`, `good`, `warn`, `bad` | None | [Elements](elements.md) |
| `tag` | One or more words | None | [Styles](styles.md) |
| `layer` | `intent`, `business`, `application`, `data`, `platform`, `governance` | The kind's layer | [Layers](layers.md) |
| `ref` | Names of sources | None | [Labels](labels.md) |
| `class` | Names of classes | None | [Personal data](personal-data.md) |

These change how it looks and where it goes.

| Setting | Values | If you leave it out | More |
|---|---|---|---|
| `icon` | A built-in name, a file or a pack icon | The kind's icon | [Icons](icons.md) |
| `picture` | A picture file | None | [Icons](icons.md) |
| `alt` | Words for the picture | The label | [Icons](icons.md) |
| `look` | `card`, `bar`, `solid`, `outline`, `plain`, `tile`, `icon` | `card` | [Styles](styles.md) |
| `shape` | `box`, `round`, `cylinder`, `cut`, `fold` | `box` | [Styles](styles.md) |
| `style` | Names of styles | None | [Styles](styles.md) |
| `layout` | `grid`, `grid 3`, `flow`, on a container | `flow` | [Positions](positions.md) |
| `row`, `column` | Names, in a container | Nothing | [Positions](positions.md) |
| `at` | A board column, and a band | Worked out from the lines | [Board](board.md) |

Every kind also has these properties, which you can compare in a rule or read in a table.

| Property | Values |
|---|---|
| `cost`, `region`, `version` | Text |
| `retention` | A length of time, such as `90d` or `7y` |
| `rto`, `rpo` | A length of time, such as `4h` |

A kind can add more: a `database` takes `replication`, and a `requirement` takes `priority`. [Kinds](kinds.md) lists them for each one.

You can set each of these once. Setting `owner` twice is an error, because the last one winning would hide a disagreement between two files:

```{.mermarch .fails}
desk = app "Loans desk" { owner "Lending team" }
extend desk { owner "Systems team" }
```

`tag`, `ref`, `class` and `style` are lists, so a second one adds to the first. An environment is allowed to replace a value, because that's what it's for.

### On a dataset or metric

| Setting | Values | More |
|---|---|---|
| `NAME: TYPE` | A column, with its own settings [below](#on-a-column) | [Data](data.md) |
| `grain` | The columns that make a row unique | [Data](data.md) |
| `formula` | The sum in words or SQL | [Terms](terms.md) |
| `means` | The term it measures | [Terms](terms.md) |
| `unit` | What it's counted in | [Terms](terms.md) |

### On a decision

| Setting | Values | More |
|---|---|---|
| `addresses` | Names of requirements | [Requirements](requirements.md) |
| `choose` | A pattern, or words in quotes | [Requirements](requirements.md) |
| `over` | What was turned down | [Requirements](requirements.md) |
| `because` | The reason | [Requirements](requirements.md) |
| `decided` | A date such as `2026-04-14` | [Requirements](requirements.md) |

## On a connection

| Setting | Values | If you leave it out |
|---|---|---|
| `head` | `none`, `arrow`, `open`, `hollow`, `diamond`, `circle`, `bar`, `many` | `arrow` for requests and data, `open` for access, `hollow` for operations |
| `tail` | The same | `none` |
| `tip` | Text for the interactive page | Nothing |
| `status` | `live`, `planned`, `unconfirmed` | `live` |
| `weight` | 1 to 5 | Each line style has its own width |
| `volume` | An amount, such as `"40 GB/day"` | No effect on the width |

```mermarch
direction right
till = app "Till"
sales = queue "Sales"
stock = database "Stock"
till -> sales { volume "40 GB/day" }
sales -> stock { volume "5 GB/day"; tail circle; status planned }
```

The label goes after the arrow and isn't a setting. [Connections](connections.md) covers arrows and relations.

## On a column

```{.mermarch}
class pii "Personal"
term total "Order total" { means "What the customer paid"; owner "Finance" }
raw = dataset "Raw orders" {
  id: int key
  email: text { class pii; null no }
  paid: decimal { unit "AUD" }
}
orders = dataset "Orders" {
  id: int key { from raw.id }
  email: text { from raw.email; how "hashed"; masks pii }
  paid: decimal { from raw.paid; means total; unit "AUD" }
}
raw -[derives]-> orders
show columns
```

| Setting | Values | More |
|---|---|---|
| `key` | On its own, after the type | [Data](data.md) |
| `-> NAME` | The entity it points at | [Entities](entities.md) |
| `from` | Columns it comes from, or `none` | [Lineage](lineage.md) |
| `how` | What was done to it, in words | [Lineage](lineage.md) |
| `watermark` | `yes`, `no`. Marks what an incremental load goes by | [Lineage](lineage.md) |
| `class` | Names of classes | [Personal data](personal-data.md) |
| `masks` | Classes that stop here | [Personal data](personal-data.md) |
| `means` | A term | [Terms](terms.md) |
| `note` | What it holds, in words | [Data](data.md) |
| `unit` | Text | [Terms](terms.md) |
| `balance` | `yes`, `no`. A balance can't be added up over time | [Terms](terms.md) |
| `null` | What an empty value means. `yes` if it can be empty, `no` if it never is | [Data](data.md) |
| `values` | The values it can hold | [Data](data.md) |

A `type` takes all of these except `key`, `->` and `from`, and every column of that type gets them.

## In a view

A named view takes the settings that change one drawing and leaves alone the ones that describe the model.

```{.mermarch .wide}
desk = app "Loans desk"
books = database "Books on loan"
report = report "Overdue books"
desk -[writes]-> books -[data]-> report

view overdue "What the overdue report needs" {
  as flow
  direction right
  only books, report
  labels inline
}
```

| Allowed in a view | Not allowed |
|---|---|
| `as` for the type of drawing, `title`, `direction`, `depth`, `labels`, `show`, `hops`, `lines`, `min_text`, `theme`, `interact`, `only`, `focus`, `trace`, `why`, `follow`, `use`, `logo`, `alt`, `layout`, `style` | `columns`, `bands`, `ref` and definitions such as `term`, `entity`, `class` and `control`. Every view shares them |

`trace X up` or `trace X down` follows a column or element, and `why X` keeps only the reasons for an element. The same words work at the top of a file for a drawing with one purpose.

`columns` describes the model's board, so putting it in a view is an error:

```{.mermarch .fails}
desk = app "Loans desk"
view board { as board; columns "Now", "Later" }
```

## In an environment

An environment takes the file's own settings, elements, connections, styles, `for` and `if`, and two words that belong to it.

| Setting | What it does |
|---|---|
| `extend NAME { }` | Adds or replaces settings on an element |
| `without NAMES` | Leaves elements out |

It can't hold definitions or `include`. See [environments](environments.md).

## In a style

What a style picks comes first: a kind, `all`, `containers`, a name of your own, or one of `tag`, `layer`, `status`, `domain`, `owner` and `tone` with a value.

| Setting | Values |
|---|---|
| `fill`, `border`, `ink`, `accent` | A colour, such as `"#EAF3FA"` |
| `look`, `shape` | As for [an element](#on-an-element) |
| `dash` | `solid`, `dashed`, `dotted`, `long` |
| `texture` | `none`, `hatch`, `crosshatch`, `dots`, `lines` |
| `opacity` | 0.1 to 1 |
| `icon` | An icon |
| `hide` | `icon`, `detail`, `meta`, `nothing` |
| `key` | Words for the legend |

When two styles set the same thing, the later one in this order wins: `all`, `containers`, kind, `layer`, `domain`, `owner`, `tone`, `tag`, `status`, name. See [styles](styles.md).

## In a theme

These go in a `theme { }` block or a theme file. The defaults are those of `clean`.

| Setting | Values | Default |
|---|---|---|
| `extends` | A theme name or file | `clean` |
| `paper` | A colour | `#FFFFFF` |
| `ink` | A colour | `#18242F` |
| `muted` | A colour | `#566472` |
| `border` | A colour | `#C5CED6` |
| `card` | A colour | `#FFFFFF` |
| `surfaces` | Two colours | `#F4F6F8`, `#E9EDF1` |
| `glyph` | A colour | `#0A5C8F` |
| `badge` | A colour | `#18242F` |
| `radius` | 0 to 16 | 6 |
| `density` | `normal`, `compact` | `normal` |
| `font sans` | A name, then files for regular, semibold and italic | Comes with the program |
| `font mono` | A name, then a file | Comes with the program |
| `layer NAME` | A colour | One for each layer |
| `regions` | 1 to 24 colours | Six, which take turns |
| `style` | A style block | None |
| `interact` | A block, [below](#interact) | None |

`line` has a block for each of the four line styles:

| `line` | `colour` | `width` | `dash` |
|---|---|---|---|
| `requests` | `#4A5966` | 1.5 | `solid` |
| `data` | `#0A6FB5` | 2 | `solid` |
| `access` | `#8045A8` | 1.5 | `dashed` |
| `operations` | `#6B7782` | 1.5 | `dotted` |

Widths go from 0.75 to 4. `color` works as well as `colour`. Colours too close to their background are an error, and [themes](themes.md) gives the limits.

## Interact

What an [interactive page](interactive.md) does. It has no effect on a still picture.

| Setting | Values | Default |
|---|---|---|
| `tooltips` | `full`, `brief`, `off` | `full` |
| `flow` | `hover`, `always`, `off` | `hover` |
| `highlight` | `on`, `off` | `on` |
| `reach` | A number of steps, or `all` | 1 |
| `speed` | `slow`, `normal`, `fast` | `normal` |

## In the other definitions

| In | Settings | More |
|---|---|---|
| `term` | `means`, `owner`, `also` | [Terms](terms.md) |
| `entity` | `means`, `owner`, `key`, `domain` | [Concepts](concepts.md) |
| An arrow between entities | `means` | [Concepts](concepts.md) |
| `class` | `means`, `owner` | [Personal data](personal-data.md) |
| `control` | `framework`, `clause`, `owner`, `evidence` | [Governance](governance.md) |
| `rule` | `for`, `needs`, `says`, `severity` (`error` or `warning`, default `error`) | [Rules](rules.md) |
| `waive` | `because`, `by`, `until`. All three are needed | [Rules](rules.md) |
| `pattern` | `for`, `cost`, `downside`, `make` | [Requirements](requirements.md) |
| `kind` | `icon`, `layer`, and properties | [Your own kinds](own-kinds.md) |
| `module` | `given` | [Modules](modules.md) |

A kind's property names a type: `text`, `number`, `yes_no`, `duration`, `size`, `date` or `one_of(...)`. A block after it takes `default`, `needed` (`yes` or `no`), `matching` for text, and `says` for the message. A module's `given` takes the same types, and `list`, `element` and `elements`. A list can only have a `default`.

```mermarch
kind truck: compute {
  icon "server"
  axles: number { default 2 }
  fuel: one_of(diesel, electric) { needed yes }
}
t1 = truck "Truck 1" { fuel electric }
```

## Smaller text

Mermarch won't draw words that would print under 6 points on an A4 page. It warns and tells you what to split. `min_text 5` accepts smaller words for a drawing you'll only see on a screen. Anything above 6 has no effect.

## See also

- [Kinds](kinds.md), for the properties each kind adds.
- [Commands](commands.md), for options such as `--view` and `--theme` that win over the file.
- [Errors and warnings](problems.md), for E205, E213 and E216.
