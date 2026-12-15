//! `POST /register`: the registration, once, and what the tool asks of
//! the daemon, which is everything.

use std::sync::OnceLock;

use axum::Json;
use axum::http::StatusCode;
use diverge_sdk::container_proxy::inside::register::request::Request;
use diverge_sdk::container_proxy::inside::register::response::Response;
use diverge_sdk::shared::permission::{self, Grant, Reach, Tagging, accounts, agents, agents_templates, daemons, events, identities, images, postgres, postgres_compartments, providers, providers_daemons, roles, tools, tools_templates, volumes};
use serde_json::{Value, json};

use crate::arguments::Arguments;

/// That the one registration was made.
static REGISTERED: OnceLock<()> = OnceLock::new();

/// Both ways of tagging.
fn tagging() -> Vec<Tagging> {
    vec![Tagging::Tag, Tagging::Untag]
}

/// What the tool asks of the daemon: **everything**. Every action of
/// every kind there is, over any record, with any tag.
///
/// The tool is the command line, and a command line does what the one
/// who holds it may do. Here that is the tool itself: a container has
/// what it asks for and is given, and nothing by who calls it. So an
/// agent that has this tool is an administrator of its daemon, and
/// whoever gives the tool to an agent decides that by giving it.
///
/// The kinds are the SDK's fifteen. One that a later Diverge adds is
/// not asked for until it is added here.
fn permissions() -> Vec<Grant> {
    let any = || permission::Within::Any;
    vec![
        // Agents, and their templates.
        Grant::Agents(agents::Permission::Make(vec![agents::Make::Create])),
        Grant::Agents(agents::Permission::Over {
            actions: vec![agents::Over::Get, agents::Over::List, agents::Over::Edit, agents::Over::Delete, agents::Over::Message, agents::Over::Logs, agents::Over::Download, agents::Over::Upload, agents::Over::Transfer, agents::Over::Filetree, agents::Over::Exec, agents::Over::Connect, agents::Over::Request, agents::Over::Usage],
            within: agents::Within::Any,
        }),
        Grant::Agents(agents::Permission::Tags { actions: tagging(), within: agents::Within::Any, tags: any() }),
        Grant::AgentsTemplates(agents_templates::Permission::Make(vec![agents_templates::Make::Create])),
        Grant::AgentsTemplates(agents_templates::Permission::Over { actions: vec![agents_templates::Over::Get, agents_templates::Over::List, agents_templates::Over::Arguments, agents_templates::Over::Delete], within: agents_templates::Within::Any }),
        Grant::AgentsTemplates(agents_templates::Permission::Tags { actions: tagging(), within: agents_templates::Within::Any, tags: any() }),
        // Tools, and their templates: among them, giving any agent any tool and taking it.
        Grant::Tools(tools::Permission::Over {
            actions: vec![tools::Over::Get, tools::Over::List, tools::Over::Arguments, tools::Over::Download, tools::Over::Upload, tools::Over::Transfer, tools::Over::Filetree, tools::Over::Exec, tools::Over::Frontend, tools::Over::Api, tools::Over::Connect, tools::Over::Logs, tools::Over::Request, tools::Over::Usage],
            within: tools::Within::Any,
        }),
        Grant::Tools(tools::Permission::Tags { actions: tagging(), within: tools::Within::Any, tags: any() }),
        Grant::ToolsTemplates(tools_templates::Permission::Make(vec![tools_templates::Make::Create])),
        Grant::ToolsTemplates(tools_templates::Permission::Over { actions: vec![tools_templates::Over::Get, tools_templates::Over::List, tools_templates::Over::Arguments, tools_templates::Over::Delete], within: tools_templates::Within::Any }),
        Grant::ToolsTemplates(tools_templates::Permission::Attach { actions: vec![tools_templates::Attach::Attach, tools_templates::Attach::Detach], within: tools_templates::Within::Any, agents: agents::Within::Any }),
        Grant::ToolsTemplates(tools_templates::Permission::Tags { actions: tagging(), within: tools_templates::Within::Any, tags: any() }),
        // Providers, and the daemons seen through them.
        Grant::Providers(providers::Permission::Make(vec![providers::Make::Add])),
        Grant::Providers(providers::Permission::Over { actions: vec![providers::Over::Get, providers::Over::List, providers::Over::Read, providers::Over::Edit, providers::Over::Delete, providers::Over::Enable, providers::Over::Disable], within: Reach::Any }),
        Grant::Providers(providers::Permission::Tags { actions: tagging(), within: Reach::Any, tags: any() }),
        Grant::ProvidersDaemons(providers_daemons::Permission::Over { actions: vec![providers_daemons::Over::List, providers_daemons::Over::Listen, providers_daemons::Over::Message], within: Reach::Any }),
        // The records of other daemons, and relaying to them.
        Grant::Daemons(daemons::Permission::Make(vec![daemons::Make::Add])),
        Grant::Daemons(daemons::Permission::Over { actions: vec![daemons::Over::Get, daemons::Over::List, daemons::Over::Edit, daemons::Over::Delete, daemons::Over::Relay], within: Reach::Any }),
        Grant::Daemons(daemons::Permission::Tags { actions: tagging(), within: Reach::Any, tags: any() }),
        // Accounts and roles: who may do what.
        Grant::Accounts(accounts::Permission::Make(vec![accounts::Make::Create])),
        Grant::Accounts(accounts::Permission::Over { actions: vec![accounts::Over::Get, accounts::Over::List, accounts::Over::Edit, accounts::Over::Delete, accounts::Over::Logs, accounts::Over::Disconnect, accounts::Over::Request], within: Reach::Any }),
        Grant::Accounts(accounts::Permission::Tags { actions: tagging(), within: Reach::Any, tags: any() }),
        Grant::Roles(roles::Permission::Make(vec![roles::Make::Create])),
        Grant::Roles(roles::Permission::Over { actions: vec![roles::Over::Get, roles::Over::List, roles::Over::Edit, roles::Over::Delete, roles::Over::Grant], within: Reach::Any }),
        Grant::Roles(roles::Permission::Tags { actions: tagging(), within: Reach::Any, tags: any() }),
        // Storage: volumes, and the database.
        Grant::Volumes(volumes::Permission::Make(vec![volumes::Make::Create])),
        Grant::Volumes(volumes::Permission::Over {
            actions: vec![volumes::Over::Get, volumes::Over::List, volumes::Over::Edit, volumes::Over::Delete, volumes::Over::Stat, volumes::Over::Download, volumes::Over::Upload, volumes::Over::Transfer, volumes::Over::Mount, volumes::Over::Filetree, volumes::Over::FuseServe],
            within: Reach::Any,
        }),
        Grant::Volumes(volumes::Permission::Tags { actions: tagging(), within: Reach::Any, tags: any() }),
        Grant::Postgres(postgres::Permission(vec![postgres::Action::Get, postgres::Action::List])),
        Grant::PostgresCompartments(postgres_compartments::Permission::Over { actions: vec![postgres_compartments::Over::Get, postgres_compartments::Over::List, postgres_compartments::Over::Create, postgres_compartments::Over::Connect, postgres_compartments::Over::Delete], within: Reach::Any }),
        Grant::PostgresCompartments(postgres_compartments::Permission::Tags { actions: tagging(), within: Reach::Any, tags: any() }),
        // What happened, images, and the host's identities.
        Grant::Events(events::Permission(vec![events::Action::List])),
        Grant::Images(images::Permission::Over { actions: vec![images::Action::Build, images::Action::Push, images::Action::Get, images::Action::List, images::Action::Delete, images::Action::Publish, images::Action::Merge], within: Reach::Any }),
        Grant::Identities(identities::Permission::Make(vec![identities::Make::Login])),
        Grant::Identities(identities::Permission::Over { actions: vec![identities::Over::Get, identities::Over::List, identities::Over::Login], within: Reach::Any }),
        Grant::Identities(identities::Permission::Tags { actions: tagging(), within: Reach::Any, tags: any() }),
    ]
}

/// `POST /register`. The rules:
///
/// 1. Arguments that are not [`Arguments`] are `400`, with why: this
///    is the only check of them there is, and what it says is what a
///    person reads as the tool's start error.
/// 2. A second registration is `409`, whatever it carries.
/// 3. Otherwise `200`, with [`permissions`]. This tool declares no
///    tools of its own.
pub async fn register(Json(request): Json<Request>) -> Result<(StatusCode, Json<Response>), (StatusCode, Json<Value>)> {
    // Rule 1.
    serde_json::from_value::<Arguments>(request.arguments.clone()).map_err(|error| (StatusCode::BAD_REQUEST, Json(json!({ "kind": "arguments", "error": error.to_string() }))))?;
    // Rule 2.
    if REGISTERED.set(()).is_err() {
        return Err((StatusCode::CONFLICT, Json(json!({ "kind": "registered", "error": "already registered, and it never changes" }))));
    }
    // Rule 3.
    Ok((StatusCode::OK, Json(Response { dependencies: Vec::new(), permissions: permissions() })))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every grant the tool asks for, written out. A grant dropped from
    /// [`permissions`] by mistake, or an action from one, fails this.
    #[test]
    fn the_tool_asks_for_everything() {
        let any = |kind: &str, actions: Value| json!({ kind: { "actions": actions, "within": "any" } });
        let tags = |kind: &str| json!({ kind: { "actions": ["tag", "untag"], "within": "any", "tags": "any" } });
        let whole = json!([
            { "agents": ["create"] },
            any("agents", json!(["get", "list", "edit", "delete", "message", "logs", "download", "upload", "transfer", "filetree", "exec", "connect", "request", "usage"])),
            tags("agents"),
            { "agents_templates": ["create"] },
            any("agents_templates", json!(["get", "list", "arguments", "delete"])),
            tags("agents_templates"),
            any("tools", json!(["get", "list", "arguments", "download", "upload", "transfer", "filetree", "exec", "frontend", "api", "connect", "logs", "request", "usage"])),
            tags("tools"),
            { "tools_templates": ["create"] },
            any("tools_templates", json!(["get", "list", "arguments", "delete"])),
            { "tools_templates": { "actions": ["attach", "detach"], "within": "any", "agents": "any" } },
            tags("tools_templates"),
            { "providers": ["add"] },
            any("providers", json!(["get", "list", "read", "edit", "delete", "enable", "disable"])),
            tags("providers"),
            any("providers_daemons", json!(["list", "listen", "message"])),
            { "daemons": ["add"] },
            any("daemons", json!(["get", "list", "edit", "delete", "relay"])),
            tags("daemons"),
            { "accounts": ["create"] },
            any("accounts", json!(["get", "list", "edit", "delete", "logs", "disconnect", "request"])),
            tags("accounts"),
            { "roles": ["create"] },
            any("roles", json!(["get", "list", "edit", "delete", "grant"])),
            tags("roles"),
            { "volumes": ["create"] },
            any("volumes", json!(["get", "list", "edit", "delete", "stat", "download", "upload", "transfer", "mount", "filetree", "fuse_serve"])),
            tags("volumes"),
            { "postgres": ["get", "list"] },
            any("postgres_compartments", json!(["get", "list", "create", "connect", "delete"])),
            tags("postgres_compartments"),
            { "events": ["list"] },
            any("images", json!(["build", "push", "get", "list", "delete", "publish", "merge"])),
            { "identities": ["login"] },
            any("identities", json!(["get", "list", "login"])),
            tags("identities"),
        ]);
        assert_eq!(serde_json::to_value(permissions()).expect("the grants are JSON"), whole);
        // Every one of the fifteen kinds is asked for.
        let kinds: std::collections::BTreeSet<String> = whole.as_array().expect("a list").iter().flat_map(|grant| grant.as_object().expect("a grant").keys().cloned()).collect();
        assert_eq!(kinds.len(), 15);
        // What is written here is what the daemon reads back as grants.
        assert!(serde_json::from_value::<Vec<Grant>>(whole).is_ok());
    }
}
