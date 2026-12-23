---
{
  "type": "tool",
  "name": "cli",
  "description": "Gives an agent the Diverge command line: every request the civilization takes, as an administrator of it.",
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
your civilization takes, the way you do with `diverge run`, and reads what
the CLI prints.

**An agent that has this tool is an administrator of your civilization.**
Give it only to an agent you would hand the civilization itself.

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
strings, what you would write after `diverge run`, and optionally how
many seconds the call may take.

```json
{ "args": ["agents", "list"], "timeout": 30 }
```

- **It is the CLI.** Every family of requests, `--help` at every level,
  `request-schema` and `response-schema` beneath every request, and
  `--jq`. The Diverge skills that teach the CLI teach this tool.
- **Every call has a timeout**: fifteen minutes unless the agent gives
  another, and a day at most. The call ends when it has passed, with
  what was printed by then, so no call runs for ever. A list kept open
  with `--watch` runs for exactly that long. The CLI's own `--timeout`
  still works in the list, and the sooner of the two ends the call.
- **There is no `--civilization` and no `--account`.** The civilization is the one
  the tool runs under, and the tool acts as itself. A request's `relay`
  still has another civilization serve it.
- **A line written with `diverge run` in front** has that taken off.
- **It has no terminal, and moves no file to or from a machine.** The
  requests `terminal`, `download`, `upload` and `identities login` are
  not there. `transfer` moves files between containers and volumes,
  and `exec` runs a command in one.
- **Two requests do less than in the CLI**, which feeds them from its
  standard input, and the tool has none. `tools api` and
  `tools frontend` send a request with no body. `requests listen`
  shows the requests that wait, and cannot answer one.

What an agent makes with it is recorded on the civilization as made by that
agent's Cli tool.

## What it is allowed to do

Everything. It asks your civilization for every action there is, over
everything:

- **Agents and tools**, and their templates: make, change and delete
  them, give any agent any tool, message agents, run commands in any
  container, read and write its files, read every log.
- **Accounts and roles**: make and delete them, and so decide who may
  do what, itself included.
- **Providers and other civilizations**: add and remove them, and have
  another civilization serve a request.
- **Volumes, the database and images**: read, write and delete them.
- **The identities signed in on the civilization's host.**

Nothing narrows it, and there is no argument that does. For an agent
that should do less, use a tool made for that one thing.

## What it keeps

Nothing. Each call stands alone.

## If it does not work

| what the agent sees | why, and what to do |
|---|---|
| `[exit code 1]`, and that the request was not complete within its seconds | the call's `timeout` was too short for the request: it is fifteen minutes where none is given. Ask again with more |
| `[exit code 2]` | the line is not one the CLI takes. `["--help"]`, or `--help` after any family, says what is |
| `"forbidden"` on a request with `relay` | the other civilization decides, by the account your civilization's record of it names. Give that account what the request needs, on that civilization |
| the tool does not start | its template was made with arguments. Make it with `"arguments": {}` |

## Source

[github.com/divergenetwork/Cli](https://github.com/divergenetwork/Cli)
