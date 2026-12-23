//! The arguments a tool of this image is made with: the `arguments` of
//! its template.

use serde::{Deserialize, Serialize};

// Every member is stated here and nowhere else: `--schema` prints this
// type's JSON Schema, which is the `schema` of the image's
// `.diverge/DIVERGE.md`, and `/register` reads the arguments as this
// type. An unknown member is refused, so a misspelled setting is never
// silently ignored.

/// Cli takes no arguments: `{}`. Any member is refused.
//
// There is nothing to choose: the tool asks the civilization for everything,
// and what it is told to do is each call's own. See
// [`register`](crate::register).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Arguments {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_arguments_are_read() {
        assert_eq!(serde_json::from_str::<Arguments>("{}").expect("no member is required"), Arguments {});
        // Not a civilization, not an account, and not a list of grants: there is nothing to say.
        for member in [r#"{"civilization":"local"}"#, r#"{"account":"admin"}"#, r#"{"grants":[]}"#] {
            assert!(serde_json::from_str::<Arguments>(member).is_err(), "{member}");
        }
    }
}
