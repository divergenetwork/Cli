//! The MCP server at `/mcp`: the one tool an agent calls.

use std::sync::Arc;

use diverge_sdk::container_proxy::inside::Client;
use rmcp::model::{CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation, ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::Value;

use crate::NAME;
use crate::line::{self, Proxy};

/// The tool's name: an agent sees it as `cli_run`.
pub const TOOL: &str = "run";

/// How long a call may take where it does not say, in seconds:
/// fifteen minutes.
pub const USUAL: u64 = 900;

/// How long a call may take at most, in seconds: a day.
pub const LONGEST: u64 = 86_400;

/// What the tool says of itself to the agent that calls it.
const DESCRIPTION: &str = "Run one Diverge CLI command against the civilization this tool runs under, and answer what the CLI prints. \
    `args` is the command line as a list of strings, one word or one JSON body to a string: what follows `diverge run`, as [\"agents\", \"list\"] or [\"agents\", \"create\", \"{\\\"template\\\":\\\"...\\\",\\\"name\\\":\\\"helper\\\"}\"]. A list that begins with `diverge run` has that taken off. Nothing is a shell: no quoting, no pipes, no variables. \
    `timeout` is how many seconds the call may take: 900 where absent, which is fifteen minutes, and 86400 at most, which is a day. When that long has passed the request is abandoned, and what was printed by then is answered. Give it for a request that takes longer, or to end sooner. A request that never ends by itself, a list with `--watch` or a log watched, runs for exactly that long. The CLI's own `--timeout` may still be written in `args`, and the call then ends at whichever is sooner. \
    There is no `--civilization` and no `--account`: the civilization is this one, and the tool acts as itself. What it may do was decided by whoever made it, and may be less than everything. A body's `relay` has another civilization serve the request. \
    `--help` works at every level: [\"--help\"] lists the families of requests, [\"agents\", \"--help\"] the requests of one, [\"agents\", \"create\", \"--help\"] the flags of one. Beneath every request, `request-schema` prints the JSON Schema of the body it takes and `response-schema` the schema of every line it can print. `--jq <filter>` runs a jq filter over every answer. \
    The answer is the CLI's output: one compact JSON line for each answer of the civilization, as `\"created\"`, `{\"found\":{...}}`, `\"not_found\"`, `\"unauthorized\"` or `{\"error\":...}`. Those are answers, and no failure of this tool: read the line. The call fails only where the CLI itself would have exited with an error, a line that does not parse or a timeout among them, and the last line then says `[exit code N]`.";

/// What `run` takes.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Run {
    /// The command line, as a list of strings: what follows `diverge
    /// run`.
    pub args: Vec<String>,
    /// How many seconds the call may take: 1 to 86400, which is a day.
    /// Absent, 900, which is fifteen minutes. When they have passed,
    /// the request is abandoned and what was printed by then is
    /// answered.
    #[serde(default)]
    #[schemars(range(min = 1, max = 86400))]
    pub timeout: Option<u64>,
}

/// How long a call may take, in seconds: what it says, or [`USUAL`]
/// where it says nothing. One that says none, or more than
/// [`LONGEST`], is refused with why.
fn within(timeout: Option<u64>) -> Result<u64, String> {
    match timeout {
        None => Ok(USUAL),
        Some(seconds) if (1..=LONGEST).contains(&seconds) => Ok(seconds),
        Some(seconds) => Err(format!("`timeout` is 1 to {LONGEST} seconds, and {seconds} is not: a day is the most a call may take, and {USUAL} seconds is what it has where none is given")),
    }
}

/// The one tool, its input schema the JSON Schema of [`Run`].
fn tool() -> Tool {
    let schema = serde_json::to_value(schemars::schema_for!(Run)).ok().and_then(|value| value.as_object().cloned()).unwrap_or_default();
    Tool::new(TOOL, DESCRIPTION, Arc::new(schema))
}

/// The MCP server: one for each session the proxy opens. It keeps
/// nothing: every call dials the civilization anew, and leaves nothing open.
#[derive(Clone)]
pub struct Server;

impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build()).with_server_info(Implementation::new(NAME, env!("CARGO_PKG_VERSION")))
    }

    async fn list_tools(&self, _request: Option<PaginatedRequestParams>, _context: RequestContext<RoleServer>) -> Result<ListToolsResult, ErrorData> {
        Ok(ListToolsResult::with_all_items(vec![tool()]))
    }

    async fn call_tool(&self, request: CallToolRequestParams, _context: RequestContext<RoleServer>) -> Result<CallToolResponse, ErrorData> {
        if request.name != TOOL {
            return Err(ErrorData::invalid_params(format!("there is no tool named {}", request.name), None));
        }
        let parameters: Run = match serde_json::from_value(Value::Object(request.arguments.clone().unwrap_or_default())) {
            Ok(parameters) => parameters,
            Err(error) => return Ok(CallToolResponse::from(CallToolResult::error(vec![ContentBlock::text(format!("the parameters are not what this tool takes: {error}. It takes `args`, a list of strings, and optionally `timeout`, a whole number of seconds"))]))),
        };
        let seconds = match within(parameters.timeout) {
            Ok(seconds) => seconds,
            Err(why) => return Ok(CallToolResponse::from(CallToolResult::error(vec![ContentBlock::text(why)]))),
        };
        // On a thread of its own: a run of the CLI's is not a future
        // that may move between threads, since the jq it prints through
        // is not, and a call here is served on whichever thread is free.
        // The thread is the call's until it ends, which is at its
        // timeout at the latest.
        let runtime = tokio::runtime::Handle::current();
        let run = tokio::task::spawn_blocking(move || runtime.block_on(line::run(parameters.args, seconds, &Proxy(Client::new()))));
        let answer = match run.await {
            Ok(answer) => answer,
            Err(error) => return Ok(CallToolResponse::from(CallToolResult::error(vec![ContentBlock::text(format!("the call ended with no answer: {error}"))]))),
        };
        let content = vec![ContentBlock::text(answer.text)];
        Ok(CallToolResponse::from(if answer.failed { CallToolResult::error(content) } else { CallToolResult::success(content) }))
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_tool_takes_a_line_and_how_long_it_may_take() {
        let run: Run = serde_json::from_value(json!({ "args": ["agents", "list"], "timeout": 30 })).expect("a call");
        assert_eq!((run.args.as_slice(), run.timeout), (&["agents".to_string(), "list".to_string()][..], Some(30)));
        // The line alone is a call.
        let bare: Run = serde_json::from_value(json!({ "args": [] })).expect("a line alone");
        assert_eq!(bare.timeout, None);
        // The line is required, and is a list and not a string to be split; the timeout is a whole number of seconds; and there is nothing else.
        for wrong in [
            json!({}),
            json!({ "timeout": 30 }),
            json!({ "args": "agents list", "timeout": 30 }),
            json!({ "args": ["agents", 30] }),
            json!({ "args": ["agents"], "timeout": "30" }),
            json!({ "args": ["agents"], "timeout": -1 }),
            json!({ "args": ["agents"], "timeout": 1.5 }),
            json!({ "args": ["agents"], "timeout_seconds": 30 }),
            json!({ "args": ["agents"], "timeout": 30, "stdin": "" }),
        ] {
            assert!(serde_json::from_value::<Run>(wrong.clone()).is_err(), "{wrong}");
        }
        let tool = tool();
        assert_eq!(tool.name, TOOL);
        let schema = serde_json::to_value(&*tool.input_schema).expect("JSON");
        assert_eq!(schema["required"], json!(["args"]));
        assert_eq!((schema["properties"]["args"]["type"].clone(), schema["properties"]["args"]["items"]["type"].clone()), (json!("array"), json!("string")));
        assert_eq!((schema["properties"]["timeout"]["minimum"].clone(), schema["properties"]["timeout"]["maximum"].clone()), (json!(1), json!(LONGEST)));
        assert_eq!(schema["additionalProperties"], json!(false));
        // One line, and it says what a call has where it says nothing, and the most.
        let description = tool.description.as_deref().unwrap_or_default();
        assert!(!description.contains('\n') && !description.contains("  "), "{description}");
        assert!(description.contains(&format!("{USUAL} where absent")) && description.contains(&format!("{LONGEST} at most")), "{description}");
    }

    #[test]
    fn a_call_has_fifteen_minutes_unless_it_says_and_a_day_at_most() {
        assert_eq!((USUAL, LONGEST), (15 * 60, 24 * 60 * 60));
        assert_eq!(within(None), Ok(USUAL));
        assert_eq!((within(Some(1)), within(Some(30)), within(Some(LONGEST))), (Ok(1), Ok(30), Ok(LONGEST)));
        // No time at all, and more than a day, are refused: nothing is put.
        for refused in [0, LONGEST + 1, u64::MAX] {
            assert!(within(Some(refused)).is_err_and(|why| why.contains("`timeout` is 1 to 86400 seconds")), "{refused}");
        }
    }
}
