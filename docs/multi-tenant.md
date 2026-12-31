# Software for many customers

A multi-tenant service built from two lists and two modules, so a new region or a new customer is one line.

Rosterly sells rosters to cafes. Small cafes share a database in their region. Big chains pay for a database and a key of their own. The system has two regions today, and sales would like four.

The brief:

- Every region is built the same way, and only its size differs.
- A big customer's data stays in its own region.
- Every database that belongs to one customer has its own key.
- Adding a region or a customer shouldn't mean drawing anything.

## Stage 1, one region as a module

Draw one region, then put `module` in front of it. What changes between regions becomes a `given`.

```{.mermarch}
direction down
module region_stack {
  given copies: number { default 2 }
  gate = gateway "Gateway"
  api = service "Roster API" "{copies} instances"
  shared = database "Shared database"
  gate -> api
  api -[writes]-> shared
}
au = region_stack "Australia" { copies 6 }
nz = region_stack "New Zealand"
```

New Zealand says nothing about its size, so it gets the default of 2.

## Stage 2, lists in charge

```{.mermarch .source file="multi-tenant.mermarch"}
kind rosterly.database : database {
  tenant: text
}

title "Rosterly, rosters for cafes"
direction down
min_text 4.5

let regions = [
  { id: "au", name: "Australia", api: 6 },
  { id: "nz", name: "New Zealand", api: 2 },
]
let big = [
  { id: "mocha", name: "Mocha Lane", region: "au", stores: 140 },
  { id: "kettle", name: "Kettle and Co", region: "au", stores: 65 },
  { id: "tui", name: "Tui Coffee", region: "nz", stores: 80 },
]

module region_stack {
  given copies: number { default 2 }
  given signin: element
  given home: text

  gate = gateway "Gateway" "Finds the tenant" { public yes }
  api = service "Roster API" "{copies} instances" { region home }
  jobs = queue "Jobs" "Fair share per tenant"
  worker = job "Worker" "Sends rosters"
  shared = database "Shared database" "One row owner per tenant" { region home }
  gate -> api
  gate -[authenticates]-> signin
  api -[writes]-> shared
  api -[writes]-> jobs -[data]-> worker
}

module own_space {
  given api: element
  given stores: number
  given home: text
  given who: text
  db = rosterly.database "Own database" "{stores} stores" { backup "Hourly"; region home; tenant who }
  key = secret "Own key" { rotates 90d }
  api -[writes]-> db
  db -[access]-> key
}
signin = identity "Sign-in" "One account, many cafes" { owner "Platform team" }

for r in regions {
  region[r.id] = region_stack "{r.name}" { owner "Platform team"; home r.id; copies r.api; signin signin }
}
for t in big {
  tenant[t.id] = own_space "{t.name}" { owner "Platform team"; api region[t.region].api; stores t.stores; home t.region; who t.id }
}

rule at_home "A database lives in the region that writes to it" {
  for d in every database
  for a in d.written_by
  needs a.region == d.region
  says "{d} is in {d.region}, and {a} writes to it from {a.region}"
}
rule own_key "A database of its own has a key of its own" {
  for d in every database where d.tenant
  needs d access secret
  says "{d} has no key"
}

view overview "Regions and big customers" { depth 1; direction right }
view region "One region" { only region[au], signin }
view tenant "One big customer" { focus tenant[mocha].db; hops 2; direction right }
view grid "Who reaches what" { as matrix }
```

```{.mermarch .drawing caption="Two regions and three big customers, from five lines of data"}
include "multi-tenant.mermarch"
```

The parts that do the work:

| Line | What it does |
|---|---|
| `region[r.id] = region_stack ...` | Makes `region[au]` and `region[nz]`. The key in brackets comes from the list, so names don't shift when the list is reordered |
| `api region[t.region].api` | Looks up the right region for each customer, by the customer's own `region` field |
| `kind rosterly.database` | A database that can say which `tenant` it belongs to. The key rule uses that to leave shared databases alone |
| `given signin: element` | Hands an element into the module. A module can't see what's outside it otherwise |

## Slices

### Regions and customers

```{.mermarch .drawing view=overview caption="depth 1"}
include "multi-tenant.mermarch"
```

### One region

Show this to an engineer. The other region is the same, so there's no reason to draw it.

```{.mermarch .drawing view=region caption="only region[au], signin"}
include "multi-tenant.mermarch"
```

### One customer

Show this to the customer's security team. It shows the path to their data and no other customer's.

```{.mermarch .drawing view=tenant caption="focus tenant[mocha].db"}
include "multi-tenant.mermarch"
```

### Everything as a grid

The two regions make the same pattern twice. A mark that breaks the pattern is worth a question.

```{.mermarch .drawing view=grid caption="Rows reach columns"}
include "multi-tenant.mermarch"
```

## Asking about one customer

Names made by a loop work in commands. Put them in quotes, because a shell reads brackets its own way.

```{.run}
mermarch explain multi-tenant.mermarch "tenant[mocha].db"
```

```{.run}
mermarch impact multi-tenant.mermarch "region[au].api"
```

That second answer is the list to phone before an outage in Australia.

## Adding a customer

Sign up a chain and see what the drawing gains. Normally you'd add a line to the `big` list. This separate file makes the same thing in one statement, which leaves the original alone for comparison:

```{.mermarch .source file="new-customer.mermarch"}
include "multi-tenant.mermarch"
tenant[flatwhite] = own_space "Flat White Society" {
  owner "Platform team"
  api region[nz].api
  stores 52
  home nz
  who flatwhite
}
```

```{.run}
mermarch diff multi-tenant.mermarch new-customer.mermarch
```

Three elements and two connections, and all of the old ones untouched.

## Change one thing

Mocha Lane opens in Auckland, and somebody points the New Zealand API at the database in Australia to save time. It fails a rule:

```{.mermarch .fails}
include "multi-tenant.mermarch"
region[nz].api -[writes]-> tenant[mocha].db
```

The rule compares the region of each database with the region of whatever writes to it. It took five lines and it covers customers who haven't signed up yet.

A typo in a size is an error where it's written, because `copies` is a number:

```{.mermarch .fails}
include "multi-tenant.mermarch"
region[sg] = region_stack "Singapore" { copies "a few"; home sg; signin signin }
```

## Variations to try

- Add `{ id: "sg", name: "Singapore", api: 2 }` to `regions`. One line makes a gateway, an API, a queue, a worker and a database.
- Give `region_stack` a `given spare: yes_no { default no }`, and make a standby database inside an `if`.
- Move each module to a file of its own and `include` both.
- Add tiers to the customer list, and choose the backup setting with `if t.stores > 100`.
- Colour by region with `style owner` or a tag for each.

## Limits

A loop runs over a list you write or a `range`. It can't read your customer database. If you have 3,000 customers, draw the pattern and one example rather than all of them.

## See also

- [Values, loops and conditions](values.md) covers lists, records and `if`.
- [Modules](modules.md) covers everything a module can be given.
- [Your own kinds](own-kinds.md) covers settings such as `tenant`.
- [Two regions](two-regions.md) covers failing over between regions.
