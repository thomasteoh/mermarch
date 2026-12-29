| Dataset | Column | Type | Unit | Meaning |
|---|---|---|---|---|
| Sales | `invoice_id` | `string` | - | Key |
| Sales | `customer_id` | `string` | - | Identifies Customer |
| Sales | `invoice_date` | `date` | - | - |
| Sales | `net_amount` | `decimal(18, 2)` | AUD | Net revenue |
| Sales | `credit_amount` | `decimal(18, 2)` | AUD | Empty means no credit |
| Customers | `customer_id` | `string` | - | Key. Identifies Customer |
| Customers | `segment` | `string` | - | One of Retail, Trade |
