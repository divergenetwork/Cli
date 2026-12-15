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

/// What the tool says of itself to the agent that calls it.
const DESCRIPTION: &str = "Run one Diverge CLI command against the daemon this tool runs under, and answer what the CLI prints. \
    `args` is the command line as a list of strings, one word or one JSON body to a string: what follows `diverge run`, as [\"agents\", \"list\"] or [\"agents\", \"create\", \"{\\\"template\\\":\\\"...\\\",\\\"name\\\":\\\"helper\\\"}\"]. A list that begins with `diverge run` has that taken off. Nothing is a shell: no quoting, no pipes, no variables. \
    `timeout_seconds` is required: how long the call may take. When that long has passed the request is abandoned, and what was printed by then is answered. Choose it for the request: seconds for a read, minutes for a build. A request that never ends by itself, a list with `--watch` or a log watched, runs for exactly that long. The CLI's own `--timeout` may still be written in `args`, and the call then ends at whichever is sooner. \
    There is no `--daemon` and no `--account`: the daemon is this one, and the tool acts as itself, as an administrator of it. A body's `relay` has another daemon serve the request. \
    `--help` works at every level: [\"--help\"] lists the families of requests, [\"agents\", \"--help\"] the requests of one, [\"agents\", \"create\", \"--help\"] the flags of one. Beneath every request, `request-schema` prints the JSON Schema of the body it takes and `response-schema` the schema of every line it can print. `--jq <filter>` runs a jq filter over every answer. \
    The answer is the CLI's output: one compact JSON line for each answer of the daemon, as `\"created\"`, `{\"found\":{...}}`, `\"not_found\"`, `\"forbidden\"` or `{\"error\":...}`. Those are answers, and no failure of this tool: read the line. The call fails only where the CLI itself would have exited with an error, a line that does not parse or a timeout among them, and the last line then says `[exit code N]`.";

/// What `run` takes.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Run {
    /// The command line, as a list of strings: what follows `diverge
    /// run`.
    pub args: Vec<String>,
    /// How many seconds the call may take, 1 or more. When they have
    /// passed, the request is abandoned and what was printed by then
    /// is answered.
    #[schemars(range(min = 1))]
    pub timeout_seconds: u64,
}

/// The one tool, its input schema the JSON Schema of [`Run`].
fn tool() -> Tool {
    let schema = serde_json::to_value(schemars::schema_for!(Run)).ok().and_then(|value| value.as_object().cloned()).unwrap_or_default();
    Tool::new(TOOL, DESCRIPTION, Arc::new(schema))
}

/// The MCP server: one for each session the proxy opens. It keeps
/// nothing: every call dials the daemon anew, and leaves nothing open.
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
            Err(error) => return Ok(CallToolResponse::from(CallToolResult::error(vec![ContentBlock::text(format!("the parameters are not what this tool takes: {error}. It takes `args`, a list of strings, and `timeout_seconds`, a number of seconds, and both are required"))]))),
        };
        if parameters.timeout_seconds == 0 {
            return Ok(CallToolResponse::from(CallToolResult::error(vec![ContentBlock::text("`timeout_seconds` is 1 or more: a call with no time can put nothing")])));
        }
        let answer = line::run(parameters.args, parameters.timeout_seconds, &Proxy(Client::new())).await;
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
        let run: Run = serde_json::from_value(json!({ "args": ["agents", "list"], "timeout_seconds": 30 })).expect("a call");
        assert_eq!((run.args.as_slice(), run.timeout_seconds), (&["agents".to_string(), "list".to_string()][..], 30));
        assert!(serde_json::from_value::<Run>(json!({ "args": [], "timeout_seconds": 1 })).is_ok());
        // Both are required; the line is a list and not a string to be split; the timeout is a whole number of seconds; and there is nothing else.
        for wrong in [
            json!({}),
            json!({ "args": ["agents", "list"] }),
            json!({ "timeout_seconds": 30 }),
            json!({ "args": "agents list", "timeout_seconds": 30 }),
            json!({ "args": ["agents", 30], "timeout_seconds": 30 }),
            json!({ "args": ["agents"], "timeout_seconds": "30" }),
            json!({ "args": ["agents"], "timeout_seconds": -1 }),
            json!({ "args": ["agents"], "timeout_seconds": 1.5 }),
            json!({ "args": ["agents"], "timeout_seconds": 30, "stdin": "" }),
        ] {
            assert!(serde_json::from_value::<Run>(wrong.clone()).is_err(), "{wrong}");
        }
        let tool = tool();
        assert_eq!(tool.name, TOOL);
        let schema = serde_json::to_value(&*tool.input_schema).expect("JSON");
        assert_eq!(schema["required"], json!(["args", "timeout_seconds"]));
        assert_eq!((schema["properties"]["args"]["type"].clone(), schema["properties"]["args"]["items"]["type"].clone()), (json!("array"), json!("string")));
        assert_eq!((schema["properties"]["timeout_seconds"]["type"].clone(), schema["properties"]["timeout_seconds"]["minimum"].clone()), (json!("integer"), json!(1)));
        assert_eq!(schema["additionalProperties"], json!(false));
        // One line, and it says the one rule that is not the CLI's.
        let description = tool.description.as_deref().unwrap_or_default();
        assert!(!description.contains('\n') && !description.contains("  ") && description.contains("`timeout_seconds` is required"), "{description}");
    }
}
