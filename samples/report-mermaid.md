---
title: Harbour Freight platform notes
---

# Request path

A booking crosses five services before it is stored. The figure numbers
each step.

``` mermaid
%%{init: {"theme": "base", "themeVariables": {"primaryColor": "#FFFFFF", "primaryTextColor": "#18242F", "primaryBorderColor": "#C5CED6", "lineColor": "#4A5966", "clusterBkg": "#F4F6F8", "clusterBorder": "#C5CED6", "edgeLabelBackground": "#FFFFFF"}}}%%
flowchart LR
  accTitle: Booking request
  n1(["Customer"])
  n2(["Depot staff"])
  n3["Entra ID"]
  subgraph n4["Spoke network"]
    n5["App Gateway"]
    n6["Customer portal"]
    n7["Booking API"]
    n8[("Bookings")]
  end
  n9["Log Analytics"]
  n1 -->|"Browses to the portal over TLS 1.2 or later"| n5
  n2 --> n5
  n5 -->|"The gateway applies WAF rules and forwards the request"| n6
  n6 -.->|"Signs the user in with OpenID Connect"| n3
  n6 -->|"Calls the booking API with the user's token"| n7
  n7 ==>|"Stores the booking in one transaction"| n8
  n7 -.->|"Sends traces and audit events"| n9
  linkStyle 5 stroke:#0A6FB5
  linkStyle 3 stroke:#8045A8
  linkStyle 6 stroke:#6B7782
```

*How a booking request is handled.*

# Data platform

This summary uses the same model as the detailed drawing, folded to two
levels.

``` mermaid
%%{init: {"theme": "base", "themeVariables": {"primaryColor": "#FFFFFF", "primaryTextColor": "#18242F", "primaryBorderColor": "#C5CED6", "lineColor": "#4A5966", "clusterBkg": "#F4F6F8", "clusterBorder": "#C5CED6", "edgeLabelBackground": "#FFFFFF"}}}%%
flowchart LR
  accTitle: Harbour Freight data platform
  subgraph n1["Sources"]
    n2["Finance ERP<br/>REST API, hourly"]
    n3["Transport system<br/>Change capture"]
    n4["Customer portal<br/>Event stream"]
  end
  subgraph n5["Development<br/>rg-harbour-dev"]
    n6["Ingestion<br/>Incremental, idempotent"]
    n7[("Data lake<br/>10.50.0.0/20<br/>3 elements inside")]
    n8["Key Vault<br/>Source credentials"]
  end
  subgraph n9["Production<br/>rg-harbour-prod"]
    n10["Ingestion<br/>Incremental, idempotent"]
    n11[("Data lake<br/>10.40.0.0/20<br/>3 elements inside")]
    n12["Key Vault<br/>Source credentials"]
  end
  n13["Power BI<br/>Import, 6am daily"]
  n6 ==> n7
  n6 -.-> n8
  n1 ==> n6
  n10 ==> n11
  n10 -.-> n12
  n1 ==> n10
  n11 ==> n13
  linkStyle 0,2,3,5,6 stroke:#0A6FB5
  linkStyle 1,4 stroke:#8045A8
```

*Both environments at a glance.*

# The whole company

In HTML this figure is interactive. In print it shows the layered view.

``` mermaid
%%{init: {"theme": "base", "themeVariables": {"primaryColor": "#FFFFFF", "primaryTextColor": "#18242F", "primaryBorderColor": "#C5CED6", "lineColor": "#4A5966", "clusterBkg": "#F4F6F8", "clusterBorder": "#C5CED6", "edgeLabelBackground": "#FFFFFF"}}}%%
flowchart LR
  accTitle: Harbour Freight
  subgraph n1["Bookings"]
    n2["Take bookings"]
    n3["Customer portal<br/>Linux, 2 instances"]
    n4["Booking API<br/>REST, 2 instances"]
    n5["Bookings<br/>One row per booking"]
    n6["Customers<br/>Names, addresses"]
    n7["App Service<br/>Hosts portal and API"]
    n8[("MySQL Flexible<br/>Zone redundant")]
  end
  subgraph n9["Fleet"]
    n10["Track deliveries"]
    n11["Transport system<br/>Vendor hosted"]
    n12["Trips<br/>GPS and scan events"]
    n13[("Data lake<br/>Bronze, silver, gold")]
  end
  subgraph n14["Finance"]
    n15["Bill customers"]
    n16["Finance ERP<br/>SaaS"]
    n17["Power BI<br/>Refreshes at 6am"]
    n18["Invoices<br/>One row per invoice"]
    n19["Revenue<br/>Gold, by month"]
    n20["Databricks<br/>Runs transformations"]
    n21["Key Vault"]
    n22["Mask personal data<br/>Gold layer onwards"]
  end
  n2 --> n3
  n3 -->|"Submits the booking"| n4
  n4 ==> n5
  n4 ==> n6
  n5 ==> n8
  n6 ==> n8
  n3 -.-> n7
  n10 --> n11
  n11 ==> n12
  n12 ==> n13
  n15 --> n16
  n15 --> n17
  n16 ==> n18
  n18 ==> n19
  n19 ==> n17
  n19 -.-> n20
  n20 -.-> n21
  n22 -.-> n19
  n5 ==> n19
  n18 ==> n13
  linkStyle 2,3,4,5,8,9,12,13,14,18,19 stroke:#0A6FB5
  linkStyle 16,17 stroke:#8045A8
  linkStyle 6,15 stroke:#6B7782
```

*Harbour Freight from capability to platform.*

A quick sketch needs no declarations at all.

``` mermaid
%%{init: {"theme": "base", "themeVariables": {"primaryColor": "#FFFFFF", "primaryTextColor": "#18242F", "primaryBorderColor": "#C5CED6", "lineColor": "#4A5966", "clusterBkg": "#F4F6F8", "clusterBorder": "#C5CED6", "edgeLabelBackground": "#FFFFFF"}}}%%
flowchart LR
  n1["browser"]
  n2["web"]
  n3["api"]
  n4["db"]
  n1 --> n2
  n2 --> n3
  n3 --> n4
```

Other code blocks are left alone.

``` python
print("still python")
```
