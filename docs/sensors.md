# Sensors and alerts

Freezer probes, edge boxes, a stream and a pager, with line widths that follow the volume of data.

Frostline stores frozen food for other companies. A freezer that warms up on a Sunday can cost a truckload of prawns. Every store has hundreds of temperature probes, and the internet connection at the docks drops out most weeks.

The brief:

- A siren sounds on site even when the internet is down.
- Someone is paged within 60 seconds of a freezer warming up.
- Nothing is lost if a store is offline for a long weekend.
- Readings are kept for seven years, for customers and auditors.

## Stage 1, width means volume

Say how much data moves along a line, and its width follows. The key shows the thinnest and the thickest.

```{.mermarch .wide}
direction right
probes = source "420 probes" "Each 10 seconds"
edge = compute "Edge box" "Averages by minute"
hub = queue "Device hub"
alerts = queue "Alerts"
probes -[data]-> edge { volume "3 GB/day" }
edge -[data]-> hub { volume "315 MB/day" }
hub -[data]-> alerts { volume "40 KB/day" }
```

The edge box earns its keep in one glance. It cuts what's sent to a tenth.

Widths are on a scale that keeps small lines visible, so a line ten times as busy isn't ten times as wide. The key has the numbers.

## Stage 2, the whole system

The stores are the same apart from their size, so a list and a loop make them.

```{.mermarch .source file="sensors.mermarch"}
title "Frostline cold store monitoring"
direction right
depth 1

let sites = [
  { id: "north", name: "North store", probes: 420, volume: "3 GB/day", sent: "315 MB/day" },
  { id: "docks", name: "Docks store", probes: 180, volume: "1.3 GB/day", sent: "135 MB/day" },
]

for s in sites {
  site[s.id] = group "{s.name}" {
    owner "Store manager"
    probes = source "{s.probes} probes" "Each 10 seconds"
    doors = source "Door switches" "Open or shut"
    edge = compute "Edge box" "Averages by minute" { owner "Devices team"; retention 3d }
    siren = system "Siren" "Works offline"
    probes -[data]-> edge { volume s.volume }
    doors -[data]-> edge { volume "20 MB/day" }
    edge -> siren "Above -15 C"
  }
}

cloud = group "Cloud" {
  owner "Data team"
  hub = queue "Device hub" "One key per edge box" { retention 7d }
  stream = pipeline "Stream rules" { mode streaming }
  warm = database "Last 48 hours" "Every minute"
  cold = storage "History" "Kept 7 years" { retention 7y }
  hub -[data]-> stream { volume "450 MB/day" }
  stream -[writes]-> warm { volume "430 MB/day" }
  stream -[writes]-> cold { volume "430 MB/day" }
}
people = group "People" {
  alerts = queue "Alerts" "Deduplicated" { owner "Operations" }
  phone = person "On call" "Paged in 60 seconds"
  wall = report "Wall screen" { owner "Operations" }
  audit = report "Audit report" { owner "Quality" }
  alerts -> phone
}
for s in sites {
  site[s.id].edge -[data]-> cloud.hub { volume s.sent }
}
cloud.stream -[writes]-> people.alerts { volume "40 KB/day" }
cloud.warm -[serves]-> people.wall { volume "90 MB/day" }
cloud.cold -[serves]-> people.audit { volume "5 MB/day" }

rule cold_chain "Every edge box can ride out a long weekend" {
  for e in every compute
  needs e.retention >= 3d
  says "{e} keeps less than three days, so a long outage leaves a hole in the history"
}
rule no_lone_probe "Something listens to every probe" {
  for p in every source
  needs p.data
  says "{p} isn't wired to an edge box"
}

trace warm_air "A freezer door is left open" {
  site[north].probes "Air warms past -15 C" -> site[north].edge "Within a minute" -> cloud.hub "Sent at once, not batched" -> cloud.stream "Rule matches" -> people.alerts "One alert, not hundreds" -> people.phone "Paged in 60 seconds"
}

view store "Inside one store" { depth 2; only site[north], cloud.hub }
view cloud "After the edge" { depth 2; only cloud, people }
view all "Every line, by volume" { depth 2; lines data }
view alarm "A freezer door is left open" { depth 2; only site[north].probes, site[north].edge, cloud.hub, cloud.stream, people.alerts, people.phone; follow warm_air }
view train "Paths as a train map" { depth 2; as transit }
```

```{.mermarch .drawing caption="Closed groups add up the volumes of the lines they hide"}
include "sensors.mermarch"
```

Volumes are added when groups close. The 95 MB a day into People is three lines in one.

## Inside one store

```{.mermarch .drawing view=store caption="The North store"}
include "sensors.mermarch"
```

The siren hangs off the edge box and not off the cloud. That's the first line of the brief, and it's visible. If it were on the far side of the hub, a dropped connection would silence it.

## After the edge

```{.mermarch .drawing view=cloud caption="Stream, stores and people"}
include "sensors.mermarch"
```

The alert line is the thinnest on the page and matters most. Width shows volume, not importance. If you want both, tag the alert path and give it a [style](styles.md).

## Every line, by volume

```{.mermarch .drawing view=all caption="The whole system, data lines only"}
include "sensors.mermarch"
```

## A freezer door is left open

The trace has a note for each step, so it doubles as the script for a drill.

```{.mermarch .drawing view=alarm caption="The trace called warm_air"}
include "sensors.mermarch"
```

```{.mermarch .drawing view=train caption="The same path in green, among all the others"}
include "sensors.mermarch"
```

On the interactive page, beads move along the lines in the direction of the data:

```{.mermarch .interactive view=all}
include "sensors.mermarch"
```

## Asking the file questions

What does the audit report depend on?

```{.run}
mermarch trace sensors.mermarch people.audit up
```

What stops if the edge box at the docks does?

```{.run}
mermarch impact sensors.mermarch "site[docks].edge"
```

The volumes come out as a table for the capacity plan:

```{.run .result}
mermarch table connections sensors.mermarch
```

## Change one thing

A cheaper edge box has room for 12 hours of readings, which fails the rule about long outages:

```{.mermarch .fails env=cheap}
include "sensors.mermarch"
environment cheap "Cheaper edge boxes" {
  extend site[docks].edge { retention 12h }
}
```

Settings such as `retention` are lengths of time, so a rule can compare `12h` with `3d`. A volume the tool can't read is an error that says what it wants:

```{.mermarch .fails}
include "sensors.mermarch"
cloud.hub -[data]-> people.wall { volume "quite a lot" }
```

## Variations to try

- Add a third store to `sites`. It gets four elements and its lines.
- Use `weight 1` to `weight 5` instead of `volume` when you know the order but not the numbers.
- Take the averaging out of the edge box: set `sent` to the same figure as `volume` and compare the drawings.
- Add a heartbeat from each edge box to a monitor, because a silent store looks the same as a cold one.
- Give the stream a `ready_by`. The check leaves it alone, since a stream has no start time to add up.

## See also

- [Connections](connections.md) covers `volume` and `weight`.
- [Values, loops and conditions](values.md) covers lists and `for`.
- [The interactive page](interactive.md) covers beads and speed.
- [An event-driven system](events.md) adds retries and dead letters.
