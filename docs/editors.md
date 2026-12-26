# Editors and live preview

See mistakes as you type, jump to where things are declared, rename them safely, and watch the drawing change each time you save.

Two commands do the work, and you can use either alone.

| Command | Gives you |
|---|---|
| `mermarch serve FILE` | The drawing in your browser, drawn again when you save. Works with any editor, even a plain one |
| `mermarch lsp` | Errors, completion, help and renaming inside your editor. Needs an editor that can use a language server |

If you're new to this, start with `serve`. It needs no setup.

## Live preview

```sh
mermarch serve design.mermarch
```

It prints an address such as `http://127.0.0.1:41873/...` and keeps running. Open the address, put the browser beside your editor, and save the file. The new drawing appears within about a second. Press Ctrl+C to stop.

Try it with this one, then add a line and save:

```{.mermarch .wide file="design.mermarch"}
title "Bike hire"
direction right
rider = person "Rider"
trips = service "Trip service" { owner "Hire team"; domain "Hire" }
fleet = database "Bikes and docks" { owner "Fleet team"; domain "Fleet" }
rider -> trips "unlocks a bike"
trips -[reads]-> fleet "is it free?"
trips -[writes]-> fleet "bike's out"
```

What you get is the [interactive page](interactive.md) with two additions:

- **Problems along the bottom.** When a file has a mistake, the last good drawing stays up and the bar says what's wrong and where. Fix it, save, and the bar goes away.
- **The way back to the source.** Select a box and the page says which file and line declared it.

Those places are links that open VS Code at that line, if you have it. In another editor, go to the line it names.

It watches more than the file you named. Included files, the theme, icons and `mermarch.json` all count, so you can change a colour in the theme and see it. Changing only a comment doesn't redraw anything. The page keeps your view, and where you'd got to in it, when it draws again.

| Option | What it does |
|---|---|
| `--port 8080` | Uses the same port each time. Otherwise it picks a free one |
| `--view NAME` | Shows that named view |
| `--env NAME` | Shows that environment |
| `--theme NAME` | Uses another theme |
| `--hops N` | How many steps a focus view goes |
| `--today DATE` | Judges waivers by that date |

The preview is only for you. It listens on your own machine and not on the network, and the address holds a key that changes each time, so another web page can't find it. To show someone else the drawing, send them a file:

```{.run}
mermarch render design.mermarch -o design.html
```

`serve` needs a file. It can't read from standard input, because there'd be nothing to watch.

## The language server

A language server is a program your editor talks to in the background. Yours is `mermarch lsp`, and the editor starts and stops it.

| Feature | What it does here |
|---|---|
| Diagnostics | Shows each problem on its line as you type, with its [code](problems.md) |
| Completion | Offers settings, kinds after `=`, relations after `-[`, columns after a dot, and names of what you've declared |
| Hover | Says what a word means. On an element, its label, kind, layer, owner and connections. On a kind, every property it takes |
| Go to definition | Goes to where an element, column, term or module is declared, in whichever file that is. On an `include` line, opens the file |
| Rename | Changes a name everywhere, in this file, the files it includes and the files that include it |
| Outline | Lists the elements with what's inside them |
| Formatting | Does what `mermarch fmt` does |

### What rename checks

Renaming in a design is riskier than it looks. Two containers can each hold something called `api`, and only one is the one you mean. So the server makes the change on a copy, compiles it, and compares. If the model would mean something else, or the name is taken, it refuses and says why.

You can rename elements, terms, traces, views, modules, your own kinds and the like. You can't rename a column, a value made with `let` or `for`, or a kind that comes with Mermarch.

A new name looks like one thing removed and another added when somebody compares versions. Add `moved old to new` to the file and [`diff`](commands.md#diff) knows they're the same.

### Includes and unsaved files

The server uses the text in your editor, saved or not, for every file you have open. Change a shared part and the drawings that include it are checked straight away.

A part that can't stand alone would be full of false errors, because it uses names from elsewhere. While a drawing that includes it is open, the server checks it as part of that drawing instead. Open the drawing first, then the part.

### Options

Options after `lsp` apply to every check. `mermarch lsp --strict` shows warnings as errors, which helps if [your CI](ci.md) does the same. The project's [`mermarch.json`](project-file.md) is read as usual.

## Neovim

This needs Neovim 0.11 or later and no plugins. Put it in `init.lua`:

```lua
vim.filetype.add({ extension = { mermarch = "mermarch" } })
vim.lsp.config("mermarch", {
  cmd = { "mermarch", "lsp" },
  filetypes = { "mermarch" },
  root_markers = { "mermarch.json", ".git" },
})
vim.lsp.enable("mermarch")
```

Neovim's own keys then work: `K` for help, `Ctrl-]` for the definition, `grn` to rename, `gO` for the outline and `Ctrl-X Ctrl-O` to complete.

To get completions as you type, tidy the file when you save, and make `gc` add comments, add this too:

```lua
vim.api.nvim_create_autocmd("FileType", {
  pattern = "mermarch",
  callback = function() vim.bo.commentstring = "# %s" end,
})
vim.api.nvim_create_autocmd("LspAttach", {
  callback = function(args)
    local client = vim.lsp.get_client_by_id(args.data.client_id)
    if client and client.name == "mermarch" then
      vim.lsp.completion.enable(true, client.id, args.buf, { autotrigger = true })
      vim.api.nvim_create_autocmd("BufWritePre", {
        buffer = args.buf,
        callback = function() vim.lsp.buf.format({ bufnr = args.buf, id = client.id }) end,
      })
    end
  end,
})
```

If nothing happens, run `:checkhealth vim.lsp` in an open `.mermarch` file. It says whether the server started.

## Helix

Add this to `languages.toml`, in Helix's configuration folder or in `.helix` in the project:

```toml
[language-server.mermarch]
command = "mermarch"
args = ["lsp"]

[[language]]
name = "mermarch"
scope = "source.mermarch"
file-types = ["mermarch"]
comment-token = "#"
language-servers = ["mermarch"]
formatter = { command = "mermarch", args = ["fmt", "-"] }
auto-format = true
```

`hx --health mermarch` says whether Helix found the program.

## Any other editor

There's no VS Code extension yet, and no colours for the source in any editor. If yours has a way to add a language server by hand, give it these:

| It asks for | Answer |
|---|---|
| Command | `mermarch` |
| Arguments | `lsp` |
| How to talk to it | Standard input and output |
| File type | `*.mermarch` |
| Language ID | `mermarch` |
| Root folder | The one with `mermarch.json`, or the repository |
| Settings | None |

An editor that you start from a desktop icon may not have the same `PATH` as your terminal. If it can't find `mermarch`, give the full path.

## Without a language server

Most editors can run a command on the current file. These two cover the essentials:

```{.text file="rough.mermarch"}
rider=person "Rider"
trips   = service "Trip service"{owner "Hire team"}
rider->trips
```

```{.run}
mermarch fmt rough.mermarch
cat rough.mermarch
```

For a "format with an external program" setting, use `mermarch fmt -`, which reads the file from the editor and gives it back tidied. It only moves spaces, so your words, comments and line breaks stay. A file with an open string or bracket gets an error and no output, because a guess could move the wrong thing.

For errors, `mermarch check` prints `file:line: message`, which most editors turn into links:

```{.mermarch .fails}
rider = person "Rider"
rider -> trips.api
trips = sevice "Trip service"
```

## See also

- [AI agents](agents.md), to let an assistant read your models.
- [Browser package](browser.md), to put an editor in a page of your own.
- [Troubleshooting](troubleshooting.md), if the preview doesn't look right.
