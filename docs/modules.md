# Modules

How to name a shape and use it many times, give it settings and elements, split a model over files, share a library, and rename things safely.

A module is a group you describe once and use like a kind. This one is a branch of a bike hire scheme:

```mermarch
direction right
module station {
  dock = system "Dock"
  kiosk = app "Kiosk"
  kiosk -> dock "unlock"
}

park = station "Park gate"
quay = station "Old quay"
```

Each use makes a group that holds what the module made. From outside, the parts are `park.dock` and `quay.dock`.

Reach for a module when the same few parts appear together in more than one place, or when a team wants everyone to build something the same way. For plain repetition in one file, a [loop](values.md) is shorter.

## Giving a module what it needs

`given` lists what a module takes. A caller sets each one in braces, the same way as any setting. With a `default`, it's optional.

```{.mermarch .wide}
direction right
module station {
  given bikes: number
  given power: one_of(mains, solar) { default mains }
  given kiosk: yes_no { default no }

  dock = system "Dock" "{bikes} bikes, {power}"
  if kiosk {
    screen = app "Kiosk"
    screen -> dock
  }
}

park = station "Park gate" { bikes 24; kiosk yes }
quay = station "Old quay" { bikes 8; power solar }
```

| Type | Takes | Example |
|---|---|---|
| `text` | Any words. Can set `matching` | `given code: text { matching "^[a-z]{3}$" }` |
| `number` | A number | `given bikes: number { default 10 }` |
| `yes_no` | `yes` or `no` | `given kiosk: yes_no { default no }` |
| `one_of(...)` | One of the words | `given power: one_of(mains, solar)` |
| `duration`, `size`, `date` | A length of time, an amount of data, a day | `given keep: duration { default 30d }` |
| `list` | A list | `given feeds: list { default ["trips"] }` |
| `element` | The name of an element | `given hub: element` |
| `elements` | A list of names | `given readers: elements` |

The first six rows work like the properties of a [kind](own-kinds.md#property-types), and values are checked the same way. The message points at where you used the module. Leaving out something that has no default is an error, and so is misspelling one:

```{.mermarch .fails}
module station {
  given bikes: number
  given power: one_of(mains, solar) { default mains }
  dock = system "Dock" "{bikes} bikes, {power}"
}
park = station "Park gate" { bike 24 }
quay = station "Old quay" { bikes 8; power wind }
```

A `given` can't take the name of a setting every element has, such as `owner` or `status`. That's because those still work on the group:

```{.mermarch .part}
park = station "Park gate" { bikes 24; owner "Street team"; status planned }
```

## Connecting a module to the rest

A module sees only what it makes and what it's given. It can't reach out to a name that happens to exist in the file, because then it would work in one file and not in another. Trying to is an error:

```{.mermarch .fails}
module station {
  dock = system "Dock"
  dock -> hub.trips
}
hub = group "Head office" { trips = service "Trip service" }
park = station "Park gate"
```

Hand it the element instead:

```{.mermarch .wide}
direction right
module station {
  given sends: element
  dock = system "Dock"
  dock -> sends "{sends.label}"
}

park = station "Park gate" { sends hub.trips }
quay = station "Old quay" { sends hub.trips }
hub = group "Head office" {
  trips = service "Trips"
}
```

Inside, `sends` stands for that element. You can connect to it, and read its facts with a dot: `sends.label`, `sends.owner`, `sends.kind` or any of its settings. The hub comes after the stations in this file, and that's fine, because modules run once everything written out is known.

With `elements`, loop over what you're given:

```{.mermarch .wide}
direction right
module watch {
  given targets: elements
  probe = monitor "Health checks"
  for t in targets {
    probe -[monitors]-> t "{t.name}"
  }
}

trips = service "Trip service"
pay = service "Payments"
health = watch "Monitoring" { targets [trips, pay] }
```

Lines from outside to what a module made work as usual: `park.dock -> van`. So does a line to the whole group.

### One module inside another

A module can use other modules, up to 64 deep. It can't use itself, directly or through another, because it would never finish.

```{.mermarch .wide}
direction right
module station {
  given bikes: number
  dock = system "Dock" "{bikes} bikes"
}
module suburb {
  given stations: list
  van = system "Van"
  for s in stations {
    stop[s.id] = station "{s.name}" { bikes s.bikes }
    van -> stop[s.id]
  }
}
north = suburb "North side" {
  stations [{ id: "park", name: "Park gate", bikes: 24 }, { id: "hill", name: "Hill top", bikes: 12 }]
}
```

Here's a module that does, which is an error:

```{.mermarch .fails}
module station { spare = station }
park = station "Park gate"
```

## Adding to what a module made

Braces after a module take settings and nothing else. To add an element or a fact to one use of it, write `extend` with its path.

```{.mermarch .wide}
direction right
module station {
  dock = system "Dock"
}
park = station "Park gate"
quay = station "Old quay"

extend park {
  pump = system "Tyre pump"
}
extend park.dock { tip "Closed for repairs in **June**." }
```

`extend` works on any element, wherever it was made. Use it to add facts to an element from an included file. It can add and never change. Setting something that's already set is an error, unless an [environment](environments.md) does it:

```{.mermarch .fails}
dock = system "Dock" { owner "Street team" }
extend dock { owner "Workshop" }
```

If half your uses need an `extend`, the module is missing a `given`.

## Including files

`include "file.mermarch"` reads another file as if it were written there. Split a model when it stops fitting in your head, by subject and not by size.

```{.mermarch .part file="parts/stations.mermarch"}
let maker = "Dockworks"

module station {
  given bikes: number
  given sends: element
  dock = system "Dock" "{bikes} bikes" { meta "{maker}" }
  dock -> sends
}
```

```{.mermarch .wide file="scheme.mermarch"}
title "Bike hire"
direction right
include "parts/stations.mermarch"

trips = service "Trip service"
park = station "Park gate" { bikes 24; sends trips }
quay = station "Old quay" { bikes 8; sends trips }
```

- Paths start from the file that has the `include`, so a folder can move as a whole.
- A path can't leave the folder of the file you're drawing. Set a wider one with `--dir`, or copy a shared file in.
- A file is read once, even if several others include it. Putting one into two containers is an error, so make it a module instead.
- The file you draw has the last word on `title`, `direction` and other settings of the drawing.
- Kinds, modules and types can be used before the line that includes them. Their order never matters.
- `let` values stay in the file that has them. A module still sees the ones in its own file, as `maker` shows.
- An `include` can go inside a container, and then its elements land in there. It can't go inside a module, a pattern or an environment.

A file that isn't there is an error:

```{.mermarch .fails}
include "parts/statoins.mermarch"
trips = service "Trip service"
```

A [project file](project-file.md) sets the theme and icons for a whole folder.

## A shared library

A library is a file with kinds, modules and rules in it, and no elements. Include it and nothing appears in your drawing until you use something from it. Names can have dots, which keeps two libraries apart.

```{.mermarch .part file="scheme/library.mermarch"}
# Bike hire building blocks. Copy this folder into your project.
kind scheme.dock : system {
  bikes: number { needed yes }
  power: one_of(mains, solar) { default mains }
}

module scheme.station {
  given bikes: number
  given sends: element
  dock = scheme.dock "Dock" "{bikes} bikes" { bikes bikes }
  dock -> sends
}

rule scheme_owned "Every station has an owner" {
  for d in every scheme.dock
  needs d.owner
  says "{d} has no owner"
}
```

This file uses the library's module twice. The second station has no owner, so it fails the library's rule:

```{.mermarch .fails}
include "scheme/library.mermarch"
trips = service "Trip service"
park = scheme.station "Park gate" { bikes 24; sends trips; owner "Street team" }
quay = scheme.station "Old quay" { bikes 8; sends trips }
```

The rule came with the library, and it found the station that nobody owns. Fix it in one place and everyone who copies the next version gets the check. Mermarch has no package manager and never downloads anything. Keep the library in Git and copy or submodule it.

## Renaming with moved

An element's ID is its path, so wrapping parts in a module or a group renames them. Compare the two versions and it looks as if everything was deleted and replaced. `moved` says what happened.

```{.mermarch .source file="old.mermarch"}
dock = system "Park dock"
trips = service "Trip service"
dock -> trips
```

```{.mermarch .source file="new.mermarch"}
module station {
  given sends: element
  dock = system "Park dock"
  dock -> sends
}
trips = service "Trip service"
park = station "Park gate" { sends trips }

moved dock to park.dock
```

```{.run}
mermarch diff old.mermarch new.mermarch
```

Waivers written against the old name keep working too. The old name has to be gone, and the new one has to exist. Delete the line once nobody compares against the old version.

## Seeing what was made

`explain` says which line, module or pattern an element came from.

```{.run}
mermarch explain scheme.mermarch park.dock
```

[Patterns](governance.md) make elements too, but only when a requirement calls for them and someone agrees.

## In practice

Three stations from one module, with one list, one hub and one addition.

```{.mermarch .wide}
title "Bike hire scheme"
module station {
  given bikes: number
  given sends: element
  given kiosk: yes_no { default no }
  owner "Street team"
  dock = system "Dock" "{bikes} bikes"
  dock -> sends
  if kiosk {
    screen = app "Kiosk"
    screen -> dock
  }
}

hub = group "Head office" {
  owner "Platform team"
  trips = service "Trip service"
  store = database "Trips"
  trips -[writes]-> store
}
for s in [
  { id: "park", name: "Park gate", bikes: 24, kiosk: yes },
  { id: "quay", name: "Old quay", bikes: 8, kiosk: no },
  { id: "hill", name: "Hill top", bikes: 12, kiosk: no },
] {
  stop[s.id] = station "{s.name}" { bikes s.bikes; kiosk s.kiosk; sends hub.trips }
}
extend stop[hill] { charger = system "Charger" { status planned } }
```

## See also

- [Your own kinds](own-kinds.md) makes one new kind of thing. A module makes several things at once.
- [Values and loops](values.md) covers lists and conditions.
- [Environments](environments.md) is for the same system in test and production.
- [Project file](project-file.md) sets a theme and icons for a folder.
