//! `POST /register`: the registration, once.

use axum::Json;
use axum::http::StatusCode;
use diverge_sdk::container_proxy::inside::register::request::Request;
use serde_json::{Value, json};
use tokio::sync::OnceCell;

use crate::arguments::Arguments;

/// That the one registration was made.
static REGISTERED: OnceCell<()> = OnceCell::const_new();

/// `POST /register`. The rules:
///
/// 1. Arguments that are not [`Arguments`] are `400`, with why: this
///    is the only check of them there is, and what it says is what a
///    person reads as the tool's start error.
/// 2. A second registration is `409`, whatever it carries.
/// 3. Otherwise `204`. The program says nothing of what it will ask of
///    the civilization: the `authorizer` of its template decides each
///    request, and so what an agent that has this tool may do.
pub async fn register(Json(request): Json<Request>) -> Result<StatusCode, (StatusCode, Json<Value>)> {
    // Rule 1.
    serde_json::from_value::<Arguments>(request.arguments).map_err(|error| (StatusCode::BAD_REQUEST, Json(json!({ "kind": "arguments", "error": error.to_string() }))))?;
    // Rule 2.
    REGISTERED.set(()).map_err(|_| (StatusCode::CONFLICT, Json(json!({ "kind": "registered", "error": "already registered, and it never changes" }))))?;
    // Rule 3.
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tool's registration, with `arguments`.
    fn request(arguments: Value) -> Request {
        serde_json::from_value(json!({
            "kind": "tool",
            "image": { "digest": "sha256:aa", "references": [] },
            "template": "aa",
            "owner": { "agent": { "template": "bb", "index": 0 } },
            "arguments": arguments,
        }))
        .expect("a registration")
    }

    /// Rules 1 to 3, in one test: the registration is the process's.
    #[tokio::test]
    async fn it_is_registered_once_and_with_no_arguments() {
        let refused = register(Json(request(json!({ "civilization": "local" })))).await.expect_err("an argument is refused");
        assert_eq!((refused.0, refused.1.0["kind"].clone()), (StatusCode::BAD_REQUEST, json!("arguments")));
        // A refused registration was none: the first good one is taken.
        assert_eq!(register(Json(request(json!({})))).await.expect("the first"), StatusCode::NO_CONTENT);
        let again = register(Json(request(json!({})))).await.expect_err("a second is refused");
        assert_eq!((again.0, again.1.0["kind"].clone()), (StatusCode::CONFLICT, json!("registered")));
    }
}
