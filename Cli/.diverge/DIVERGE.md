---
{
  "type": "tool",
  "name": "cli",
  "description": "Gives an agent the Diverge command line: every request the daemon takes, as an administrator of it.",
  "schema": {
    "$schema": "https://json-schema.org/draft/2020-12/schema",
    "title": "Arguments",
    "description": "Cli takes no arguments: `{}`. Any member is refused.",
    "type": "object",
    "additionalProperties": false
  },
  "memory": 134217728,
  "disk": 268435456,
  "mode": "lazy",
  "scope": "instance"
}
---
# Cli

Gives an agent the Diverge command line. The agent runs any request
your daemon takes, the way you do with `diverge run`, and reads what
the CLI prints.

**An agent that has this tool is an administrator of your daemon.**
Give it only to an agent you would hand the daemon itself.

## Setting it up

```bash
diverge run tools templates create '{
  "image": {"digest": "sha256:<this image's digest>",
            "references": [{"registry": "registry.diverge.network", "name": "diverge/cli"}]},
  "extra_memory": 0,
  "extra_disk": 0,
  "arguments": {}
}'
# {"created":"<tool template id>"}
diverge run agents edit '{"agent":{"name":"<agent>"},"patch":[{"op":"add","path":"/tools/<tool template id>","value":{}}]}'
```

It takes no arguments. Each agent you give it to has one of its own.

## What an agent does with it

An agent has one tool, `cli_run`. It takes a command line as a list of
strings: what you would write after `diverge run`.

```json
{ "args": ["agents", "list", "--timeout", "30"] }
```

- **It is the CLI.** Every family of requests, `--help` at every level,
  `request-schema` and `response-schema` beneath every request, and
  `--jq`. The Diverge skills that teach the CLI teach this tool.
- **`--timeout <seconds>` is required** in every line but one that asks
  for help. The call ends when that long has passed, with what was
  printed by then, so no call runs for ever. A list kept open with
  `--watch` runs for exactly that long.
- **There is no `--daemon` and no `--account`.** The daemon is the one
  the tool runs under, and the tool acts as itself. A request's `relay`
  still has another daemon serve it.
- **A line written with `diverge run` in front** has that taken off.
- **It reaches no file on any machine and has no terminal.** The
  requests that read or write a local file, `download` and `upload`,
  are not there. `transfer` moves files between containers and
  volumes, and `exec` runs a command in one.

What an agent makes with it is recorded on the daemon as made by that
agent's Cli tool.

## What it is allowed to do

Everything. It asks your daemon for every action there is, over
everything:

- **Agents and tools**, and their templates: make, change and delete
  them, give any agent any tool, message agents, run commands in any
  container, read and write its files, read every log.
- **Accounts and roles**: make and delete them, and so decide who may
  do what, itself included.
- **Providers and other daemons**: add and remove them, and have
  another daemon serve a request.
- **Volumes, the database and images**: read, write and delete them.
- **The identities signed in on the daemon's host.**

Nothing narrows it, and there is no argument that does. For an agent
that should do less, use a tool made for that one thing.

## What it keeps

Nothing. Each call stands alone.

## If it does not work

| what the agent sees | why, and what to do |
|---|---|
| `--timeout <seconds>` is required | the line has none. Add it anywhere in the list, with how long the request may take |
| `[exit code 1]`, and that the request was not complete within its seconds | the timeout was too short for the request. Ask again with a longer one |
| `[exit code 2]` | the line is not one the CLI takes. `["--help"]`, or `--help` after any family, says what is |
| `"forbidden"` on a request with `relay` | the other daemon decides, by the account your daemon's record of it names. Give that account what the request needs, on that daemon |
| the tool does not start | its template was made with arguments. Make it with `"arguments": {}` |

## Source

[github.com/divergenetwork/Cli](https://github.com/divergenetwork/Cli)
