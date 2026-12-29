# Icons, logos and pictures

Every kind has a neutral icon built in, and you can use your own files for icons, pictures and a logo.

Give an element an icon by name. This one is built in.

```mermarch
direction right
door = app "Gate reader" { icon key }
log = dataset "Visits"
door -[writes]-> log
```

## Built-in icons

There are 104, drawn for this project as plain outlines so they take the theme's colour. Each shows what something does, and none is a vendor's logo.

### Compute and networking

```{.mermarch .wide caption="Compute and networking, by name"}
layout grid 6
style all { look tile }
for i in ["window", "server", "vm", "hypervisor", "cluster", "container", "image", "registry", "function", "gateway", "load_balancer", "network", "peering", "private_link", "route", "dns", "vpn", "region", "cloud"] {
  icon[i] = app "{i}" { icon i }
}
```

### Storage and databases

```{.mermarch .wide caption="Storage and databases, by name"}
layout grid 6
style all { look tile }
for i in ["storage", "disk", "folder", "file", "file_share", "backup", "cache", "database", "relational", "key_value", "document_db", "graph_db", "vector_db", "time_series", "replication"] {
  icon[i] = app "{i}" { icon i }
}
```

### Data and analytics

```{.mermarch .wide caption="Data and analytics, by name"}
layout grid 6
style all { look tile }
for i in ["source", "connector", "ingestion", "stream", "queue", "change_feed", "transform", "pipeline", "orchestration", "table", "file_table", "lakehouse", "warehouse", "medallion", "catalog", "semantic_model", "query", "notebook", "data_product", "share", "chart", "dashboard", "metric"] {
  icon[i] = app "{i}" { icon i }
}
```

### AI

```{.mermarch .wide caption="AI, by name"}
layout grid 6
style all { look tile }
for i in ["model", "language_model", "model_endpoint", "training", "experiment", "agent", "chat_bot"] {
  icon[i] = app "{i}" { icon i }
}
```

### Security and governance

```{.mermarch .wide caption="Security and governance, by name"}
layout grid 6
style all { look tile }
for i in ["shield", "key", "vault", "lock", "certificate", "policy", "role", "mask", "scan", "quality", "badge", "check", "tag", "flag"] {
  icon[i] = app "{i}" { icon i }
}
```

### Building and running

```{.mermarch .wide caption="Building and running, by name"}
layout grid 6
style all { look tile }
for i in ["repo", "branch", "code", "package", "module", "iac", "config", "stack", "runner", "automation", "deploy", "test", "tool", "search", "log", "trace", "alert", "pulse"] {
  icon[i] = app "{i}" { icon i }
}
```

### People

```{.mermarch .wide caption="People, by name"}
layout grid 6
style all { look tile }
for i in ["person", "people", "customer", "developer", "data_analyst", "admin", "steward", "executive"] {
  icon[i] = app "{i}" { icon i }
}
```

### Which one an element gets

You rarely name one, because an element gets the icon of its kind: a `dataset` is a table, a `secret` is a key. [Every kind](kinds.md) lists them. A plain box, such as one you make by writing `a -> b`, and a `group` have none.

There are three ways to change it. The nearest to the element wins.

```mermarch
direction right
kind bakery.oven : compute { icon gateway }
style tag "guarded" { icon shield }
a = compute "Office server"
b = bakery.oven "Deck oven"
c = compute "Till server" { tag "guarded" }
d = compute "Backup server" { tag "guarded"; icon storage }
a -> b
a -> c
a -> d
```

The first has its kind's icon. The second's comes from [a kind of your own](own-kinds.md). The third's comes from a [style](styles.md). The last names its own.

To leave icons out, use `hide icon` in a style:

```mermarch
direction right
style all { hide icon }
a = app "Till"
b = dataset "Sales"
a -[writes]-> b
```

A name that isn't built in is a warning, and no icon is drawn:

```{.mermarch .fails}
door = gateway "Front door" { icon sheild }
```

## Use a file of your own

Here's a small SVG, saved beside the drawing as `loaf.svg`.

```{.xml file="loaf.svg"}
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">
  <path d="M3 11a5 5 0 0 1 5-5h8a5 5 0 0 1 5 5c0 1-.6 2-1.500 2.500V19h-15v-5.500C3.600 13 3 12 3 11z" fill="#D98E2B"/>
  <path d="M8.500 9.500l1.500 3M12 9.500l1.500 3M15.500 9.500l1.500 3" stroke="#7A3E12" stroke-width="1.500" stroke-linecap="round"/>
</svg>
```

Name it with `./` in front.

```mermarch
direction right
plan = service "Baking plan"
oven = compute "Deck oven" { icon "./loaf.svg" }
plan -> oven
```

The `./` matters for an icon. Without it, and without a folder, the name is taken for a built-in one, and you get a gap. The path starts from the file it's written in, and can go up with `../` as long as it stays inside the project's folder.

A file that isn't there is a warning, and the neutral icon is used, so a missing file never stops a drawing:

```{.mermarch .fails}
oven = compute "Deck oven" { icon "./oaf.svg" }
```

## Pictures

An icon is 24 pixels. A `picture` goes across the whole card, for a photo of a rack, a screenshot or a product shot. It needs `alt`, words for people who can't see it.

```{.xml file="shopfront.svg"}
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 160 80">
  <rect width="160" height="80" fill="#EAF1F6"/>
  <rect x="20" y="24" width="120" height="50" fill="#F7E9D3"/>
  <path d="M14 24h132l-8-14H22z" fill="#9B2242"/>
  <rect x="32" y="36" width="50" height="26" fill="#FFFFFF" stroke="#7A3E12"/>
  <rect x="98" y="36" width="24" height="38" fill="#7A3E12"/>
  <circle cx="45" cy="52" r="6" fill="#D98E2B"/><circle cx="60" cy="52" r="6" fill="#D98E2B"/>
  <rect y="74" width="160" height="6" fill="#B9C4CC"/>
</svg>
```

```mermarch
direction right
shop = app "Corner shop" "Open 6am to 2pm" {
  picture "shopfront.svg"
  alt "A small bakery with a red awning"
}
sales = dataset "Sales"
shop -[writes]-> sales
```

A `picture` doesn't need the `./`. Leave out `alt` and you're told:

```{.mermarch .fails}
shop = app "Corner shop" { picture "shopfront.svg" }
```

Only an element that holds nothing can show a picture. On a container it's left out, with a warning. Views that shrink elements to a spot or a row, such as [map](map.md), have no room for one and say so.

## A logo for the whole drawing

`logo` goes at the top level and puts a picture at the top left. `alt` beside it says what it is.

```{.xml file="logo.svg"}
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 120 36">
  <rect width="36" height="36" rx="8" fill="#7A3E12"/>
  <path d="M8 24c0-9 4-14 10-14s10 5 10 14z" fill="#F7E9D3"/>
  <path d="M46 28V8h6a5 5 0 0 1 2 9.500A5.500 5.500 0 0 1 52 28zM72 28l7-20 7 20M75 21h8M96 8v20M96 19l11-11M99 16l9 12" fill="none" stroke="#7A3E12" stroke-width="3.500"/>
</svg>
```

```mermarch
logo "logo.svg"
alt "Bakery logo"
title "Orders to ovens"
direction right
till = app "Till"
plan = service "Baking plan"
till -> plan
```

It's fitted into 240 by 36 pixels without changing its shape. To give every drawing in a document the same logo, put these two lines in a file and [include](modules.md) it.

## Icon packs

A pack is a folder of icons with a short name. Use one for your company's own set, or for a cloud vendor's.

Make a folder and put the files in it:

```{.xml file="icons/bakery/Deck-Oven.svg"}
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">
  <rect x="2" y="3" width="20" height="18" rx="2" fill="#5B6670"/>
  <rect x="5" y="7" width="14" height="4.500" fill="#F2A33A"/><rect x="5" y="14" width="14" height="4.500" fill="#F2A33A"/>
</svg>
```

```{.xml file="icons/bakery/Mixer.svg"}
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24">
  <path d="M4 3h13v5H11v3H8V8H4z" fill="#5B6670"/>
  <path d="M5 12h9c0 5-1.500 8-4.500 8S5 17 5 12z" fill="#9B2242"/><rect x="3" y="20" width="16" height="2" fill="#5B6670"/>
</svg>
```

Then name the folder in `mermarch.json`, which sits beside the drawing or in a folder above it:

```{.json file="mermarch.json"}
{ "icons": { "bakery": "icons/bakery" } }
```

After that `bakery/mixer` is an icon, in any drawing of the project.

```{.mermarch file="kitchen.mermarch"}
direction right
kind kitchen.oven : compute { icon "bakery/deck-oven" }
mix = compute "Spiral mixer" { icon "bakery/mixer" }
oven = kitchen.oven "Deck oven"
steam = kitchen.oven "Steam oven"
mix -> oven
mix -> steam
```

Put the pack's icons on [kinds of your own](own-kinds.md), as `kitchen.oven` does here. Then each drawing says what a thing is, and the icon follows.

How a name finds its file:

- Capital letters don't matter, and the ending is left off.
- Folders inside the pack are searched too, and don't become part of the name.
- For files named the way Azure's set is, such as `10245-icon-service-Key-Vaults.svg`, only the part after `icon-service-` counts.
- Anything from a `(` on is ignored.
- If two files have the same name, an SVG wins over the others, then the first by path.

The folder in `mermarch.json` can be anywhere, such as one shared by many projects. Nothing outside it is read.

## See what a pack has, and lacks

`mermarch icons` with a folder lists the names you can use.

```{.run}
mermarch icons icons/bakery
```

Add drawings, and it lists the icons they name that the pack doesn't have. It works out the pack's name from `mermarch.json`. Without that it takes the folder's, or what you give with `--name`.

```{.mermarch .part file="cafe.mermarch"}
grind = compute "Grinder" { icon "bakery/grinder" }
mix = compute "Mixer" { icon "bakery/mixr" }
```

```{.run status=1}
mermarch icons icons/bakery kitchen.mermarch
mermarch icons icons/bakery cafe.mermarch
```

It ends with 1 when something's missing, so it can run before a release. It downloads nothing.

## Vendor icons

Icons from cloud vendors aren't included. Their terms let you use the icons in your own drawings, under conditions, and don't clearly let a tool pass them on. So you download the pack from the vendor, read its terms, and say where you put it:

```json
{ "icons": { "azure": "icons/azure" } }
```

With a pack called `azure`, every kind that starts with `azure.` uses the vendor's icon with no change to the drawing. Without one, those kinds quietly use the neutral icons, so a drawing still works for someone who doesn't have the pack.

```mermarch
direction right
web = azure.app_service "Order ahead"
db = azure.sql_database "Orders"
keys = azure.key_vault "Keys"
web -[writes]-> db
web -> keys
```

Other vendors work through `icon "aws/lambda"` and the like, or through kinds you declare.

## Formats and limits

| | SVG | PNG, JPEG, WebP |
|---|---|---|
| Largest file | 1 MB | 4 MB |
| Largest picture | 20,000 shapes | 16 million pixels |
| Animation | Dropped | Refused |

Nothing can be more than 40 times as long as it is wide. A file whose contents don't match its ending is refused. Notes a camera leaves in a photo, such as where it was taken, don't go into the drawing.

An SVG is rebuilt from shapes, gradients and text, and everything else in it is dropped: scripts, links, embedded photos and anything it would load from elsewhere. That's so a drawing is safe to open whoever made the icon.

Convert the words in an SVG to outlines first. Mermarch doesn't have the fonts inside your file, so the words go missing in PNG and PDF, and you get a warning.

```{.xml file="sign.svg"}
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 60 24"><text x="2" y="17" font-size="16">Open</text></svg>
```

```{.mermarch .fails}
door = app "Shop door" { icon "./sign.svg" }
```

Every picture goes inside the drawing's own file, so an SVG or HTML you send to someone needs nothing beside it.

## See also

- [Styles](styles.md) can set the icon of many elements at once.
- [Your own kinds](own-kinds.md) can carry an icon.
- [Project file](project-file.md) lists everything `mermarch.json` can hold.
- [Every kind](kinds.md) shows which built-in icon each one has.
