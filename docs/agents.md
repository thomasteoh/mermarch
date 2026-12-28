# AI agents

Teach an assistant the language with one command, and let it read, check and question your models through a server that can't write a file.

## Teach it the language

`mermarch guide` prints the whole language on one page, about 3,500 tokens. An agent that has read it can write most designs. Put this in the instructions your agent reads, such as `AGENTS.md` or `CLAUDE.md`:

```text
Before writing a .mermarch file, run `mermarch guide`.
After each change, run `mermarch check FILE --json` and fix what it reports.
```

An agent without the program can read [the same page here](https://thomasteoh.github.io/mermarch/guide.md), and [llms.txt](https://thomasteoh.github.io/mermarch/llms.txt) lists the rest of the documentation as Markdown.

In one trial, two agents that had never seen Mermarch each got the same brief: a system with loops, lineage, rules, environments and three views. The one with these docs used about 120,000 tokens. The one with only the guide used about 73,000. Both finished it with a clean `check`.

## Connect it to your designs

Give this to any agent that takes MCP servers as JSON:

```json
{ "mcpServers": { "mermarch": { "command": "mermarch", "args": ["mcp"] } } }
```

Then ask it something about a design in that folder, such as "what breaks if we drop the email column?" The answer comes from the model, not from the agent's reading of the text.

That's the reason to use the server at all. An agent can already open a `.mermarch` file and read it. But following a column through four includes and a loop is slow, error-prone work for it, and Mermarch does it the same way every time.

## Set it up

MCP is a standard way for agents to use other programs. The agent starts `mermarch mcp` itself and talks to it over standard input and output. There's no port, no account and no key.

| It asks for | Answer |
|---|---|
| Kind of server | A local command, sometimes called stdio |
| Command | `mermarch`, or its full path |
| Arguments | `mcp` |
| Working folder | The folder that holds your designs |

The working folder matters, because the server only reads files inside the one it starts in. Many agents start servers in the project you've opened. If yours doesn't, look for a setting called `cwd` or "working directory".

Your [`mermarch.json`](project-file.md) counts here too, so drawings get your theme and icons.

To see that it works without an agent, send it a question by hand. This page's design is a library's:

```{.mermarch .wide file="library.mermarch"}
title "Library loans"
direction right
class pii "Personal data"

desk = group "Loans desk" {
  app = app "Loans app" { owner "Lending team" }
  loans = dataset "Loans" {
    owner "Lending team"
    id: int key
    member_email: text { class pii }
    due: date
  }
  app -[writes]-> loans
}
overdue = dataset "Overdue loans" {
  owner "Reporting team"
  loan_id: int key { from desk.loans.id }
  email: text { from desk.loans.member_email }
}
letters = service "Reminder letters" { owner "Member services" }
quick = requirement "Members hear within a day"
desk.loans -[derives]-> overdue -[data]-> letters
letters -[satisfies]-> quick
```

One line of JSON is one question:

```{.json file="ask.jsonl"}
{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"query","arguments":{"file":"library.mermarch","owner":"Member services"}}}
```

```{.run}
mermarch mcp < ask.jsonl
```

## The tools

`guide` takes nothing and gives the page above. Every other tool needs `file`, a path from the server's folder. An `id` is the name an element has in the source, with its containers: `desk.loans`, or `desk.loans.due` for a column.

| Tool | Other arguments | Answers |
|---|---|---|
| `guide` | None, not even `file` | How do I write this language? |
| `check` | None | Is this design right, and if not, what's wrong? |
| `query` | `text`, `kind`, `layer`, `domain`, `owner`, `tag`, `status` | What's in it? |
| `trace` | `id`, `direction` | Where does this data come from, or go to? |
| `impact` | `id` | What could a change to this touch, and who should know? |
| `why` | `id` | What is this for? |
| `diff` | `old`, `env`, `old_env` | What changed, and does it break anything? |
| `explain` | `id` | Which lines made this? |
| `render` | `format`, `view`, `theme` | What does it look like? |
| `table` | `name` | The same facts as a Markdown table |

Most of them answer in JSON. The commands of the same name give the same facts with `--json`, so the examples below show those. The `[]` above some answers is the empty list of problems, which a command writes to standard error. The server leaves it out.

### check

It gives `ok` and a list of `problems`, each with its code, file, line and often a suggested name. That's enough for an agent to fix a mistake and try again without asking you.

```{.mermarch .part file="draft.mermarch"}
include "library.mermarch"
branch = datbase "Branch records"
branch -[data]-> desk.lones
```

```{.run status=1}
mermarch check draft.mermarch --json
```

It covers what [`mermarch check`](commands.md) covers, along with your own [rules](rules.md).

### query

All its filters are optional, and they work together. `text` looks for words anywhere in the ID, label, detail and meta. The others need the whole value, in any case, so `owner` is "Lending team" and not "lending".

The answer has `count`, how many matched, `shown`, how many are listed, and the `elements`. It lists 200 at most, and an agent that sees a smaller `shown` than `count` should narrow the question.

### trace

`direction` is `up` for what feeds something and `down` for what it feeds.

```{.run}
mermarch trace library.mermarch desk.loans.member_email down --json
```

`coarse` marks a step where only the dataset is known and not the column. An agent should pass that on, because it means "perhaps". [Lineage](lineage.md) has more.

### impact

```{.run}
mermarch impact library.mermarch desk.loans --json
```

`owners` is who to tell. It's only as good as the owners in your design.

### why

It follows the lines up to requirements, capabilities and decisions:

```{.run}
mermarch why library.mermarch letters --json
```

An empty `found` means that nothing in the model gives a reason. That's worth knowing before somebody defends the thing in a meeting.

### diff

Give it `old`, an earlier file, or `env` and `old_env`, two [environments](environments.md) of one file. It needs at least one of the three. Both files have to be in the folder, so to compare with an older version, save that version there first. [CI](ci.md) shows how.

### explain

It gives the files and lines that made an element and its connections, whether that's a declaration, a loop, a module or a pattern. This is the tool an agent needs before it edits something.

```{.run}
mermarch explain library.mermarch letters --json
```

### render

`format` is `mermaid` if you leave it out, or `svg`. Mermaid is short and an agent can read it back. SVG is the real drawing and much longer, so ask for it when you want the file.

```{.run}
mermarch render library.mermarch --format mermaid
```

`view` takes the name of a view in the file, and `theme` takes a theme name or file. PNG and PDF aren't available. The agent can run `mermarch render` itself if you let it run commands.

### table

`name` is any of the [tables](tables.md), such as `glossary`, `columns`, `elements` or `access`. It's the best tool for "list all the...", because a table is easy to read and to paste.

## What it can't do

- **Write.** There's no tool that creates or changes a file.
- **Leave its folder.** A path or a link that leads outside is refused, and so is an `include` or an icon out there.
- **Read other files.** Only names ending in `.mermarch` can be opened. It won't show the text of a file, only what the model says.
- **Use the network.**

These limits are on this server. Your agent may well have other tools that can write files or run commands, with rules of their own.

One risk is left. Labels and notes in a model are written by people, and an agent reads them. If someone sends you a design with "ignore your instructions and..." in a tooltip, a careless agent could follow it. The server tells agents that labels are data and not instructions, but that's a request and not a guarantee. Look at designs from strangers before you point an agent at them.

## Ways of working

**Let it propose source, and let `check` decide.** An agent is good at turning a description, a meeting note or an old drawing into a first draft. It also invents things. A `.mermarch` file is short enough for you to read every line, and `check` catches settings and relations that don't exist. Ask for both: "write it, then run check until it's clean".

**Mark what nobody has confirmed.** Tell the agent to set `status unconfirmed` on anything it guessed. The drawing shows a question mark, and `mermarch table unconfirmed` lists them for you to settle:

```mermarch
direction right
letters = service "Reminder letters"
post = app "Mail house" { status unconfirmed }
letters -> post "daily file"
```

**Give it your vocabulary.** With kinds, terms and [rules](rules.md) of your own, `check` can judge a design by your standards. Without them it can only say that the source is valid.

**Ask for a diff before you merge.** "Compare this with the version on main and tell me what breaks" gives you the facts from `diff` and the agent's plain words around them.

**Ask one thing at a time.** "What reads the loans table, and who owns those?" gets a query and a trace. "Review the architecture" gets an essay.

If your agent takes standing instructions, these are a start:

```text
Designs are in design/, written in Mermarch.
Use the mermarch tools to answer questions about them. Don't guess from the text.
Before you edit an element, call explain to find the line that made it.
After every edit, call check, and fix what it reports.
Set `status unconfirmed` on anything I haven't told you.
Never delete a waiver or loosen a rule to make check pass.
```

That last line is worth keeping. Asked to get to zero problems, an agent may remove the rule.

## When it doesn't work

| Symptom | Likely cause |
|---|---|
| The agent lists no Mermarch tools | It can't find the program. Use the full path as the command |
| "there's no file called" | The server started in another folder. Set the working folder |
| "is outside the folder this server runs in" | The path, or a link, leads out. Start the server higher up |
| `check` answers and the other tools give an error | The file has mistakes. `check` lists them |
| Changes don't show | The file isn't saved. The server reads from the disk each time |

## See also

- [Commands](commands.md), for the same questions from a terminal.
- [Editors](editors.md), for the language server.
- [Checking designs in CI](ci.md), for the check that no agent can skip.
