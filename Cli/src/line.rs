//! One command line: what stands between an agent and the CLI.
//!
//! The CLI is the crate `diverge-cli`, the code the `diverge` binary
//! runs. It parses the line, puts the request, and answers what it
//! would have printed. This is the little that is not the CLI's:
//!
//! 1. **`diverge run` is built in.** A line is what follows it. One
//!    that is written with it has it taken off: see [`stripped`].
//! 2. **There is no `--civilization` and no `--account`.** The civilization is the
//!    one this tool runs under, reached through the proxy beside the
//!    program, and the one who asks is the tool: see [`Proxy`].
//! 3. **Every call has a timeout, which is the call's own and not the
//!    line's.** The CLI takes a line with no `--timeout`, and then
//!    waits for as long as the request does, which for some is for
//!    ever: a list kept open with `--watch`, a log watched, a request
//!    nobody answers. A call that never ends is one an agent never
//!    comes back from. So the tool takes the seconds beside the line,
//!    fifteen minutes where a call gives none and a day at most, and
//!    no call is put without them: when they have passed the request
//!    is abandoned, and what was printed by then is answered.
//! 4. **The CLI's own `--timeout` is left as it is.** A line may still
//!    carry it, and it does what it does in the CLI. Where it does,
//!    the call ends at whichever of the two is sooner.
//! 5. **The answer is what the CLI printed**: its standard output, and
//!    then its standard error. A code that is not `0` is said on a
//!    last line, and makes the call an error. Nothing is fed to the
//!    command's standard input: it is empty.

use std::future::Future;
use std::pin::Pin;

use diverge_cli::run::{Captured, Dial, Error, Line};
use diverge_sdk::container_proxy::inside::Client;
use diverge_sdk::wire::client::handle::Handle;

use crate::NAME;

/// What a call that printed nothing, and ended well, answers.
pub const NOTHING: &str = "[nothing was printed]";

/// The civilization, as this tool reaches it: through the proxy beside the
/// program, as the tool itself. Rule 2.
pub struct Proxy(pub Client);

impl Dial for Proxy {
    fn dial(&self) -> Pin<Box<dyn Future<Output = Result<Handle, Error>> + Send + '_>> {
        Box::pin(async move { self.0.civilization().await.map_err(|error| Error::Dial(format!("the proxy beside the tool did not reach it: {error}"))) })
    }
}

/// `arguments` with `diverge run` taken off its front, however much of
/// it was written: rule 1. In order, and each at most once:
///
/// 1. A first `diverge`, the program's own name.
/// 2. A first `civilization` that `run` follows. The CLI has no `civilization
///    run`, and a line is often written with one all the same.
/// 3. A first `run`.
///
/// Nothing else is touched: no family of requests is named `diverge`
/// or `run`, and a `civilization` that `run` does not follow is left for the
/// CLI to refuse.
pub fn stripped(mut arguments: Vec<String>) -> Vec<String> {
    if arguments.first().is_some_and(|first| first == "diverge") {
        arguments.remove(0);
    }
    if arguments.first().is_some_and(|first| first == "civilization") && arguments.get(1).is_some_and(|second| second == "run") {
        arguments.remove(0);
    }
    if arguments.first().is_some_and(|first| first == "run") {
        arguments.remove(0);
    }
    arguments
}

/// What a call answers: the text, and whether the call failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    /// What the CLI printed, as text.
    pub text: String,
    /// Whether the CLI would have exited with a code that is not `0`.
    pub failed: bool,
}

/// What the CLI printed, as an answer: rule 5.
pub fn answer(captured: &Captured) -> Answer {
    let mut text = String::from_utf8_lossy(&captured.stdout).into_owned();
    let errors = String::from_utf8_lossy(&captured.stderr);
    if !errors.is_empty() {
        // Each on lines of its own.
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&errors);
    }
    let failed = captured.code != 0;
    if failed {
        if !text.is_empty() && !text.ends_with('\n') {
            text.push('\n');
        }
        text.push_str(&format!("[exit code {}]", captured.code));
    }
    if text.is_empty() {
        text.push_str(NOTHING);
    }
    Answer { text, failed }
}

/// How long a request may take, in seconds: the call's own, or the
/// line's `--timeout` where it has one that is sooner. Rules 3 and 4.
fn within(own: Option<u64>, call: u64) -> u64 {
    own.map_or(call, |own| own.min(call))
}

/// One call, which may take `timeout_seconds` at most: rules 1 to 5.
pub async fn run(arguments: Vec<String>, timeout_seconds: u64, dial: &dyn Dial) -> Answer {
    let mut line = match Line::parse(NAME, stripped(arguments)) {
        Ok(line) => line,
        // A help text, or a line the CLI does not take: what it printed in its place.
        Err(said) => return answer(&said),
    };
    // Rules 3 and 4: the CLI's own timeout abandons the request and
    // keeps what was printed. It is the call's, or the line's own
    // where that is sooner.
    line.timeout = Some(within(line.timeout, timeout_seconds));
    answer(&line.run(dial).await)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| word.to_string()).collect()
    }

    /// A civilization that is never reached: nothing here puts a request.
    struct Never;

    impl Dial for Never {
        fn dial(&self) -> Pin<Box<dyn Future<Output = Result<Handle, Error>> + Send + '_>> {
            Box::pin(async { Err(Error::Dial("no civilization is dialled in a test".to_string())) })
        }
    }

    #[test]
    fn diverge_run_is_built_in_however_much_of_it_is_written() {
        let bare = list(&["agents", "list", "--watch"]);
        for written in [&["diverge", "run"][..], &["civilization", "run"], &["diverge", "civilization", "run"], &["run"], &[]] {
            let mut line = list(written);
            line.extend(bare.clone());
            assert_eq!(stripped(line), bare, "{written:?}");
        }
        // Taken off once, and only from the front.
        assert_eq!(stripped(list(&["run", "run", "agents"])), list(&["run", "agents"]));
        assert_eq!(stripped(list(&["agents", "run"])), list(&["agents", "run"]));
        assert_eq!(stripped(list(&["diverge", "diverge", "agents"])), list(&["diverge", "agents"]));
        // A `civilization` that `run` does not follow is the CLI's to refuse.
        assert_eq!(stripped(list(&["civilization", "agents", "list"])), list(&["civilization", "agents", "list"]));
        assert_eq!(stripped(list(&["civilization"])), list(&["civilization"]));
        // The families whose names are near are left alone.
        assert_eq!(stripped(list(&["civilizations", "list"])), list(&["civilizations", "list"]));
        assert!(stripped(Vec::new()).is_empty());
    }

    #[test]
    fn what_was_printed_is_the_answer() {
        let printed = |stdout: &str, stderr: &str, code: i32| answer(&Captured { stdout: stdout.as_bytes().to_vec(), stderr: stderr.as_bytes().to_vec(), code });
        assert_eq!(printed("\"listed\"\n", "", 0), Answer { text: "\"listed\"\n".to_string(), failed: false });
        // A code that is not 0 is said, and is the call's failure.
        assert_eq!(printed("", "Error: the body is not JSON\n", 1), Answer { text: "Error: the body is not JSON\n[exit code 1]".to_string(), failed: true });
        // What was printed before a failure is answered before it, each on lines of its own.
        assert_eq!(printed("{\"added\":1}", "Error: abandoned", 1).text, "{\"added\":1}\nError: abandoned\n[exit code 1]");
        // A command run in a container may end with a code of its own, and print nothing.
        assert_eq!(printed("", "", 3), Answer { text: "[exit code 3]".to_string(), failed: true });
        // Nothing printed, and nothing wrong: a jq filter that yields nothing.
        assert_eq!(printed("", "", 0), Answer { text: NOTHING.to_string(), failed: false });
        // Bytes that are not text are answered as text all the same.
        assert!(!answer(&Captured { stdout: vec![0xff, 0xfe], stderr: Vec::new(), code: 0 }).text.is_empty());
    }

    #[test]
    fn the_sooner_of_the_two_timeouts_ends_the_call() {
        // With none of its own, the line has the call's: no request is put without one.
        assert_eq!(within(None, 30), 30);
        // Its own is kept where it is sooner, and is no way past the call's.
        assert_eq!((within(Some(5), 30), within(Some(30), 30), within(Some(3600), 30)), (5, 30, 30));
    }

    #[tokio::test]
    async fn every_call_is_put_with_a_timeout_and_the_lines_own_is_left_to_it() {
        // A line is put, with or without a timeout of its own: here the civilization cannot be reached, which is the CLI's failure and not a refusal of the line.
        for line in [&["agents", "list"][..], &["run", "agents", "list", "--watch"], &["diverge", "run", "agents", "list"], &["agents", "list", "--timeout", "30"], &["--timeout", "2", "agents", "list"]] {
            let put = run(list(line), 5, &Never).await;
            assert!(put.failed && put.text.contains("no civilization is dialled in a test"), "{line:?}: {put:?}");
        }
        // Help is the CLI's own, and is no failure.
        for line in [&["--help"][..], &["agents", "--help"], &["diverge", "run", "agents", "list", "--help"]] {
            let help = run(list(line), 5, &Never).await;
            assert!(!help.failed && help.text.contains("Usage"), "{line:?}: {help:?}");
        }
        // A line the CLI does not take is its refusal, with its code.
        let unknown = run(list(&["no-such-family"]), 5, &Never).await;
        assert!(unknown.failed && unknown.text.ends_with("[exit code 2]"), "{unknown:?}");
    }

    #[tokio::test]
    async fn it_is_the_clis_own_tree_without_what_is_a_hosts() {
        let help = |line: &'static [&'static str]| async move { run(list(line), 5, &Never).await.text };
        // The program is named as the tool is, and the families are the CLI's.
        let root = help(&["--help"]).await;
        assert!(root.contains("Usage: cli [OPTIONS] <COMMAND>"), "{root}");
        for family in ["accounts", "agents", "civilizations", "events", "images", "identities", "info", "logs", "postgres", "providers", "requests", "roles", "tools", "volumes"] {
            assert!(root.lines().any(|line| line.trim_start().starts_with(family)), "{family}: {root}");
        }
        // No civilization and no account is named: there is one of each.
        assert!(root.contains("--jq") && root.contains("--timeout") && !root.contains("--civilization") && !root.contains("--account"), "{root}");
        // What needs a machine's own files, its terminal or its identities is not there.
        let listed = |text: &str, request: &str| text.lines().any(|line| line.split_whitespace().next() == Some(request));
        for family in [&["agents", "--help"][..], &["tools", "--help"]] {
            let text = run(list(family), 5, &Never).await.text;
            assert!(listed(&text, "exec") && listed(&text, "transfer") && listed(&text, "list"), "{text}");
            for absent in ["terminal", "download", "upload"] {
                assert!(!listed(&text, absent), "{absent}: {text}");
            }
        }
        let volumes = help(&["volumes", "--help"]).await;
        assert!(listed(&volumes, "transfer") && !listed(&volumes, "download") && !listed(&volumes, "upload"), "{volumes}");
        let identities = help(&["identities", "--help"]).await;
        assert!(listed(&identities, "list") && !listed(&identities, "login"), "{identities}");
        // The schemas are printed with nothing dialled.
        let schema = run(list(&["agents", "list", "request-schema"]), 5, &Never).await;
        assert!(!schema.failed && schema.text.starts_with("{\"$schema\""), "{schema:?}");
    }
}
