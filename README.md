# Cli

Cli for [Diverge](https://github.com/divergenetwork/Diverge): a tool
that gives an agent the Diverge command line.

| | |
|---|---|
| **Image** | [`registry.diverge.network/diverge/cli`](https://diverge.network/registry/diverge/cli) |
| **Folder** | [`Cli`](Cli) |
| **Document** | [`Cli/.diverge/DIVERGE.md`](Cli/.diverge/DIVERGE.md) |

An agent has one tool, `cli_run`, and gives it what follows
`diverge run`, as a list of strings, and optionally how many seconds
the call may take:

```json
{ "args": ["agents", "list"], "timeout": 30 }
```

It answers what the CLI prints. Every request is there, with `--help`,
the schemas and `--jq`. Every call has a timeout, fifteen minutes
unless it gives another and a day at most, so none runs for ever. The civilization is the one the tool runs under, and the tool acts as
an administrator of it: **an agent that has this tool can do anything
on its civilization.** The [document](Cli/.diverge/DIVERGE.md) says how to
give it to an agent.

What follows is for working on this repository.

## How it is built

The CLI is not written here. It is the crate
[`diverge-cli`](https://github.com/divergenetwork/Diverge/tree/main/diverge-cli),
the code the `diverge` binary runs, imported with none of its host's
parts. `Cli/src/line.rs` is what stands between it and an agent: the
prefix taken off, the call's timeout made the CLI's, and what was
printed made the answer. `diverge-cli` and `diverge-sdk` are always the same version.
Each call runs on a thread of its own, since a run of the CLI's does
not move between threads.

`diverge-cli` is on crates.io from 1.0.4. It is imported with
`default-features = false`, which leaves out the civilization and the
provider it otherwise builds.

## Releasing

By hand, from Actions: **release cli**. The version is the `version`
in [`Cli/Cargo.toml`](Cli/Cargo.toml).

## License

[MIT](LICENSE), © Objective Artificial Intelligence, Inc.
