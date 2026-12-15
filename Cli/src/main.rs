//! Cli: the tool that is the Diverge command line. An agent gives it
//! what follows `diverge run`, as a list of strings, and has back what
//! the CLI prints.
//!
//! The program is an HTTP server on the container's loopback, at the
//! port [`diverge_sdk::container_proxy::inside::port()`] names, and
//! the proxy the provider puts beside it is its only caller:
//!
//! | path | what it is | where |
//! |---|---|---|
//! | `POST /register` | the registration, once | [`register`] |
//! | `/mcp` | the MCP server: the one tool its agent calls | [`mcp`] |
//!
//! `--schema` prints the JSON Schema of the arguments it takes, which
//! is the `schema` of the image's `.diverge/DIVERGE.md`.
//!
//! The CLI itself is not written here. It is the crate `diverge-cli`,
//! the same code the `diverge` binary runs, and this program is what
//! stands between it and an agent: see [`line`].
//!
//! # Listening first
//!
//! The proxy sends the registration once, the moment the container
//! starts, and a program that is not listening then has failed to
//! start. So the program listens before anything else.

mod arguments;
mod line;
mod mcp;
mod register;

use std::io::Write as _;
use std::sync::Arc;

use rmcp::transport::streamable_http_server::session::local::LocalSessionManager;
use rmcp::transport::{StreamableHttpServerConfig, StreamableHttpService};

use crate::arguments::Arguments;

/// The image's name, as its MCP server states it: an agent sees the
/// tool as `cli_run`. The same as `name` in `.diverge/DIVERGE.md`.
const NAME: &str = "cli";

/// The stack each of the runtime's workers has: sixteen mebibytes, the
/// `diverge` binary's own figure. The largest of the CLI's requests is
/// a deep one to poll. The memory is reserved, not used, until a stack
/// grows into it.
const STACK: usize = 16 * 1024 * 1024;

/// The program: the server, or on `--schema`, the schema.
fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let arguments: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match arguments.as_slice() {
        [] => {}
        ["--schema"] => return schema(),
        _ => {
            let _ = writeln!(std::io::stderr(), "usage: {NAME} [--schema]");
            std::process::exit(2);
        }
    }
    let runtime = tokio::runtime::Builder::new_multi_thread().thread_stack_size(STACK).enable_all().build().expect("the runtime could not be built");
    runtime.block_on(serve());
}

/// `--schema`: the JSON Schema of [`Arguments`] on stdout.
fn schema() {
    let text = serde_json::to_string_pretty(&schemars::schema_for!(Arguments)).expect("the schema is JSON");
    if let Err(error) = writeln!(std::io::stdout(), "{text}") {
        let _ = writeln!(std::io::stderr(), "{error}");
        std::process::exit(1);
    }
}

/// The server, for the container's life, bound on the loopback: the
/// proxy is the only thing that dials it, and it is beside it.
async fn serve() {
    // No MCP session ends for being idle, and none for being slow to
    // begin. rmcp's defaults end a session after five minutes in which
    // neither side sent anything, and one that is not initialized in
    // time. A call here runs for as long as its own `--timeout` says,
    // which may be longer than that, and the only caller is the proxy,
    // which keeps one session for as long as it needs it: a session
    // ends when the proxy ends it, or the container does.
    let mut sessions = LocalSessionManager::default();
    sessions.session_config.keep_alive = None;
    sessions.session_config.init_timeout = None;
    let mcp = StreamableHttpService::new(|| Ok(mcp::Server), Arc::new(sessions), StreamableHttpServerConfig::default());
    let app = axum::Router::new().route("/register", axum::routing::post(register::register)).nest_service("/mcp", mcp);
    let listener = tokio::net::TcpListener::bind(("127.0.0.1", diverge_sdk::container_proxy::inside::port())).await.expect("the port could not be bound");
    axum::serve(listener, app).await.expect("the server stopped unexpectedly");
}

#[cfg(test)]
mod tests {
    use diverge_sdk::shared::containers::info::Document;

    use super::*;

    /// The image's `.diverge/DIVERGE.md` is one Diverge accepts, and
    /// says what the program says: its type, its name, and the schema
    /// of its arguments. A change to [`Arguments`] fails this until the
    /// document's `schema` is what `--schema` prints.
    #[test]
    fn the_document_agrees_with_the_program() {
        let document = Document::parse(include_str!("../.diverge/DIVERGE.md"), false).expect("the document is valid");
        let document = serde_json::to_value(&document).expect("the document is JSON");
        assert_eq!(document["type"], "tool");
        assert_eq!(document["name"], NAME);
        assert_eq!(document["schema"], serde_json::to_value(schemars::schema_for!(Arguments)).expect("the schema is JSON"));
        // Each agent has one of its own, which runs only while something is asked of it.
        assert_eq!((document["scope"].clone(), document["mode"].clone()), (serde_json::json!("instance"), serde_json::json!("lazy")));
    }
}
