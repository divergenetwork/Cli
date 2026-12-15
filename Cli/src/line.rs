//! One command line: what stands between an agent and the CLI.
//!
//! The CLI is the crate `diverge-cli`, the code the `diverge` binary
//! runs. It parses the line, puts the request, and answers what it
//! would have printed. This is the little that is not the CLI's:
//!
//! 1. **`diverge run` is built in.** A line is what follows it. One
//!    that is written with it has it taken off: see [`stripped`].
//! 2. **There is no `--daemon` and no `--account`.** The daemon is the
//!    one this tool runs under, reached through the proxy beside the
//!    program, and the one who asks is the tool: see [`Proxy`].
//! 3. **`--timeout` is required.** The CLI takes a line with none, and
//!    then waits for as long as the request does, which for some is
//!    for ever: a list kept open with `--watch`, a log watched, a
//!    request nobody answers. A call that never ends is one an agent
//!    never comes back from, so a line with no `--timeout` is refused
//!    here, and no call can be made that does not end.
//! 4. **`--help` needs none.** The CLI answers a help text without
//!    putting anything, and it is answered as it is.
//! 5. **The answer is what the CLI printed**: its standard output, and
//!    then its standard error. A code that is not `0` is said on a
//!    last line, and makes the call an error. Nothing is fed to the
//!    command's standard input: it is empty.

use std::future::Future;
use std::pin::Pin;

use diverge_cli::run::{Captured, Dial, Line};
use diverge_sdk::container_proxy::inside::Client;
use diverge_sdk::wire::client::handle::Handle;

use crate::NAME;

/// What a line with no `--timeout` is refused with: rule 3.
pub const REQUIRED: &str = "`--timeout <seconds>` is required: a call must say how long it may take, and is abandoned when that long has passed, with what it printed by then answered. Add it anywhere in the list, as [\"agents\", \"list\", \"--timeout\", \"30\"]. Only `--help` needs none.";

/// What a call that printed nothing, and ended well, answers.
pub const NOTHING: &str = "[nothing was printed]";

/// The daemon, as this tool reaches it: through the proxy beside the
/// program, as the tool itself. Rule 2.
pub struct Proxy(pub Client);

impl Dial for Proxy {
    fn dial(&self) -> Pin<Box<dyn Future<Output = Result<Handle, String>> + Send + '_>> {
        Box::pin(async move { self.0.daemon().await.map_err(|error| format!("the daemon could not be reached through the proxy: {error}")) })
    }
}

/// `arguments` with `diverge run` taken off its front, however much of
/// it was written: rule 1. In order, and each at most once:
///
/// 1. A first `diverge`, the program's own name.
/// 2. A first `daemon` that `run` follows. The CLI has no `daemon
///    run`, and a line is often written with one all the same.
/// 3. A first `run`.
///
/// Nothing else is touched: no family of requests is named `diverge`
/// or `run`, and a `daemon` that `run` does not follow is left for the
/// CLI to refuse.
pub fn stripped(mut arguments: Vec<String>) -> Vec<String> {
    if arguments.first().is_some_and(|first| first == "diverge") {
        arguments.remove(0);
    }
    if arguments.first().is_some_and(|first| first == "daemon") && arguments.get(1).is_some_and(|second| second == "run") {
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

/// One call: rules 1 to 5.
pub async fn run(arguments: Vec<String>, dial: &dyn Dial) -> Answer {
    let line = match Line::parse(NAME, stripped(arguments)) {
        Ok(line) => line,
        // Rule 4, and a line the CLI does not take: what it printed in its place.
        Err(said) => return answer(&said),
    };
    // Rule 3.
    if line.timeout.is_none() {
        return Answer { text: REQUIRED.to_string(), failed: true };
    }
    answer(&line.run(dial).await)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(words: &[&str]) -> Vec<String> {
        words.iter().map(|word| word.to_string()).collect()
    }

    /// A daemon that is never reached: nothing here puts a request.
    struct Never;

    impl Dial for Never {
        fn dial(&self) -> Pin<Box<dyn Future<Output = Result<Handle, String>> + Send + '_>> {
            Box::pin(async { Err("no daemon is dialled in a test".to_string()) })
        }
    }

    #[test]
    fn diverge_run_is_built_in_however_much_of_it_is_written() {
        let bare = list(&["agents", "list", "--timeout", "30"]);
        for written in [&["diverge", "run"][..], &["daemon", "run"], &["diverge", "daemon", "run"], &["run"], &[]] {
            let mut line = list(written);
            line.extend(bare.clone());
            assert_eq!(stripped(line), bare, "{written:?}");
        }
        // Taken off once, and only from the front.
        assert_eq!(stripped(list(&["run", "run", "agents"])), list(&["run", "agents"]));
        assert_eq!(stripped(list(&["agents", "run"])), list(&["agents", "run"]));
        assert_eq!(stripped(list(&["diverge", "diverge", "agents"])), list(&["diverge", "agents"]));
        // A `daemon` that `run` does not follow is the CLI's to refuse.
        assert_eq!(stripped(list(&["daemon", "agents", "list"])), list(&["daemon", "agents", "list"]));
        assert_eq!(stripped(list(&["daemon"])), list(&["daemon"]));
        // The families whose names are near are left alone.
        assert_eq!(stripped(list(&["daemons", "list"])), list(&["daemons", "list"]));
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

    #[tokio::test]
    async fn a_line_with_no_timeout_is_refused_and_help_needs_none() {
        // Refused before anything is put: the daemon here cannot be reached.
        for line in [&["agents", "list"][..], &["run", "agents", "list", "--watch"], &["agents", "list", "request-schema"]] {
            assert_eq!(run(list(line), &Never).await, Answer { text: REQUIRED.to_string(), failed: true }, "{line:?}");
        }
        // Help is the CLI's own, and is no failure.
        for line in [&["--help"][..], &["agents", "--help"], &["diverge", "run", "agents", "list", "--help"]] {
            let help = run(list(line), &Never).await;
            assert!(!help.failed && help.text != REQUIRED && help.text.contains("Usage"), "{line:?}: {help:?}");
        }
        // A line the CLI does not take is its refusal, with its code.
        let unknown = run(list(&["no-such-family", "--timeout", "5"]), &Never).await;
        assert!(unknown.failed && unknown.text.ends_with("[exit code 2]"), "{unknown:?}");
    }
}
