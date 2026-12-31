# The project file

How `mermarch.json` sets a default theme and icon packs for a folder, and how to lay out a project that shares parts.

Put a file called `mermarch.json` in the folder that holds your designs:

```{.json file="mermarch.json"}
{ "theme": "dark" }
```

```mermarch
direction right
rider -> dock -> trips
```

Every drawing in that folder and the folders inside it now has that look, with no `theme` line of its own. You don't need the file to use Mermarch. Without one, drawings use the `clean` theme and the icons that come with the program.

## A house theme and icons

The file can also name a theme of your own and folders of icons. The theme is an ordinary [theme file](themes.md):

```{.mermarch .theme file="brand/bikes.mermarch"}
ink "#12312B"
muted "#4A655F"
border "#A9C6BE"
surfaces "#EEF6F3", "#E1EEEA"
glyph "#0B6B57"
radius 10
```

The icon pack is a folder of pictures:

```{.svg file="icons/bikes/dock.svg"}
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32"><rect x="3" y="20" width="26" height="8" rx="2" fill="#0B6B57"/><path d="M9 20V8h4v12M19 20V8h4v12" fill="none" stroke="#0B6B57" stroke-width="3"/></svg>
```

`mermarch.json` names both:

```{.json file="mermarch.json"}
{
  "theme": "brand/bikes.mermarch",
  "icons": { "bikes": "icons/bikes" }
}
```

The drawing doesn't mention either path. It names the icon by its pack, `bikes/dock`:

```{.mermarch .wide file="hire.mermarch"}
title "Bike hire"
direction right

rider = person "Rider"
dock  = compute "Docking station" { icon "bikes/dock" }
core  = group "Hire platform" {
  trips = service "Trips"
  store = database "Trip records"
}
rider -> dock "taps a card"
dock -> core.trips "bike out, bike in"
core.trips -[writes]-> core.store
```

## Every key

| Key | Value | Default |
|---|---|---|
| `theme` | One of the names `clean`, `dark`, `print`, `blueprint` or `soft`, or the path of a theme file | `clean` |
| `icons` | An object that gives each pack a name and a folder | No packs |

There are no others. A key Mermarch doesn't know is ignored without a warning, so check the spelling if a setting has no effect.

A theme with a dot in it, such as `brand/bikes.mermarch`, is a file. One without is a name. Paths start from the folder `mermarch.json` is in, whichever folder you run the command from. Use `/` between folders on every system.

### Which theme wins

1. `--theme` on the command line.
2. `theme` in the drawing.
3. `theme` in `mermarch.json`.
4. The `clean` theme.

A drawing's own `style` rules and `interact` settings stay in every case.

```{.run}
mermarch render hire.mermarch --theme dark -o hire-dark.svg
```

### Icon packs

An icon's name is the pack, a slash, and the file's name without its ending: `bikes/dock` is `icons/bikes/dock.svg`. Capital letters don't matter. Mermarch looks in the folders inside the pack too, and prefers an SVG to a PNG, JPEG or WebP with the same name.

A pack called `azure` does more. Every `azure.` kind then uses the vendor's own icon, if the pack has it, with no `icon` lines in your drawing. Mermarch doesn't come with vendor icons. You download them and accept their terms yourself.

```json
{
  "theme": "print",
  "icons": {
    "azure": "../vendor-icons/azure",
    "bikes": "icons/bikes"
  }
}
```

A pack can be anywhere on your disk, so several projects can share one. `mermarch icons` lists what's in a pack and what a drawing needs that it lacks:

```{.run}
mermarch icons icons/bikes
mermarch icons icons/bikes hire.mermarch
```

## How it's found

Mermarch looks in the drawing's folder, then in each folder above it, and stops at the first `mermarch.json`. Only that one counts. A file nearer the drawing replaces one further up. It doesn't add to it.

| How you run it | Where the search starts |
|---|---|
| `mermarch render designs/hire.mermarch` | `designs` |
| `mermarch render hire.mermarch --dir designs` | `designs` |
| `mermarch render -`, from standard input | The current folder |
| `mermarch md docs/notes.md` | `docs` |
| The pandoc filter | The document's folder, or the block's `dir` |
| An editor or `mermarch serve` | The drawing's folder |
| `mermarch mcp` | The drawing's folder, but never above the folder the server started in |

The [browser package](browser.md) doesn't read `mermarch.json`. Pass it a theme and files instead.

## What `include` may read

`include` brings in another file from the project folder. That's the folder the drawing is in, or the one `--dir` names.

```{.mermarch .part file="shared/network.mermarch"}
office = network "Office network" { address "10.20.0.0/16" }
depot  = network "Depot network" { address "10.30.0.0/16" }
office -[connects_to]-> depot
```

```{.mermarch file="hosting.mermarch"}
include "shared/network.mermarch"
direction right

trips = compute "Trip servers"
trips -[connects_to]-> office
```

- A path starts from the file that has the `include`. A file in `shared` can say `include "sites.mermarch"` for its neighbour.
- `..` works between folders inside the project, and never leads out of it.
- Full paths, web addresses and links that lead outside are refused. A design from someone else can't read your other files.
- A file is read once, however many others include it, so two parts can both include the same network.
- Pictures named with `./` follow the same rules.

So reaching outside the folder is an error:

```{.mermarch .fails}
include "../shared/network.mermarch"
```

`mermarch.json` is different, because you wrote it. Its icon packs can be outside the project. Its theme has to be in its own folder or one inside that.

### Using `--dir`

`--dir` changes the project folder, and paths in the drawing then start from there, not from the drawing's own folder. It's for source that has no folder, such as standard input or a block in a document. For a file, it's simpler to keep the drawing in the top folder.

## Folder layouts

### One design

```text
hire/
  mermarch.json
  hire.mermarch
  brand/
    bikes.mermarch
    logo.svg
  icons/
    bikes/
      dock.svg
```

Keep one model in one file until it's awkward to read. Use [named views](views.md) for the different drawings.

### One design in parts

```text
hire/
  mermarch.json
  hire.mermarch          includes everything below
  views.mermarch
  parts/
    network.mermarch
    platform.mermarch
    data.mermarch
  rules/
    ownership.mermarch
```

The main file is short:

```{.mermarch .part}
title "Bike hire"
include "parts/network.mermarch"
include "parts/platform.mermarch"
include "parts/data.mermarch"
include "rules/ownership.mermarch"
include "views.mermarch"
```

Run commands on the main file. A part that names something from another part has errors when it's checked alone. The language server knows this, and stays quiet about a part while a file that includes it is open.

### Several designs and a shared library

Keep the drawings in the top folder, and what they share in folders beneath it. An `include` can reach down but not up.

```text
architecture/
  mermarch.json
  hire.mermarch
  payments.mermarch
  maintenance.mermarch
  library/
    kinds.mermarch       your own kinds and their properties
    network.mermarch     networks every design connects to
    rules.mermarch       rules that every design has to meet
  brand/
    bikes.mermarch
```

Each design starts with what it needs from the library. A worked example, with a kind and a rule that both come from there:

```{.mermarch .part file="library/kinds.mermarch"}
kind bikes.api : service {
  tier: one_of(gold, silver, bronze) { default bronze }
}
```

```{.mermarch .part file="library/rules.mermarch"}
rule api_owner "Every API has an owner" {
  for a in every bikes.api
  needs a.owner
  says "{a} has no owner"
}
```

```{.mermarch .part file="payments.mermarch"}
include "library/kinds.mermarch"
include "library/rules.mermarch"

pay = bikes.api "Payments API" { tier gold; owner "Payments team" }
refunds = bikes.api "Refunds API"
pay -> refunds
```

```{.run status=1}
mermarch check payments.mermarch
```

If the library is in another repository, bring it in as a Git submodule or copy it in a build step, so that it's inside the project folder. That also fixes its version, and a change to the library can't break a design that nobody touched.

## What goes wrong

| What you see | Why |
|---|---|
| The theme has no effect | A nearer `mermarch.json` wins, the drawing sets its own `theme`, or the key is misspelt |
| `can't read the theme` [E500] | The path in `theme` is wrong. It starts from the folder of `mermarch.json` |
| `key must be a string at line 1 column 3` | JSON needs double quotes around names, and takes no comments |
| `icon pack ...: there's no file or folder` | Every pack in the file has to exist, even if this drawing doesn't use it |
| `is outside the project folder` [E211] | An `include` climbs too far. Move the drawing up, or the shared file down |

A mistake in `mermarch.json` stops the command with exit code 2, because it isn't about the drawing.

## See also

- [Themes](themes.md) for what goes in a theme file
- [Icons and pictures](icons.md) for packs and their file names
- [Modules](modules.md) and [your own kinds](own-kinds.md) for what to put in a library
- [Checking designs in CI](ci.md) for checking every design in a folder
