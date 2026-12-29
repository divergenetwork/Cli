---
{
  "type": "tool",
  "name": "cli",
  "description": "Gives an agent the Diverge command line: every request the civilization takes, as far as you allow it.",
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

**You decide what it may do, with the template's `authorizer`.** With
`"admin"`, an agent that has this tool can do anything on your
civilization: give that one only to an agent you would hand the
civilization itself.

## Setting it up

Make a tool template, and attach it to the agent or list it in the
`tools` of the agent's template:

```json
{
  "image": {"digest": "sha256:<this image's digest>",
            "references": [{"registry": "registry.diverge.network", "name": "diverge/cli"}]},
  "extra_memory": 0,
  "extra_disk": 0,
  "arguments": {},
  "authorizer": "admin"
}
```

- **`arguments`** is empty: it takes none.
- **`authorizer`** is what the tool may do, and so what the agent may do
  with it: see [What it is allowed to do](#what-it-is-allowed-to-do).

Each agent you give it to has one of its own.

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
  not there. `transfer` moves files between containers, and `exec`
  runs a command in one.
- **`tools api` and `tools frontend` send a request with no body.** The
  CLI reads the body from its standard input, and the tool has none.

What an agent makes with it is recorded on the civilization as made by that
agent's Cli tool.

## What it is allowed to do

What its template's `authorizer` allows, whatever the agent asks for:

- **`"admin"`: everything.** The agent can make, change and delete
  agents, tools and their templates, run commands in any container,
  read and delete every log, and work on providers, other
  civilizations, images, the database and the identities signed in on
  the civilization's host. It can also make accounts and templates that
  are `"admin"` themselves, and so decide who may do what.
- **An authorizer tool of yours: what that tool allows**, request by
  request. An agent that is refused is told so, with the tool's reason
  if it gives one.
- **`"none"`: nothing.** Every request is refused, and only `--help`
  and the schemas work.

The `authorizer` is part of the template. To change it, make another
template, detach this one and attach the other.

## What it keeps

Nothing. Each call stands alone.

## If it does not work

| what the agent sees | why, and what to do |
|---|---|
| `[exit code 1]`, and that the request was not complete within its seconds | the call's `timeout` was too short for the request: it is fifteen minutes where none is given. Ask again with more |
| `[exit code 2]` | the line is not one the CLI takes. `["--help"]`, or `--help` after any family, says what is |
| `"unauthorized"`, or `{"unauthorized_with_message":…}` | the template's `authorizer` does not allow the request. Allow it there, or give the agent a tool whose template names another |
| `{"unauthorized_with_error":…}` | the authorizer tool gave no answer. Its log says why |
| `"unauthorized"` on a request with `relay` only | the other civilization refused it, by the account your civilization's record of it names. That account's authorizer, on that civilization, is what must allow it |
| the tool does not start | its template was made with arguments. Make it with `"arguments": {}` |

## Source

[github.com/divergenetwork/Cli](https://github.com/divergenetwork/Cli)
