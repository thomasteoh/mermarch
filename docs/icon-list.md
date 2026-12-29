# Every built-in icon

There are 401, drawn for this project. They're plain outlines that take the theme's colour. Each shows what something does, and none is a vendor's logo.

Use one by its name, as in `icon vault`. [Icons, logos and pictures](icons.md) says how, and how to add your own. `mermarch icons` prints the same names, one to a line.

## Computing

```{.mermarch .wide caption="Computing, by name"}
layout grid 7
style all { look icon }
for i in ["server", "rack", "vm", "hypervisor", "desktop", "laptop", "phone", "terminal", "container", "pod", "image", "registry", "cluster", "node", "node_pool", "function", "app", "web_app", "browser", "worker", "batch", "scale_group", "gpu", "chip", "mainframe", "edge_device", "appliance", "virtual_desktop", "power_supply", "window"] {
  icon[i] = app "{i}" { icon i }
}
```

## Storage

```{.mermarch .wide caption="Storage, by name"}
layout grid 7
style all { look icon }
for i in ["storage", "bucket", "disk", "volume", "file", "file_share", "archive", "tape", "backup", "snapshot", "storage_array", "data_lake", "transfer", "sync", "recycle", "download", "upload", "zip"] {
  icon[i] = app "{i}" { icon i }
}
```

## Databases

```{.mermarch .wide caption="Databases, by name"}
layout grid 7
style all { look icon }
for i in ["database", "relational", "document_db", "key_value", "graph_db", "time_series", "vector_db", "search", "wide_column", "cache", "ledger", "spatial", "warehouse", "embedded_db", "replica", "object_db"] {
  icon[i] = app "{i}" { icon i }
}
```

## Networking

```{.mermarch .wide caption="Networking, by name"}
layout grid 7
style all { look icon }
for i in ["network", "subnet", "route", "route_table", "router", "switch", "gateway", "api_gateway", "load_balancer", "dns", "vpn", "tunnel", "peering", "private_link", "nat", "firewall", "waf", "ddos", "proxy", "cdn", "service_mesh", "transit_hub", "endpoint", "ip_address", "port", "internet", "wifi", "cable", "satellite", "edge", "circuit", "security_group", "bastion", "network_card", "packet", "cell_tower"] {
  icon[i] = app "{i}" { icon i }
}
```

## Security

```{.mermarch .wide caption="Security, by name"}
layout grid 7
style all { look icon }
for i in ["key", "vault", "secret", "lock", "certificate", "shield", "identity", "badge", "role", "policy", "directory", "scan", "bug", "threat", "siem", "hsm", "token", "mfa", "fingerprint", "audit", "compliance", "mask", "consent", "permission", "access_review", "quarantine", "check", "checksum"] {
  icon[i] = app "{i}" { icon i }
}
```

## Operations

```{.mermarch .wide caption="Operations, by name"}
layout grid 7
style all { look icon }
for i in ["pulse", "alert", "log", "metric", "trace", "dashboard", "incident", "status", "clock", "schedule", "cost", "budget", "quota", "tag", "config", "toggle", "automation", "runbook", "patch", "inventory", "support", "health", "on_call", "recovery", "latency", "sustainability"] {
  icon[i] = app "{i}" { icon i }
}
```

## Delivery

```{.mermarch .wide caption="Delivery, by name"}
layout grid 7
style all { look icon }
for i in ["repo", "branch", "commit", "pull_request", "merge", "pipeline", "runner", "build", "test", "package", "artifact", "deploy", "release", "rollback", "environment", "code", "iac", "stack", "module", "template", "sdk", "cli", "editor", "issue", "board", "wiki", "git_ops", "feature_flag", "cloud_resource", "state_file", "plan_diff", "drift", "review", "approval", "layer", "score", "flag", "lint", "compare", "script", "compiler"] {
  icon[i] = app "{i}" { icon i }
}
```

## Integration

```{.mermarch .wide caption="Integration, by name"}
layout grid 7
style all { look icon }
for i in ["queue", "topic", "stream", "event_bus", "event", "webhook", "workflow", "orchestration", "connector", "broker", "api", "graphql", "mail", "sms", "push", "call", "chat", "notification", "form", "transform_map", "partner_link"] {
  icon[i] = app "{i}" { icon i }
}
```

## Data

```{.mermarch .wide caption="Data, by name"}
layout grid 7
style all { look icon }
for i in ["table", "view", "materialized_view", "column", "schema", "catalog", "lineage", "dataset", "ingestion", "change_feed", "transform", "notebook", "job", "quality", "data_contract", "lakehouse", "medallion", "bronze", "silver", "gold", "file_table", "semantic_model", "report", "chart", "map_chart", "spreadsheet", "share", "marketplace", "clean_room", "federation", "feature_store", "master_data", "reverse_flow", "replication", "partition", "time_travel", "query", "stage", "sandbox", "data_product", "glossary", "star_schema", "source", "filter", "join", "aggregate", "parameter", "sort", "pie_chart"] {
  icon[i] = app "{i}" { icon i }
}
```

## AI

```{.mermarch .wide caption="AI, by name"}
layout grid 7
style all { look icon }
for i in ["model", "language_model", "agent", "prompt", "embedding", "retrieval", "training", "experiment", "model_registry", "model_endpoint", "guardrail", "evaluation", "vision", "speech", "translate", "document_reader", "recommender", "fine_tune", "tool", "tool_server", "chat_bot", "forecast", "anomaly", "knowledge_base", "memory"] {
  icon[i] = app "{i}" { icon i }
}
```

## Business systems and places

```{.mermarch .wide caption="Business systems and places, by name"}
layout grid 7
style all { look icon }
for i in ["document", "contract", "invoice", "payment", "cart", "shop", "factory", "depot", "truck", "bank", "hospital", "government", "school", "office", "home", "crm", "erp", "people_system", "finance", "marketing", "ticket", "calendar", "survey", "project", "slide", "point_of_sale", "booking", "folder", "folder_group", "subscription", "region", "zone", "data_centre", "cloud", "world", "legal", "medicine", "lab", "energy", "water", "farm", "ship", "plane", "train"] {
  icon[i] = app "{i}" { icon i }
}
```

## Equipment

```{.mermarch .wide caption="Equipment, by name"}
layout grid 7
style all { look icon }
for i in ["sensor", "camera", "controller", "meter", "vehicle", "robot", "digital_twin", "printer", "scanner", "tag_reader", "wearable", "drone", "building_system", "video", "kiosk", "qr_code", "temperature"] {
  icon[i] = app "{i}" { icon i }
}
```

## People

```{.mermarch .wide caption="People, by name"}
layout grid 7
style all { look icon }
for i in ["person", "people", "team", "customer", "partner", "supplier", "executive", "manager", "architect", "developer", "data_engineer", "data_analyst", "data_scientist", "analytics_engineer", "ml_engineer", "platform_engineer", "sre", "dba", "network_engineer", "security_analyst", "admin", "steward", "data_owner", "privacy_officer", "auditor", "product_owner", "business_analyst", "tester", "support_agent", "operator", "field_worker", "citizen", "student", "patient", "contractor", "robot_account", "clinician", "attacker"] {
  icon[i] = app "{i}" { icon i }
}
```

## Planning

```{.mermarch .wide caption="Planning, by name"}
layout grid 7
style all { look icon }
for i in ["goal", "requirement", "constraint", "decision", "risk", "capability", "process", "control", "exception", "milestone", "question", "idea"] {
  icon[i] = app "{i}" { icon i }
}
```

## See also

- [Kinds](kinds.md) lists the icon each kind already has.
- [Your own kinds](own-kinds.md) shows how to give a kind an icon and a product name.
