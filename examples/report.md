---
title: Harbour Freight platform notes
---

# Request path

A booking crosses five services before it is stored. The figure numbers each step.

```mermarch {#fig-request caption="How a booking request is handled."}
include "request.mermarch"
```

# Data platform

This summary uses the same model as the detailed drawing, folded to two levels.

```mermarch {#fig-platform caption="Both environments at a glance."}
include "platform.mermarch"
depth 2
```

# The whole company

In HTML this figure is interactive. In print it shows the layered view.

```mermarch {#fig-company interactive=true caption="Harbour Freight from capability to platform."}
include "company.mermarch"
view layers
```

A quick sketch needs no declarations at all.

```mermarch
direction right
browser -> web -> api -> db
```

Other code blocks are left alone.

```python
print("still python")
```
