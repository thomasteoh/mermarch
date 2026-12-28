# Releasing

Every release is a tag on `main`. GitHub builds and publishes it.

| Tag | Publishes |
|---|---|
| `v0.2.0-rc.1` | A pre-release, to try before the real one. The program reports 0.2.0 |
| `v0.2.0` | The release, which the install script and the "latest" link then use |

The website isn't tied to releases. It's published from `main` after every merge that passes its tests, and again after a release, so that the release's browser package gets its own address, such as `js/0.2.0/embed.js`.

## Version numbers

- **Patch** for fixes that don't change the language.
- **Minor** for new features. Until 1.0 it's also for anything that breaks a file or moves existing drawings, and the changelog has to say so.
- **1.0** when the language is stable enough that breaking a file needs a major version.

## Steps

1. Add changes to `CHANGELOG.md` under "Unreleased" as you merge them.
2. On a branch, run `ci/bump.sh 0.2.0`. It sets the version everywhere and dates the changelog. For 0.1.0 the files are already set, so skip this.
3. Merge that branch.
4. Tag the merge and push the tag:

   ```sh
   git switch main && git pull
   git tag v0.2.0-rc.1 && git push origin v0.2.0-rc.1
   ```

5. When its "Other systems" run passes, tag the same commit `v0.2.0`.

The release stops before building if the tag, `rust/Cargo.toml` and the changelog disagree, if the commit isn't on `main`, or if any test fails.

Making the tag on GitHub's releases page works too. The build fills in the empty release that page makes.

One Linux machine builds the program for every system with `ci/build.sh`, which also works on your own Linux machine. Once a release is out, the "Other systems" workflow downloads it on ARM, macOS and Windows, runs it, then runs the full tests there. Nothing waits for that, so check it on the pre-release before you tag the real one. You can start it from the Actions tab at any time, to test a branch.

If GitHub cancels a job before it starts, open the run and choose "Re-run failed jobs".

A published version is never replaced. If one is broken, fix it and release the next patch.

## What's in a release

Programs for Linux (x86-64 and ARM, for any distribution), macOS (Apple silicon and Intel) and Windows, each with the pandoc filter and third-party notices, the portable page, the browser package, and `SHA256SUMS`. On a public repository each file also has a signed record of the build that made it, which `gh attestation verify FILE --repo thomasteoh/mermarch` checks.
