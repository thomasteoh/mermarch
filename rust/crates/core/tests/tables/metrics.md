| Metric | Term | Formula | Unit | Built from |
|---|---|---|---|---|
| Net revenue | Net revenue | `sum(net_amount) - sum(credit_amount)` | AUD | Sales |
| Invoices | Invoice count | `count(distinct invoice_id)` | - | Sales |
| Average invoice | Average invoice | `revenue / invoices` | AUD | Net revenue, Invoices |
