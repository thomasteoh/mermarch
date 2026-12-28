# Kinds

These come with Mermarch. A kind takes the settings of the one it's based on, and [your own kinds](own-kinds.md) can be based on any of them.

No kind has a default value, because a drawing shouldn't claim what nobody wrote.

Every kind has `cost: text`, `region: text`, `version: text`, `retention: duration`, `rto: duration`, `rpo: duration`.

## Core

| Kind | Based on | Settings of its own |
|---|---|---|
| `app` |  | `availability: text`, `language: text` |
| `capability` |  |  |
| `compute` |  | `sku: text`, `instances: number`, `availability: text` |
| `constraint` | `requirement` |  |
| `contract` |  | `compatible: one_of(backward, forward, full, none)`, `availability: text` |
| `control` |  |  |
| `database` |  | `replication: text`, `sku: text`, `holds: size`, `backup: text` |
| `dataset` |  | `history: text`, `partition: text`, `format: text`, `rows: number`, `holds: size`, `ready_by: text` |
| `decision` |  | `decided: date` |
| `firewall` |  | `sku: text` |
| `gateway` |  | `sku: text`, `public: yes_no` |
| `goal` |  | `measure: text`, `target: text` |
| `group` |  |  |
| `identity` |  |  |
| `interface` |  | `protocol: text`, `auth: text`, `rate_limit: text` |
| `job` | `service` | `starts: text`, `takes: duration` |
| `metric` |  | `target: text`, `ready_by: text` |
| `monitor` |  | `sku: text` |
| `network` |  | `address: text`, `public: yes_no` |
| `person` |  |  |
| `pipeline` |  | `mode: one_of(full, incremental, streaming)`, `schedule: text`, `trigger: text`, `starts: text`, `takes: duration`, `ready_by: text`, `idempotent: yes_no`, `tool: text` |
| `policy` |  |  |
| `process` |  | `takes: duration` |
| `product` |  |  |
| `queue` |  | `holds: size`, `ordered: yes_no` |
| `report` |  | `refresh: text`, `audience: text`, `ready_by: text` |
| `requirement` |  | `priority: one_of(must, should, could, wont)`, `availability: text`, `latency: duration`, `measure: text` |
| `resource_group` |  |  |
| `risk` |  | `likelihood: one_of(low, medium, high)`, `impact: one_of(low, medium, high)` |
| `role` |  |  |
| `secret` |  | `rotates: duration`, `sku: text` |
| `service` |  | `availability: text`, `language: text` |
| `source` |  | `protocol: text`, `auth: text`, `mode: one_of(full, incremental, streaming)`, `capture: text`, `rate_limit: text`, `schedule: text`, `starts: text`, `takes: duration` |
| `storage` |  | `replication: text`, `sku: text`, `holds: size`, `public: yes_no`, `backup: text` |
| `subnet` | `network` |  |
| `subscription` |  |  |
| `system` |  | `availability: text`, `vendor: text` |
| `team` |  |  |
| `tenant` |  |  |

## Azure

| Kind | Based on | Settings of its own |
|---|---|---|
| `azure.app_gateway` | `gateway` |  |
| `azure.app_insights` | `monitor` |  |
| `azure.app_service` | `compute` |  |
| `azure.bastion` | `gateway` |  |
| `azure.communication_services` | `service` |  |
| `azure.databricks` | `compute` |  |
| `azure.defender` | `service` |  |
| `azure.devops` | `service` |  |
| `azure.dns_resolver` | `network` |  |
| `azure.dns_zone` | `network` |  |
| `azure.entra_id` | `identity` |  |
| `azure.expressroute` | `network` |  |
| `azure.firewall` | `firewall` |  |
| `azure.key_vault` | `secret` |  |
| `azure.log_analytics` | `monitor` |  |
| `azure.managed_identity` | `identity` |  |
| `azure.monitor` | `monitor` |  |
| `azure.mysql` | `database` |  |
| `azure.private_endpoint` | `network` |  |
| `azure.public_ip` | `network` |  |
| `azure.recovery_vault` | `storage` |  |
| `azure.resource_group` | `resource_group` |  |
| `azure.sql_database` | `database` |  |
| `azure.storage_account` | `storage` | `replication: one_of(LRS, ZRS, GRS, GZRS, RA-GRS, RA-GZRS)` |
| `azure.subnet` | `subnet` |  |
| `azure.subscription` | `subscription` |  |
| `azure.vnet` | `network` |  |
| `azure.waf_policy` | `policy` |  |

