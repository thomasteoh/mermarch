# In the browser and Node

A package that draws Mermarch source inside a web page or a Node program, with nothing sent to a server.

```js
import { load } from "@mermarch/wasm";

const mermarch = await load();
const { svg, problems } = mermarch.draw('shop = app "Web shop"\nshop -> orders\n');
```

`svg` is the drawing, as text you can put in a page. It's the same one the command line makes:

```{.mermarch .drawing}
shop = app "Web shop"
shop -> orders
```

The [playground](../play/index.html) is built with this package, and you can type into it now.

## When to use it

To put drawings in a page without writing any JavaScript, use [the embed script](embed.md). It's built on this package.

Use the package when the source changes while people look at it: an editor, a wiki with a preview, a page that builds drawings from data.

If the drawing only changes when you publish, [draw it with the command](ci.md) and put the SVG in the page. That page loads nothing extra. If you want readers to explore a finished drawing, use the [interactive page](interactive.md), which is one file and needs no code from you.

## Install it

The package isn't on npm. Every release has it as a file. Download it from the [releases page](https://github.com/thomasteoh/mermarch/releases) and install that:

```sh
npm install ./mermarch-wasm-0.2.0.tgz
```

You don't need npm at all for a plain web page. Unpack the file and copy two of the files inside it to your site, side by side:

| File | What it is | Size |
|---|---|---|
| `mermarch.js` | The functions on this page, as a module | 4 KB |
| `mermarch.wasm` | Mermarch itself, with its fonts and icons | 7 MB, or about 2.4 MB compressed |
| `embed.js` | [The script](embed.md) that draws the blocks in a page | 9 KB |
| `mermarch.d.ts` | Types, for TypeScript and for hints in your editor | Not needed on the site |

Turn on compression for `.wasm` files on your server, because many leave them out of it. It cuts the download by two thirds.

There's nothing else to install, and no dependencies.

## load

`load()` fetches and starts Mermarch. Call it once and keep what it gives you. After that every call answers straight away, with no `await`.

With no argument it looks for `mermarch.wasm` beside `mermarch.js`. Bundlers sometimes move one and not the other, so you can say where it is:

| Give it | When |
|---|---|
| Nothing | The two files are side by side |
| A string or `URL` | The file is somewhere else |
| A `Response`, or a promise of one | You fetch it yourself, to show progress for instance |
| Bytes, as an `ArrayBuffer` or `Uint8Array` | You already have it |
| A `WebAssembly.Module` | You compiled it once and want several copies, such as one for each worker |

`load` fails if it can't get the file, so catch that and tell the reader. In a browser it can't start from a page opened as a file, because browsers don't fetch from `file://`. Serve the folder instead, with `python3 -m http.server` for example.

A small drawing takes a few milliseconds to a tenth of a second. Large ones take longer and hold up the page while they're drawn, so for drawings with hundreds of elements, run it in a worker.

## draw

`draw(source, options)` gives back an object.

| It has | What it is |
|---|---|
| `svg` | The drawing. Missing if there's an error |
| `width`, `height` | Its size in CSS pixels. Missing if there's an error |
| `problems` | A list, empty when all is well |

| Option | What it does |
|---|---|
| `files` | Included files, themes, fonts and pictures, [below](#files-and-icons) |
| `standalone` | `true` for `draw` to add the title, caption, footer and border |
| `theme` | A theme's name, or the path of one in `files`. Wins over the source |
| `view` | `flow`, `layers`, `map`, `board`, `concepts`, `entities`, `matrix`, `transit`, `meaning` or `focus`. Wins over the source |
| `name` | What to call the source in problems. It's `drawing.mermarch` if you leave it out |

```js
const { svg, width, height, problems } = mermarch.draw(source, {
  view: "map",
  theme: "dark",
  name: "orders.mermarch",
});
```

Labels are escaped, so putting `svg` in a page with `innerHTML` is safe even when someone else wrote the source.

Each drawing carries its own fonts, holding only the letters it uses. Two drawings put in the same page can pick up each other's and lose letters. Show them as images, or use [`<mermarch-diagram>`](embed.md), which keeps them apart.

Four more functions take the same arguments:

| Function | Gives back |
|---|---|
| `check(source, options)` | `problems`, without the drawing |
| `model(source, options)` | `model`, everything the source says as an object, and `problems`. The model is there even when there are errors |
| `page(source, options)` | `html`, the [interactive page](interactive.md), and `problems`. Show it in an `iframe` with `srcdoc` and `sandbox="allow-scripts"` |
| `mermaid(source, options)` | `text`, the same design as Mermaid, and `problems` |

`model` gives what [`mermarch model`](commands.md#model) prints. It's how you'd make a list or a search box beside the drawing:

```js
const { model } = mermarch.model(source);
const owners = new Set(model.elements.map((e) => e.owner).filter(Boolean));
```

## Problems

A mistake in the source never throws. You get a list of errors, and no `svg`. This one has a kind that's misspelt, which is an error:

```{.mermarch .fails}
shop = ap "Web shop"
```

In the package, that's this object:

```js
{
  severity: "error",
  code: "E209",
  at: { file: "drawing.mermarch", line: 1, col: 1, len: 4 },
  message: "there's no kind called `ap`",
  suggest: "app"
}
```

| Field | What it holds |
|---|---|
| `severity` | `error` or `warning`. With only warnings there's still a drawing |
| `code` | A code that stays the same when the words change. [Errors and warnings](problems.md) lists them |
| `at` | The file, line and column, counted from 1, and how many characters. The line is 0 when it's about the whole drawing |
| `message` | What's wrong, in a sentence |
| `suggest` | The word that was probably meant, if one is close |
| `detail` | Only with `E499`, below |

While somebody types, half their edits are broken source. Keep the last good drawing on the page and fade it. Taking it away makes the page flash on every key.

`E499` means that Mermarch itself stopped, which is a fault in Mermarch and not in the source. It has already started again, so your page can carry on. `detail` has what to put in a bug report.

Two things do throw, and both are mistakes in the page: a file that isn't text or bytes, and `load` failing.

## Files and icons

The package can't read a disk or fetch anything. If the source includes a file or names a picture, pass it in `files`, by its path:

```js
const { svg } = mermarch.draw('include "shared/network.mermarch"\nshop -> office\nshop = app { icon "bakery/oven" }', {
  files: {
    "shared/network.mermarch": 'office = network "Office network"',
    "bakery/oven.svg": await (await fetch("icons/oven.svg")).text(),
    "brand.mermarch": 'ink "#2B1D0E"',
  },
  theme: "brand.mermarch",
});
```

| In the source | The name in `files` |
|---|---|
| `include "shared/network.mermarch"` | `shared/network.mermarch` |
| `icon "bakery/oven"` | `bakery/oven.svg`, or `.png`, `.jpg`, `.jpeg` or `.webp` |
| `logo "brand/logo.svg"` | `brand/logo.svg` |
| `theme "brand.mermarch"` | `brand.mermarch` |

A value can be a string, a `Uint8Array` or an `ArrayBuffer`. A missing include is an error. A missing picture is a warning, and the drawing uses a plain icon.

There's no [project file](project-file.md) here, so pass the theme and every icon yourself.

## Views and focus

`view` is a type of drawing. It isn't the name of a [named view](views.md) in the source. To let readers pick from yours, put the settings in the source you pass:

```js
const loans = mermarch.draw(source + "\nonly shop, orders\n");
```

`view: "focus"` needs to know what to focus on, and the source says that too:

```js
const near = mermarch.draw(source + "\nfocus orders\nhops 1\n", { view: "focus" });
```

Without `focus`, you get an `E214`.

## A whole page

This page has a box to type in, a drawing that follows, and a list of problems. It's two files, beside `mermarch.js` and `mermarch.wasm`.

`index.html`:

```html
<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<meta http-equiv="Content-Security-Policy" content="default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; connect-src 'self'; style-src 'unsafe-inline'; img-src data:; font-src data:">
<title>Draw a design</title>
<style>
  body { font: 16px system-ui; margin: 24px; display: grid; gap: 16px; }
  textarea { font: 14px monospace; height: 160px; }
  #drawing svg { max-width: 100%; height: auto; }
  #drawing.old { opacity: .4; }
</style>
<script type="module" src="page.js"></script>
</head>
<body>
<label for="source">Source</label>
<textarea id="source" spellcheck="false">direction right
shop = app "Web shop"
orders = database "Orders"
oven = service "Oven planner"
shop -[writes]-> orders -[data]-> oven
</textarea>
<div id="drawing">Starting</div>
<ul id="problems" role="status"></ul>
</body>
</html>
```

`page.js`:

```js
import { load } from "./mermarch.js";

const source = document.getElementById("source");
const drawing = document.getElementById("drawing");
const problems = document.getElementById("problems");

function draw(mermarch) {
  const got = mermarch.draw(source.value);
  if (got.svg) drawing.innerHTML = got.svg;
  drawing.classList.toggle("old", !got.svg);
  problems.replaceChildren(...got.problems.map((p) => {
    const li = document.createElement("li");
    const hint = p.suggest ? `, did you mean ${p.suggest}?` : "";
    li.textContent = `Line ${p.at.line}: ${p.message}${hint}`;
    return li;
  }));
}

try {
  const mermarch = await load();
  let waiting;
  source.addEventListener("input", () => {
    cancelAnimationFrame(waiting);
    waiting = requestAnimationFrame(() => draw(mermarch));
  });
  draw(mermarch);
} catch (e) {
  drawing.textContent = `Mermarch couldn't start. ${e.message}`;
}
```

Serve the folder and open it:

```sh
python3 -m http.server
```

Problems go in with `textContent` and not `innerHTML`, because a message can quote what somebody typed.

## In Node

It works the same way in Node, where `load()` reads the file from disk. This draws every design in a folder:

```js
import { readFile, writeFile, readdir } from "node:fs/promises";
import { load } from "@mermarch/wasm";

const mermarch = await load();
for (const name of await readdir("design")) {
  if (!name.endsWith(".mermarch")) continue;
  const { svg, problems } = mermarch.draw(await readFile(`design/${name}`, "utf8"), { name });
  for (const p of problems) console.error(`${p.at.file}:${p.at.line}: ${p.message} [${p.code}]`);
  if (svg) await writeFile(`design/${name}.svg`, svg);
}
```

If you can run a program, the command does more than this in one line. The package is for when you can't, or when the source is made in memory and never becomes a file.

## Content security policy

A strict policy has to allow four things:

| Directive | Why |
|---|---|
| `script-src 'self' 'wasm-unsafe-eval'` | Browsers want this before they'll compile WebAssembly. It doesn't allow `eval` in scripts |
| `connect-src 'self'` | To fetch `mermarch.wasm` |
| `style-src 'unsafe-inline'` | The SVG holds its own styles |
| `font-src data:` and `img-src data:` | It holds its fonts and pictures too |

If your policy can't allow styles inside a page, show the drawing as an image. An `img` keeps the SVG's styles to itself:

```js
const image = new Image(width, height);
image.alt = "How an order reaches the oven";
image.src = URL.createObjectURL(new Blob([svg], { type: "image/svg+xml" }));
```

That needs `img-src blob:`, and readers can't select the words or follow links in the drawing.

## What it leaves out

The command does these, and the package doesn't:

- PNG and PDF.
- Named views, environments and `--strict`.
- `--today`. Waivers aren't judged by date.
- The A4 text size check, and the checks of terms and metrics that `mermarch check` adds.
- Formatting, `diff`, `trace` and the other commands. `model` gives you the facts to work from.

## See also

- [Interactive drawings](interactive.md), for a page you don't have to write.
- [Checking designs in CI](ci.md), to draw on a server.
- [Errors and warnings](problems.md), for the codes.
