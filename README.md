<picture>
  <source media="(prefers-color-scheme: dark)" srcset="brand/logo-dark.svg">
  <img src="brand/logo.svg" alt="Mermarch" height="56">
</picture>

Architecture diagrams as code. You write one model of a system as text. Mermarch draws it nine ways, follows its data, and checks the design.

```
shop = source "Web shop"
raw  = dataset "Raw orders" { tone bronze }
gold = dataset "Daily sales" { tone gold }

shop -[data]-> raw "Hourly"
raw -[data]-> gold "Nightly"
```

**[Website and documentation](https://thomasteoh.github.io/mermarch/)** · **[Playground](https://thomasteoh.github.io/mermarch/play/index.html)** · **[Releases](https://github.com/thomasteoh/mermarch/releases)**

```sh
curl -fsSL https://thomasteoh.github.io/mermarch/install.sh | sh
mermarch render platform.mermarch -o platform.svg   # or .png, .pdf, .html
mermarch serve platform.mermarch                    # live preview
mermarch help                                       # every command
```

## In this repository

| Folder | What's there |
|---|---|
| `rust` | The tool, the browser package and the pandoc filter |
| `docs` | The documentation, readable here or on the website |
| `examples` | Files to start from. `governed.mermarch` uses most of the language |
| `samples` | What some of them look like when drawn |
| `site`, `ci`, `brand` | The website, the release scripts and the logo |
| `cmd`, `internal`, `pandoc` | The older Go prototype, kept for reference |

[CONTRIBUTING.md](CONTRIBUTING.md) covers building and testing, and [RELEASING.md](RELEASING.md) covers releases.

## Licence

Copyright [thomasteoh](https://github.com/thomasteoh). No licence is granted to use, copy or share this code. The third-party software in it keeps its own licences, which each release lists.
