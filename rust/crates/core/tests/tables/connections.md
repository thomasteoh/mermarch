| From | To | Relation | Label | Volume | Status |
|---|---|---|---|---|---|
| `measures.revenue` | `measures.average` | data | - | - | - |
| `measures.invoices` | `measures.average` | data | - | - | - |
| `erp` | `gold.sales` | data | Nightly | 40 GB/day | - |
| `shop` | `gold.sales` | data | - | 3 GB/day | - |
| `shop` | `gold.customers` | data | - | 200 MB/day | - |
| `gold.customers` | `bi` | serves | - | 150 MB/day | - |
| `gold.sales` | `measures.revenue` | data | - | - | - |
| `gold.sales` | `measures.invoices` | data | - | - | - |
| `measures` | `bi` | serves | - | 12 GB/day | - |
