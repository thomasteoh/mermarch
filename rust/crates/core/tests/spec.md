# Every form in the language

The tests compile, format and cut up each of these.

## Kinds and typed properties

```
kind acme.lake : azure.storage_account {
  icon "azure/Storage-Accounts"
  replication: one_of(LRS, ZRS, GRS) { default LRS }
  public: yes_no { default no }
  account: text { matching "^[a-z0-9]{3,24}$"; needed yes }
}

core = acme.lake "Core lake" { account "stacmelake01"; replication GRS }
```

## Logical design and environments

```
environment nprod "Non-production" {
  extend core { replication LRS }
  without dr_site
}
environment prod "Production" {
  extend core { replication GRS }
}

use prod
```

## Start as small as Mermaid

```
user -> web -> api -> db
api -> queue "order placed"
```

## Start as small as Mermaid

```
web = azure.app_service "Customer portal"
db  = azure.sql_database "Orders"

web -> db
```

## Data, in the same file

```
class pii "Personal data" { owner "Privacy officer" }

erp = source "ERP" {
  owner "Finance"
  invoices = dataset "Invoices" {
    invoice_id: string key
    customer_email: string { class pii }
    amount: decimal(18, 2) { unit AUD }
    updated_at: timestamp { watermark yes }
  }
}
silver = dataset "Clean invoices" {
  invoice_id: string key { from erp.invoices.invoice_id }
  customer_hash: string { from erp.invoices.customer_email; how "sha256"; masks pii }
  amount: decimal(18, 2) { from erp.invoices.amount; unit AUD }
}
clean = pipeline "Clean invoices" { mode incremental; starts "05:00"; takes "40m" }

erp.invoices -[data]-> clean -[writes]-> silver
```

## Variables, loops, conditions and modules

```
module medallion {
  given feeds: list
  given lake: element
  given days: number { default 30 }

  for f in feeds {
    bronze[f] = dataset "Bronze {f}" { tone bronze }
    load[f] = pipeline "Load {f}" { retention "{days}d" }
    load[f] -[writes]-> bronze[f]
    bronze[f] -[stored_in]-> lake
  }
}

core = storage "Core lake"
platform = medallion "Lakehouse" { feeds ["invoices", "orders"]; lake core }
```

## Patterns expand deterministically

```
nfr4 = requirement "Recover within 4 hours, lose at most 1 hour" { rto 4h; rpo 1h }
nfr4 -[applies_to]-> orders

pattern geo_sql "Geo-replicated SQL" {
  for r in every requirement where r.rpo <= 1h
  for d in r.applies_to where d is azure.sql_database
  cost high
  downside "Twice the database cost"
  make {
    failover[d] = azure.sql_database "Failover for {d.label}"
    d -[data]-> failover[d]
    failover[d] -[satisfies]-> r
  }
}
```

## Choices belong to people

```
adr7 = decision "Geo-replication for orders" {
  addresses nfr4
  choose geo_sql
  over backup_restore
  because "Restore testing took 6 hours, which misses the 4 hour target"
}
```

## What the data means

```
term net_revenue "Net revenue" {
  means "Invoiced sales less credits, excluding GST"
  owner "Finance"
  also "net sales"
}
entity customer "Customer" { key customer_id }

show columns, formulas

sales = dataset "Sales" {
  meta "main.gold.fct_sales"
  grain invoice_id
  invoice_id: string key
  customer_id: string -> customer
  net_amount: decimal(18, 2) { unit AUD; means net_revenue }
}
revenue = metric "Net revenue" { formula "sum(net_amount)"; means net_revenue; unit AUD }
sales -[data]-> revenue
```

## What the data means

```
class restricted "Restricted finance data"
type money: decimal(18, 2) { unit AUD; class restricted }
ledger = dataset "Ledger" {
  entry_no: int key
  company: string { from none; how "Labelled by source" }
  amount: money
}
```

## Rules are code

```
rule pii_in_gold "Personal data in gold needs a policy" {
  for c in every column where c has pii and c.dataset.tone == gold
  needs c.dataset governed_by policy
  says "{c} holds personal data in gold with no policy"
}

waive pii_in_gold on gold.contacts.email {
  because "Consented marketing list"
  by "Privacy officer"
  until "2027-06-30"
}
```

## Controls and evidence

```
control iso_a812 "Data masking" {
  framework "ISO 27001"
  clause "A.8.11"
  evidence pii_in_gold, vault
}
```

## Views are queries

```
view network "Production network" {
  as layers
  only platform
  use prod
  depth 3
}
view revenue "Where revenue comes from" { trace gold.revenue up; show columns }
view why "Why the firewall exists" { why hub.firewall }
```

## Views are queries

```
trace daily "Daily orders" {
  shop "Opens at 6am" -> raw "Pulled hourly" -> model "Cleaned and joined" -> gold
}
```

## Output formats

```
interact {
  tooltips full     # full, brief, off
  flow hover        # hover, always, off
  highlight on      # on, off
  reach 1           # steps followed, or all
  speed normal      # slow, normal, fast
}
```

## Diagrams inside Markdown

```
ref runbook "Forecast runbook" "https://example.com/runbook"
ref method  "[@smith2024, p. 4]"

model = pipeline "Forecast" "Smoothed, $\alpha = 0.3$ [^method]" { ref runbook }
```

## Icons, logos and pictures

```
logo "brand/client.svg"                              # top of the drawing

portal = app "Customer portal" { icon "acme/portal" }     # from a named pack
kiosk  = app "Kiosk"           { icon "./kiosk.png" }     # a file beside the source
rack   = compute "Edge rack"   { picture "./rack.jpg" }   # a large image across the card
```
