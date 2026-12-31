# Labels

What the words on cards and lines can hold: Markdown, formulas, line breaks, special characters, other scripts, and references to sources.

Labels, details, tips and the words on a connection all take a little Markdown and one-line LaTeX.

```{.mermarch .wide}
direction right
sales = dataset "Daily sales" "**7 years**, one row per `store_id`"
model = service "Forecast" "$y_t = \alpha x_t + (1 - \alpha) y_{t-1}$"
sales -[data]-> model "*Nightly*"
```

## Markdown

| Write | Get |
|---|---|
| `**words**` | Bold |
| `*words*` | Italics |
| `` `words` `` | A fixed-width font, for names of things in code |
| `<br>` or `\n` | A new line |
| `[^name]` | A [reference mark](#references-and-citations) |

That's all of it. A drawing has no room for headings, lists, links or tables, so their signs stay as they are. Underscores are left alone too, because names such as `store_id` are full of them.

```mermarch
layout grid 1
a = app "Till<br>North Street" "Runs `till_v2` on *two* screens"
b = service "Prices" "**Read only** after\n6pm on Saturdays"
c = dataset "Not_a_style" "2 * 3 and snake_case_name"
```

Where bold and italics overlap, you get bold. A star with a space after it stays a star. A label on a card is already bold, so use italics or code to pick words out there, and bold in details.

Settings that hold an exact value, such as `meta` and `owner`, are plain text. What you write is what you see.

## Formulas

Put LaTeX between dollar signs. It's drawn as text, in the same font, on one line.

```{.mermarch .wide}
layout grid 2
a = metric "Forecast error" "$\text{MAPE} = \frac{1}{n} \sum_{t=1}^{n} |e_t|$"
b = metric "Service level" "$P(D \le s) \ge 0.95$"
c = dataset "Volume, $\text{m}^3$" "$\sigma^2 \approx 4.2$"
d = service "Reorder" "$q^* = \sqrt{2 k d}$"
```

| Kind | Supported |
|---|---|
| Raised and lowered | `x^2`, `y_{t-1}`, one level deep |
| Fractions | `\frac{a}{b}`, `\dfrac`, `\tfrac`, drawn as a/b with brackets where they're needed |
| Roots | `\sqrt{x}`. No cube roots |
| Greek | `\alpha` to `\omega`, and the capitals that differ from Latin letters |
| Comparing | `\le`, `\ge`, `\ne`, `\approx`, and `\leq`, `\geq`, `\neq` |
| Joining | `\times`, `\cdot`, `\pm`, `\to`, `\rightarrow`, `\leftarrow` |
| Large signs | `\sum`, `\prod`, `\int`, `\partial`, `\infty`, `\ldots`, `\prime` |
| Names | `\log`, `\ln`, `\exp`, `\min`, `\max`, `\sin`, `\cos`, `\tan` |
| Words | `\text{}`, `\mathrm{}`, `\operatorname{}`, `\mathit{}`, and `\mathbf{}` or `\textbf{}` for bold |
| Spaces | `\,` `\;` `\:` `\quad`. `\left` and `\right` are accepted and ignored |

Anything else is an error, because a formula that's quietly wrong is worse than none:

```{.mermarch .fails}
model = service "Forecast" "$\hat{y} = X \beta$"
```

Put matrices, tall fractions and anything longer than a card in the text around the drawing.

### Money

A dollar sign starts a formula only when there's no space after it, and there's a closing one with no space before it and no digit after it. So prices mostly look after themselves. Write `\$` when they don't.

```mermarch
layout grid 1
a = app "Gift cards" "From $5 to $100"
b = app "Bundles" "\$x\$ isn't a formula"
```

## Special characters

These work in any text in quotes.

| Write | For |
|---|---|
| `\"` | A quote mark |
| `\\` | A backslash |
| `\{` and `\}` | A brace that isn't a [value](values.md) |
| `\*`, `` \` ``, `\$`, `\<`, `\[` | That sign, with no Markdown or LaTeX meaning |
| `\n` | A new line |
| `\u{2192}` | Any character by its code. This one's an arrow |

```mermarch
layout grid 1
a = app "The \"new\" till" "Path C:\\shop \u{2192} office"
b = dataset "Template" "Holds \{name}, and 5 \* 3"
```

Inside a formula, braces and backslashes belong to LaTeX, so `$x_{t}$` needs no escaping. Outside one, `{name}` is replaced by a value. If there's no such value, that's an error:

```{.mermarch .fails}
note = dataset "Email template" "Dear {name}, your order is ready"
```

Braces around anything that isn't a name, such as `{not a name}`, are left alone. Control characters, which can arrive when you paste from a terminal, are an error with a line number. They'd make a file that won't open.

## Long words and long labels

Text wraps to its card. A card gets wider up to a point, then the words go onto more lines. There's a limit, so one long description can't take over a drawing.

| Words | Most lines |
|---|---|
| Label on a card | 3 |
| Detail on a card | 4 |
| Label on a container | 2 |
| Detail on a container | 1 |

```mermarch
layout grid 1
a = dataset "fct_daily_sales_by_store_and_product" "A name with no spaces breaks after an underscore"
b = app "Self-service checkout for large trolleys" "A name with spaces breaks between words"
```

Past the limit the end is left off with `…`, and a warning says where. Nothing is cut without a warning like this one:

```{.mermarch .fails}
till = app "Till" "Takes cash, cards, gift cards, phones and watches, prints a receipt or sends one by text message, opens the drawer, weighs fruit, checks the age of a buyer when it needs to, and tells the office at the end of the day"
```

Move the rest to `tip`, which has no limit and shows on the interactive page. On lines, long labels become [numbered steps](connections.md#numbered-steps).

## Scripts and fonts

The built-in fonts, Source Sans 3 and JetBrains Mono, cover Latin with its accents, Greek, and common symbols. They travel with the tool, so a drawing looks the same on every machine.

```mermarch
layout grid 1
a = app "Café Zürich" "Crêpes, 3½ €, naïve"
b = app "Κατάστημα" "Ελληνικά"
```

For any other script you're warned, because the character would come from whatever font the reader has:

```{.mermarch .fails}
shop = app "店舗" "Tokyo"
```

Give your theme a font that has the script, with its files, and the warning goes. [Themes](themes.md) shows how.

## References and citations

A design often rests on a document: a policy, a decision, a price list. Define a source once at the top level with `ref`, then cite it by name. Mermarch gives it a letter and lists it under the drawing.

```{.mermarch .wide}
direction right
ref returns "Returns policy, section 4" "https://example.com/policies/returns"
ref capacity "Peak load test, March"

till = app "Till" "Refunds for 30 days [^returns]"
api = service "Orders API" { ref capacity }
db = database "Orders"
till -> api "Refund [^returns]"
api -[writes]-> db
```

There are two ways to cite.

| Write | The mark goes |
|---|---|
| `[^returns]` in any label, detail, tip or line | Where you put it |
| `ref returns` in an element, or `ref returns, capacity` | At the end of the label |

A definition is `ref name "What it is" "https://..."`. The address is optional, and it has to start with `http://` or `https://`. The name can't hold spaces or slashes.

Letters follow the order of first use, elements before lines. Every view of one file gives a source the same letter, so figure 2 and figure 5 agree. A source nobody cites isn't listed.

Citing something you haven't defined is an error, and the message gives you the line to add:

```{.mermarch .fails}
till = app "Till" "Refunds for 30 days [^returns]"
```

### Citations in a document

If your document has a bibliography, put a pandoc citation in the words of a `ref`.

```{.mermarch .source}
ref smooth "[@example2024, p. 4]"
model = service "Forecast" "Smoothed [^smooth]"
```

With the pandoc filter, the citation joins your bibliography and the reference list moves into the caption. On its own, the drawing shows "example2024, p. 4". `--no-refs` leaves the list off when something else prints it, and `mermarch refs FILE` writes it as JSON. See [in your documents](documents.md).

## In practice

A stock forecast for a chain of shops, with a formula where it matters and a source for each claim.

```{.mermarch .wide}
title "Stock forecast"
direction right
ref policy "Records policy, section 2" "https://example.com/policies/records"
ref test "Forecast test, spring"

sales = dataset "Daily sales" "**7 years** [^policy]" { meta "sales.daily" }
model = pipeline "Forecast" "$f_t = \alpha s_t + (1 - \alpha) f_{t-1}$" { ref test }
check = metric "Error" "Alert when $|e_t| \ge 15\%$"
order = app "Order list" "Ready by 6am"
sales -[data]-> model "Nightly"
model -[data]-> check
model -[data]-> order "$k \le 28$ days"
```

## See also

- [Elements](elements.md#label-detail-meta-and-tip) says which words go where.
- [Values and loops](values.md) puts values into text.
- [In your documents](documents.md) covers captions and bibliographies.
- [Themes](themes.md) changes the fonts.
