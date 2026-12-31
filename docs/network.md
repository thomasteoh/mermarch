# A hub and spoke network

Subnets, a firewall, private addresses and identities for a hotel booking site, using the vendor kinds.

Lantern Hotels runs its booking site in one cloud network and reaches it from head office through another. A security review wants to know three things: what's open to the internet, how data services are reached, and who can sign in to a server.

The brief:

- Guests arrive over HTTPS at one public address and nowhere else.
- Databases, files and keys have no public access. The apps reach them on private addresses.
- Head office comes in through a private circuit and a firewall in the hub.
- Administrators use a bastion, and only when they've been granted it.

## Stage 1, boxes inside boxes

A network is mostly about what's inside what. Kinds that start with `azure.` have the right icon, layer and settings. `meta` is for the address or resource name.

```{.mermarch}
spoke = azure.vnet "Booking spoke" {
  meta "10.60.16.0/20"
  apps = azure.subnet "Apps subnet" {
    meta "10.60.18.0/23"
    site = azure.app_service "Booking site"
    rooms = azure.app_service "Rooms API"
  }
  ends = azure.subnet "Endpoint subnet" {
    meta "10.60.20.0/26"
    sql = azure.private_endpoint "SQL endpoint"
  }
}
spoke.apps.rooms -[connects_to]-> spoke.ends.sql
```

`connects_to` says there's a network path. A plain arrow says one thing calls another. Keep them apart and the checks can tell which platforms can reach each other.

## Stage 2, the whole network

```{.mermarch .source file="network.mermarch"}
title "Lantern Hotels network"
direction down
depth 2

inet = network "Internet" "Guests" { public yes }
office = network "Head office" { meta "10.8.0.0/16"; owner "Network team" }

hub = azure.vnet "Hub network" {
  meta "10.60.0.0/22"
  owner "Network team"
  er = azure.expressroute "Private circuit" "200 Mbps"
  fw = azure.firewall "Firewall" "Allows named sites" { meta "10.60.0.4" }
  jump = azure.bastion "Bastion" "Admin sign-in"
  dns = azure.dns_resolver "DNS resolver" { meta "10.60.1.4" }
}

book = azure.vnet "Booking spoke" {
  meta "10.60.16.0/20"
  owner "Booking team"
  edge = azure.subnet "Edge subnet" {
    meta "10.60.16.0/24"
    agw = azure.app_gateway "Web gateway" "WAF in block mode" { public yes }
  }
  apps = azure.subnet "Apps subnet" {
    meta "10.60.18.0/23"
    site = azure.app_service "Booking site" "3 instances"
    rooms = azure.app_service "Rooms API" "2 instances"
  }
  ends = azure.subnet "Endpoint subnet" {
    meta "10.60.20.0/26"
    sql = azure.private_endpoint "SQL endpoint" { meta "10.60.20.4" }
    kv = azure.private_endpoint "Vault endpoint" { meta "10.60.20.5" }
    st = azure.private_endpoint "Files endpoint" { meta "10.60.20.6" }
  }
}

svc = azure.resource_group "Booking services" {
  tip "Public access is off on all three"
  owner "Booking team"
  sql = azure.sql_database "Reservations"
  kv = azure.key_vault "Key Vault"
  st = azure.storage_account "Documents" { replication ZRS; public no }
}

who = group "Identities" {
  owner "Security team"
  entra = azure.entra_id "Entra ID"
  app = azure.managed_identity "Booking identity"
  admins = role "Network admins"
  crew = team "Network crew"
}
logs = azure.log_analytics "Logs" "Kept 90 days" { owner "Security team" }

inet -[connects_to]-> book.edge.agw "HTTPS only"
office -[connects_to]-> hub.er
hub.er -[connects_to]-> hub.fw
hub.fw -[connects_to]-> book.apps "Peered"
hub.jump -[connects_to]-> book.apps
book.edge.agw -> book.apps.site
book.apps.site -> book.apps.rooms
book.apps.rooms -[connects_to]-> book.ends.sql
book.apps.rooms -[connects_to]-> book.ends.kv
book.apps.rooms -[connects_to]-> book.ends.st
book.ends.sql -[connects_to]-> svc.sql
book.ends.kv -[connects_to]-> svc.kv
book.ends.st -[connects_to]-> svc.st
who.app -[authenticates]-> book.apps.rooms
who.entra -[authenticates]-> hub.jump
who.crew -[member_of]-> who.admins
who.admins -[grants]-> hub.jump "Just in time"
hub.fw -[logs_to]-> logs
book.edge.agw -[logs_to]-> logs

rule private "Data services stay off the internet" {
  for s in every azure.storage_account
  needs s.public == no
  says "{s} doesn't say public access is off"
}

trace guest "A guest books a room" {
  inet -> book.edge.agw "HTTPS, checked by the WAF" -> book.apps.site "Picks dates" -> book.apps.rooms "Holds the room" -> book.ends.sql "Private address" -> svc.sql "Saves the booking"
}

view hub "The hub, and what joins it" { depth 1; lines requests; direction right }
view spoke "Inside the booking spoke" { only inet, book, svc; depth 3; lines requests; direction right }
view guest "How a booking is made" { only inet, book, svc; depth 3; follow guest; direction right }
view who "Who can get in" { depth 3; lines access; direction right }
view grid "What may talk to what" { depth 3; as matrix; lines requests }
```

This page's source replaces the shorter `network.mermarch` that comes with the examples. Every address here is from a private range.

```{.mermarch .drawing caption="The hub is open and the spoke's subnets are closed, because the file sets depth 2"}
include "network.mermarch"
```

Kinds without a prefix, such as `role`, `network` and `group`, mix with the vendor ones. Use them for whatever the vendor doesn't sell: the internet, an office, a team.

Without an icon pack you get neutral icons, as here. [Icons, logos and pictures](icons.md) explains how to use the vendor's own.

## The review's three questions

### What's open to the internet?

```{.mermarch .drawing view=hub caption="Closed to one box a network"}
include "network.mermarch"
```

One line comes from the internet, and it ends in the booking spoke. The label "2 connections" stands for the firewall and the bastion. Open the hub to see them apart.

### How are data services reached?

```{.mermarch .drawing view=spoke caption="Everything open, inside the spoke"}
include "network.mermarch"
```

The services sit outside the network and each has an endpoint inside it. There's no other way in, and a reviewer can check that by looking for a line that skips the endpoint subnet.

The path of a single booking is a trace over the same drawing:

```{.mermarch .drawing view=guest caption="The trace called guest"}
include "network.mermarch"
```

### Who can sign in?

```{.mermarch .drawing view=who caption="Access lines only"}
include "network.mermarch"
```

```{.run}
mermarch access network.mermarch hub.jump
```

## The grid for the firewall request

Firewall forms ask for source and destination pairs. The matrix is that list.

```{.mermarch .drawing view=grid caption="What may talk to what"}
include "network.mermarch"
```

As a Markdown table, for the ticket:

```{.run .result}
mermarch table connections network.mermarch
```

## Change one thing

A developer adds a storage account for exports, copied from an older template. It has a typo and it fails a rule:

```{.mermarch .fails}
include "network.mermarch"
extend svc {
  exports = azure.storage_account "Exports" { replication LSR }
}
```

The first message comes from the kind, which knows the replication choices. The second comes from the rule in this file. Fix both and it passes, though the reviewer will still ask why nothing connects to it.

`unconfirmed` is the honest setting while a question is open:

```{.mermarch .source file="exports.mermarch"}
include "network.mermarch"
min_text 5
extend svc {
  exports = azure.storage_account "Exports" { replication ZRS; public no; status unconfirmed }
}
```

```{.run}
mermarch diff network.mermarch exports.mermarch
```

```{.run .result}
mermarch table unconfirmed exports.mermarch
```

## Variations to try

- Add a second spoke. Turn the first into a [module](modules.md) with its address range as a `given`, then loop over the list.
- Add an `environment` for test that leaves out the private circuit.
- Give the endpoints a rule: every `azure.private_endpoint` needs an address in `meta`.
- Draw `view layers`, which puts identities, platform and apps in bands.
- Write kinds of your own for another vendor, on top of `gateway`, `firewall` and `subnet`.

## Limits

Mermarch doesn't read your cloud account, and it doesn't check that addresses fit inside each other or that a firewall rule exists. It draws and checks what the file says.

## See also

- [Kinds](kinds.md) lists every vendor kind and its settings.
- [Access](access.md) covers roles, grants and `mermarch access`.
- [Two regions](two-regions.md) adds a second copy of a design like this.
- [Showing less](showing-less.md) covers `depth`.
