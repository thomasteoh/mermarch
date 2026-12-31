# From code to production

How Mermarch itself is tested, built and released, drawn from its own four workflow files.

The other worked examples are for invented companies. This one is real, so you can compare it with [the workflows](https://github.com/thomasteoh/mermarch/tree/main/.github/workflows). The shape suits most projects on GitHub: one set of tests that everything goes through, then a website from `main` and a release from a tag.

The brief:

- Show the whole pipeline on one page.
- Make it plain that nothing is published without passing the tests.
- Let somebody new follow one change, or one release, from start to finish.

## The four workflows

Start with one box for each workflow file. This is the `overview` view of the full model below, which closes every group with `depth 1`:

```{.mermarch .drawing view=overview caption="depth 1"}
# The real thing. The four .yml files are in .github/workflows.
title "How Mermarch is tested and released"
direction down
min_text 4
labels inline

maintainer = person "Maintainer" { icon developer }
bot = app "Dependabot" "Monthly updates" { icon robot_account }

source = group "GitHub repository" {
  icon repo
  layout grid 3
  change = box "Pull request" "Anyone can open one" { icon pull_request }
  main = box "main" "Every merge" { icon branch }
  tag = box "Version tag" "v0.2.0-rc.1, then v0.2.0" { icon tag }
  change -> main
}

ci = group "CI" "ci.yml" {
  icon test
  layout grid 1
  rust = group "Rust job" {
    layout grid 3
    lint = job "Static checks" "Scripts, workflows, format" { icon lint }
    licences = job "Dependencies" "Licences and advisories" { icon compliance }
    tests = job "Tests" "Every crate and example" { icon test }
    lint -> licences -> tests
  }
  web = group "Browser job" {
    layout grid 3
    wasm = job "Browser package" "Rust to WebAssembly" { icon compiler }
    same = job "Same drawings" "In Node and Chromium" { icon compare }
    site = job "Website" "Built, then clicked through" { icon browser }
    wasm -> same -> site
  }
}

website = group "Website" "main.yml" {
  icon internet
  layout grid 1
  deploy = job "Deploy" "What CI built" { icon deploy }
  pages = app "Docs and playground" { icon web_app; product "GitHub Pages" }
  deploy -> pages
}

release = group "Release" "release.yml" {
  icon release
  layout grid 3
  agree = job "Version check" "Tag, code and changelog" { icon check }
  build = job "Build five programs" "All on Linux, with zig" { icon compiler }
  sums = job "Checksums" "After a trial drawing" { icon checksum }
  files = storage "Release files" { icon package; product "GitHub Releases" }
  publish = job "Publish" "Programs, page, package" { icon upload }
  sign = job "Sign" "A record of the build" { icon certificate }
  agree -> build -> sums -> sign -> publish -[writes]-> files
}

systems = group "Other systems" "systems.yml" {
  icon server
  layout grid 1
  runners = group "Runs the release, then every test" {
    layout grid 3
    for s in ["Linux", "Linux on ARM", "Windows", "macOS", "macOS on Intel"] {
      on[s] = job "{s}" { icon runner }
    }
  }
  match = job "Same drawings" "Compared with Linux" { icon compare }
  runners -> match
}

install = app "Install script" "Checks the checksum" { icon script }
user = person "Someone drawing" { icon architect }

maintainer -> source
bot -> source
source -> ci "Every change, merge and tag"
ci -> website "From main"
ci -> release "From a tag"
release -> website "Real releases only"
release -> systems "Start, don't wait"
release -[data]-> install -> user
website -> user

trace change "A change reaches the website" {
  maintainer -> source "Opens a pull request, then merges it" -> ci "Tests both times" -> website "Puts up what CI built" -> user "Reads the new docs"
}
trace release "A release reaches a laptop" {
  maintainer -> source "Pushes a version tag" -> ci "Tests it again" -> release "Builds, signs and publishes" -> install "Downloads and checks" -> user "Runs it"
}
view change { follow change }
view release { follow release }
view overview "The four workflows" { depth 1 }
```

CI is drawn once, although three things start it: a pull request, a merge and a tag. What happens next depends on which it was, and the labels on the two arrows leaving it say so.

## Every step

```{.mermarch .source file="delivery.mermarch"}
# The real thing. The four .yml files are in .github/workflows.
title "How Mermarch is tested and released"
direction down
min_text 4
labels inline

maintainer = person "Maintainer" { icon developer }
bot = app "Dependabot" "Monthly updates" { icon robot_account }

source = group "GitHub repository" {
  icon repo
  layout grid 3
  change = box "Pull request" "Anyone can open one" { icon pull_request }
  main = box "main" "Every merge" { icon branch }
  tag = box "Version tag" "v0.2.0-rc.1, then v0.2.0" { icon tag }
  change -> main
}

ci = group "CI" "ci.yml" {
  icon test
  layout grid 1
  rust = group "Rust job" {
    layout grid 3
    lint = job "Static checks" "Scripts, workflows, format" { icon lint }
    licences = job "Dependencies" "Licences and advisories" { icon compliance }
    tests = job "Tests" "Every crate and example" { icon test }
    lint -> licences -> tests
  }
  web = group "Browser job" {
    layout grid 3
    wasm = job "Browser package" "Rust to WebAssembly" { icon compiler }
    same = job "Same drawings" "In Node and Chromium" { icon compare }
    site = job "Website" "Built, then clicked through" { icon browser }
    wasm -> same -> site
  }
}

website = group "Website" "main.yml" {
  icon internet
  layout grid 1
  deploy = job "Deploy" "What CI built" { icon deploy }
  pages = app "Docs and playground" { icon web_app; product "GitHub Pages" }
  deploy -> pages
}

release = group "Release" "release.yml" {
  icon release
  layout grid 3
  agree = job "Version check" "Tag, code and changelog" { icon check }
  build = job "Build five programs" "All on Linux, with zig" { icon compiler }
  sums = job "Checksums" "After a trial drawing" { icon checksum }
  files = storage "Release files" { icon package; product "GitHub Releases" }
  publish = job "Publish" "Programs, page, package" { icon upload }
  sign = job "Sign" "A record of the build" { icon certificate }
  agree -> build -> sums -> sign -> publish -[writes]-> files
}

systems = group "Other systems" "systems.yml" {
  icon server
  layout grid 1
  runners = group "Runs the release, then every test" {
    layout grid 3
    for s in ["Linux", "Linux on ARM", "Windows", "macOS", "macOS on Intel"] {
      on[s] = job "{s}" { icon runner }
    }
  }
  match = job "Same drawings" "Compared with Linux" { icon compare }
  runners -> match
}

install = app "Install script" "Checks the checksum" { icon script }
user = person "Someone drawing" { icon architect }

maintainer -> source
bot -> source
source -> ci "Every change, merge and tag"
ci -> website "From main"
ci -> release "From a tag"
release -> website "Real releases only"
release -> systems "Start, don't wait"
release -[data]-> install -> user
website -> user

trace change "A change reaches the website" {
  maintainer -> source "Opens a pull request, then merges it" -> ci "Tests both times" -> website "Puts up what CI built" -> user "Reads the new docs"
}
trace release "A release reaches a laptop" {
  maintainer -> source "Pushes a version tag" -> ci "Tests it again" -> release "Builds, signs and publishes" -> install "Downloads and checks" -> user "Runs it"
}
view change { follow change }
view release { follow release }
view overview "The four workflows" { depth 1 }
```

```{.mermarch .drawing caption="All of it. Select the drawing to see it at full size."}
# The real thing. The four .yml files are in .github/workflows.
title "How Mermarch is tested and released"
direction down
min_text 4
labels inline

maintainer = person "Maintainer" { icon developer }
bot = app "Dependabot" "Monthly updates" { icon robot_account }

source = group "GitHub repository" {
  icon repo
  layout grid 3
  change = box "Pull request" "Anyone can open one" { icon pull_request }
  main = box "main" "Every merge" { icon branch }
  tag = box "Version tag" "v0.2.0-rc.1, then v0.2.0" { icon tag }
  change -> main
}

ci = group "CI" "ci.yml" {
  icon test
  layout grid 1
  rust = group "Rust job" {
    layout grid 3
    lint = job "Static checks" "Scripts, workflows, format" { icon lint }
    licences = job "Dependencies" "Licences and advisories" { icon compliance }
    tests = job "Tests" "Every crate and example" { icon test }
    lint -> licences -> tests
  }
  web = group "Browser job" {
    layout grid 3
    wasm = job "Browser package" "Rust to WebAssembly" { icon compiler }
    same = job "Same drawings" "In Node and Chromium" { icon compare }
    site = job "Website" "Built, then clicked through" { icon browser }
    wasm -> same -> site
  }
}

website = group "Website" "main.yml" {
  icon internet
  layout grid 1
  deploy = job "Deploy" "What CI built" { icon deploy }
  pages = app "Docs and playground" { icon web_app; product "GitHub Pages" }
  deploy -> pages
}

release = group "Release" "release.yml" {
  icon release
  layout grid 3
  agree = job "Version check" "Tag, code and changelog" { icon check }
  build = job "Build five programs" "All on Linux, with zig" { icon compiler }
  sums = job "Checksums" "After a trial drawing" { icon checksum }
  files = storage "Release files" { icon package; product "GitHub Releases" }
  publish = job "Publish" "Programs, page, package" { icon upload }
  sign = job "Sign" "A record of the build" { icon certificate }
  agree -> build -> sums -> sign -> publish -[writes]-> files
}

systems = group "Other systems" "systems.yml" {
  icon server
  layout grid 1
  runners = group "Runs the release, then every test" {
    layout grid 3
    for s in ["Linux", "Linux on ARM", "Windows", "macOS", "macOS on Intel"] {
      on[s] = job "{s}" { icon runner }
    }
  }
  match = job "Same drawings" "Compared with Linux" { icon compare }
  runners -> match
}

install = app "Install script" "Checks the checksum" { icon script }
user = person "Someone drawing" { icon architect }

maintainer -> source
bot -> source
source -> ci "Every change, merge and tag"
ci -> website "From main"
ci -> release "From a tag"
release -> website "Real releases only"
release -> systems "Start, don't wait"
release -[data]-> install -> user
website -> user

trace change "A change reaches the website" {
  maintainer -> source "Opens a pull request, then merges it" -> ci "Tests both times" -> website "Puts up what CI built" -> user "Reads the new docs"
}
trace release "A release reaches a laptop" {
  maintainer -> source "Pushes a version tag" -> ci "Tests it again" -> release "Builds, signs and publishes" -> install "Downloads and checks" -> user "Runs it"
}
view change { follow change }
view release { follow release }
view overview "The four workflows" { depth 1 }
```

Three choices keep it to one page:

- **Arrows join the groups, not the steps inside.** That lets each group be a grid, with arrows only between neighbours. When an arrow ran from CI straight to the version check, the release became one long row and the page was four times as wide as it was high.
- **The release grid turns back on itself.** The second row is declared as files, publish, sign. The arrows then go along the top, down, and back.
- **The five test machines come from a loop,** so adding one is one more word in a list.

"Start, don't wait" matters more than it looks. GitHub often has no Mac free, so a release never waits for one. It's published first, then tried on the other systems. That's why each version goes out as a pre-release before the real one.

## Follow one change

```{.mermarch .drawing view=change caption="follow change"}
# The real thing. The four .yml files are in .github/workflows.
title "How Mermarch is tested and released"
direction down
min_text 4
labels inline

maintainer = person "Maintainer" { icon developer }
bot = app "Dependabot" "Monthly updates" { icon robot_account }

source = group "GitHub repository" {
  icon repo
  layout grid 3
  change = box "Pull request" "Anyone can open one" { icon pull_request }
  main = box "main" "Every merge" { icon branch }
  tag = box "Version tag" "v0.2.0-rc.1, then v0.2.0" { icon tag }
  change -> main
}

ci = group "CI" "ci.yml" {
  icon test
  layout grid 1
  rust = group "Rust job" {
    layout grid 3
    lint = job "Static checks" "Scripts, workflows, format" { icon lint }
    licences = job "Dependencies" "Licences and advisories" { icon compliance }
    tests = job "Tests" "Every crate and example" { icon test }
    lint -> licences -> tests
  }
  web = group "Browser job" {
    layout grid 3
    wasm = job "Browser package" "Rust to WebAssembly" { icon compiler }
    same = job "Same drawings" "In Node and Chromium" { icon compare }
    site = job "Website" "Built, then clicked through" { icon browser }
    wasm -> same -> site
  }
}

website = group "Website" "main.yml" {
  icon internet
  layout grid 1
  deploy = job "Deploy" "What CI built" { icon deploy }
  pages = app "Docs and playground" { icon web_app; product "GitHub Pages" }
  deploy -> pages
}

release = group "Release" "release.yml" {
  icon release
  layout grid 3
  agree = job "Version check" "Tag, code and changelog" { icon check }
  build = job "Build five programs" "All on Linux, with zig" { icon compiler }
  sums = job "Checksums" "After a trial drawing" { icon checksum }
  files = storage "Release files" { icon package; product "GitHub Releases" }
  publish = job "Publish" "Programs, page, package" { icon upload }
  sign = job "Sign" "A record of the build" { icon certificate }
  agree -> build -> sums -> sign -> publish -[writes]-> files
}

systems = group "Other systems" "systems.yml" {
  icon server
  layout grid 1
  runners = group "Runs the release, then every test" {
    layout grid 3
    for s in ["Linux", "Linux on ARM", "Windows", "macOS", "macOS on Intel"] {
      on[s] = job "{s}" { icon runner }
    }
  }
  match = job "Same drawings" "Compared with Linux" { icon compare }
  runners -> match
}

install = app "Install script" "Checks the checksum" { icon script }
user = person "Someone drawing" { icon architect }

maintainer -> source
bot -> source
source -> ci "Every change, merge and tag"
ci -> website "From main"
ci -> release "From a tag"
release -> website "Real releases only"
release -> systems "Start, don't wait"
release -[data]-> install -> user
website -> user

trace change "A change reaches the website" {
  maintainer -> source "Opens a pull request, then merges it" -> ci "Tests both times" -> website "Puts up what CI built" -> user "Reads the new docs"
}
trace release "A release reaches a laptop" {
  maintainer -> source "Pushes a version tag" -> ci "Tests it again" -> release "Builds, signs and publishes" -> install "Downloads and checks" -> user "Runs it"
}
view change { follow change }
view release { follow release }
view overview "The four workflows" { depth 1 }
```

A change is tested as a pull request, and again once it's merged, because `main` may have moved in between. The website that goes up is the one the tests just clicked through. Nothing builds it a second time.

## Follow one release

```{.mermarch .drawing view=release caption="follow release"}
# The real thing. The four .yml files are in .github/workflows.
title "How Mermarch is tested and released"
direction down
min_text 4
labels inline

maintainer = person "Maintainer" { icon developer }
bot = app "Dependabot" "Monthly updates" { icon robot_account }

source = group "GitHub repository" {
  icon repo
  layout grid 3
  change = box "Pull request" "Anyone can open one" { icon pull_request }
  main = box "main" "Every merge" { icon branch }
  tag = box "Version tag" "v0.2.0-rc.1, then v0.2.0" { icon tag }
  change -> main
}

ci = group "CI" "ci.yml" {
  icon test
  layout grid 1
  rust = group "Rust job" {
    layout grid 3
    lint = job "Static checks" "Scripts, workflows, format" { icon lint }
    licences = job "Dependencies" "Licences and advisories" { icon compliance }
    tests = job "Tests" "Every crate and example" { icon test }
    lint -> licences -> tests
  }
  web = group "Browser job" {
    layout grid 3
    wasm = job "Browser package" "Rust to WebAssembly" { icon compiler }
    same = job "Same drawings" "In Node and Chromium" { icon compare }
    site = job "Website" "Built, then clicked through" { icon browser }
    wasm -> same -> site
  }
}

website = group "Website" "main.yml" {
  icon internet
  layout grid 1
  deploy = job "Deploy" "What CI built" { icon deploy }
  pages = app "Docs and playground" { icon web_app; product "GitHub Pages" }
  deploy -> pages
}

release = group "Release" "release.yml" {
  icon release
  layout grid 3
  agree = job "Version check" "Tag, code and changelog" { icon check }
  build = job "Build five programs" "All on Linux, with zig" { icon compiler }
  sums = job "Checksums" "After a trial drawing" { icon checksum }
  files = storage "Release files" { icon package; product "GitHub Releases" }
  publish = job "Publish" "Programs, page, package" { icon upload }
  sign = job "Sign" "A record of the build" { icon certificate }
  agree -> build -> sums -> sign -> publish -[writes]-> files
}

systems = group "Other systems" "systems.yml" {
  icon server
  layout grid 1
  runners = group "Runs the release, then every test" {
    layout grid 3
    for s in ["Linux", "Linux on ARM", "Windows", "macOS", "macOS on Intel"] {
      on[s] = job "{s}" { icon runner }
    }
  }
  match = job "Same drawings" "Compared with Linux" { icon compare }
  runners -> match
}

install = app "Install script" "Checks the checksum" { icon script }
user = person "Someone drawing" { icon architect }

maintainer -> source
bot -> source
source -> ci "Every change, merge and tag"
ci -> website "From main"
ci -> release "From a tag"
release -> website "Real releases only"
release -> systems "Start, don't wait"
release -[data]-> install -> user
website -> user

trace change "A change reaches the website" {
  maintainer -> source "Opens a pull request, then merges it" -> ci "Tests both times" -> website "Puts up what CI built" -> user "Reads the new docs"
}
trace release "A release reaches a laptop" {
  maintainer -> source "Pushes a version tag" -> ci "Tests it again" -> release "Builds, signs and publishes" -> install "Downloads and checks" -> user "Runs it"
}
view change { follow change }
view release { follow release }
view overview "The four workflows" { depth 1 }
```

The install script checks the file it downloaded against the published checksums, and installs nothing if they don't match.

## Keep it that way

The second point in the brief can be a [rule](rules.md), so a shortcut fails `mermarch check`. Here somebody has pointed the release straight at the tag to save ten minutes, which fails the rule:

```{.mermarch .fails}
direction right
tag = box "Version tag" { icon tag }
ci = job "CI" { icon test }
website = job "Website" { icon internet }
release = job "Release" { icon release }
tag -> ci
ci -[operations]-> website
tag -> release

rule tested "Nothing is published untested" {
  for w in every job where w != ci
  needs w.operated_by has ci
  says "{w} doesn't wait for the tests"
}
```

Rules look at the kind of an arrow, so the one from CI is `operations`, where a plain arrow would say nothing.

## The icons

Each step has an [icon](icons.md) that shows what it does, such as `lint`, `compiler`, `checksum`, `certificate` and `upload`. The words say which product does it. `product "GitHub Pages"` is a setting, so a rule or a table can ask for it.

## Variations to try

- Add your own approval step between CI and the release, with `icon approval`.
- Put `look icon` on every person and app with a style.
- Add `status planned` to a step you don't have yet.
- Give each workflow an `owner`, and a [rule](rules.md) that fails without one.

## See also

- [Checking designs in CI](ci.md) puts Mermarch in a pipeline like this one.
- [Traces](traces.md) for numbered steps.
- [Placing things](positions.md) for grids and rows.
- [Every built-in icon](icon-list.md).
