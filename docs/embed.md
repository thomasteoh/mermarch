# Drawings on your own site

One script tag draws every `mermarch` block on a web page, in the reader's browser, with no build step and no server of yours involved.

```html
<script type="module" src="https://thomasteoh.github.io/mermarch/js/embed.js"></script>

<pre class="mermarch">
direction right
shop = app "Web shop"
orders = database "Orders"
shop -[writes]-> orders
</pre>
```

This page uses that script. The next drawing was made in your browser just now:

```{=html}
<script type="module" src="../js/embed.js"></script>
<pre class="mermarch">
direction right
shop = app "Web shop"
orders = database "Orders"
shop -[writes]-> orders
</pre>
```

The source never leaves the page. The script fetches Mermarch once, about 2.5 MB compressed, and the browser keeps it for next time. Nothing is fetched on a page with no drawings, and a drawing far down a long page waits until someone scrolls near it.

## Three ways to write one

| Write | When |
|---|---|
| `<pre class="mermarch">` | You write the HTML yourself |
| A Markdown block marked `mermarch` | Your site is made from Markdown. The script finds `<code class="language-mermarch">`, which most Markdown tools write |
| `<mermarch-diagram>` | You want the source in its own file, or any of the settings below |

In HTML, write `<` in a label as `&lt;`. The arrows `->` need nothing special.

## The mermarch-diagram element

```html
<mermarch-diagram src="design/platform.mermarch" view="layers" alt="Our platform in layers"></mermarch-diagram>
```

| Attribute | What it does |
|---|---|
| `src` | The file to draw. Without it, the element draws the text inside itself |
| `view` | The type of drawing: `flow`, `layers`, `map`, `concepts`, `entities`, `matrix`, `transit`, `meaning`, `board` or `focus` |
| `theme` | `clean`, `dark`, `print`, `blueprint`, `soft`, or a theme file beside the source |
| `alt` | Words for people who can't see the drawing. Without it, Mermarch writes them from the design |
| `interactive` | Shows the [interactive page](interactive.md) and not a still drawing |

On a `<pre>`, write the same settings as `data-view`, `data-theme` and so on.

A source can [include](modules.md#including-files) other files and name pictures and fonts. The script fetches those too, starting from the source's folder. An icon such as `acme/oven` is `acme/oven.svg` there.

## Interactive drawings

`interactive` gives readers search, tracing, tooltips and every view, in a frame 600 pixels high. Set the element's height to change that.

```html
<mermarch-diagram interactive style="height:480px">
  ...
</mermarch-diagram>
```

```{=html}
<mermarch-diagram interactive style="height:480px" alt="A bakery, interactive">
title "Bakery"
direction right
shop = group "Shops" {
  owner "Shop team"
  till = app "Till"
  orders = database "Cake orders"
  till -[writes]-> orders
}
bakery = group "Bakery" {
  owner "Bakers"
  plan = service "Oven plan"
  ovens = system "Ovens"
  plan -> ovens
}
sales = report "Sales" { owner "Finance" }
shop.orders -[data]-> bakery.plan "Hourly"
shop.orders -[data]-> sales "Nightly"
</mermarch-diagram>
```

The frame is sandboxed. Nothing in a drawing can read your page, its cookies or its storage.

## Pick a version

| Address | What you get |
|---|---|
| `https://thomasteoh.github.io/mermarch/js/embed.js` | The newest version. A later one may draw things a little differently |
| `https://thomasteoh.github.io/mermarch/js/0.2.0/embed.js` | Version 0.2.0, for good |

Use a fixed version for anything you'll leave alone. Each release from 0.2.0 has an address like that.

## Host it yourself

GitHub Pages serves those addresses, with no promise about uptime. For a site that matters, or one on a closed network, copy the files. Every [release](https://github.com/thomasteoh/mermarch/releases) has them in `mermarch-wasm-VERSION.tgz`. Keep these three together:

- `embed.js`
- `mermarch.js`
- `mermarch.wasm`

Then point the script tag at your copy. Turn on compression for `.wasm`, because it cuts the download by two thirds.

## From JavaScript

The script is a module, so a page that builds its own content can import it:

```js
import { drawAll, start } from "https://thomasteoh.github.io/mermarch/js/embed.js";

// After adding blocks to the page:
drawAll(document.querySelector("article"));

// To change a drawing, set its source. It draws again.
document.querySelector("mermarch-diagram").source = "shop -> orders -> stock";

// The functions themselves, for anything else:
const mermarch = await start();
const { svg, problems } = mermarch.draw("shop -> orders");
```

An element fires `mermarch-drawn` each time it draws or fails to, with `event.detail.problems`. [In the browser and Node](browser.md) covers the functions.

In React, Vue and others, use `<mermarch-diagram>` like any HTML element, after importing the script once.

## When it doesn't draw

A mistake in the source shows as a message where the drawing would be, with its line number.

| Symptom | Likely cause |
|---|---|
| The source shows as plain text | The script didn't load. Look in the browser's console |
| "can't load" and a file name | The path in `src` is wrong. It starts from the page's own address |
| A file on another site won't load | That site has to allow it, with an `access-control-allow-origin` header |
| It works on a server and not from a file | Browsers don't let a page opened from a disk load modules. Use the [portable page](start.md#portable) or `mermarch render` |
| Blocked by the content security policy | See below |

A strict policy has to allow these. `ORIGIN` is where the script comes from, such as `https://thomasteoh.github.io`:

```text
script-src ORIGIN 'wasm-unsafe-eval'; connect-src 'self' ORIGIN; style-src 'unsafe-inline'; img-src data:; font-src data:
```

An `interactive` drawing also needs `script-src 'unsafe-inline'`, because its frame takes on the page's policy. If you can't allow that, publish the page `mermarch render` makes and show it in an `iframe` of your own.

## Should you?

If a drawing only changes when you publish, [draw it as you build](ci.md) and serve the SVG. That's smaller, works without JavaScript, and shows in search results and feeds. Use this script when you can't add a build step, when the source comes from users, or when you want interactive drawings beside your words.

## See also

- [In the browser and Node](browser.md), for the functions under this.
- [Interactive drawings](interactive.md), for what readers can do with one.
- [Documents](documents.md), for Markdown that becomes PDF or Word.
