//! Running external commands, split into three independent pieces.
//!
//! A [`CommandSpec`] is only data. A [`CommandRunner`] turns a spec into a
//! process. A [`CommandWrapper`] rewrites a spec before it reaches a runner, which
//! is how a toolchain (a Ruby version manager, a container exec) is applied
//! without the code that built the command knowing about it. Nothing here knows
//! about deploys, projects or any particular toolchain.

mod report;
mod runner;

use std::path::PathBuf;

pub use report::{NoopReporter, Reporter};
pub use runner::{CommandRunner, LocalRunner, Outcome, ProcessError, RecordingRunner};

/// What happens to the command's stdout and stderr.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum OutputMode {
    /// Each line goes to the [`Reporter`] as it arrives, and the last lines are
    /// kept in the [`Outcome`].
    #[default]
    Stream,
    /// Collected in full into the [`Outcome`] and not reported. For commands
    /// whose output is the answer, such as `git log`.
    Capture,
    /// Written straight to this process's own stdout and stderr.
    Inherit,
}

/// A command to run. Never inherits stdin: in a front-end that speaks a protocol
/// over stdin, a child that reads it would block and swallow the next request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandSpec {
    pub program: String,
    pub args: Vec<String>,
    /// Appended after `args`. On Windows these are passed to the program
    /// without the quoting `args` get, which `cmd /C` needs; elsewhere they are
    /// ordinary arguments.
    pub raw_args: Vec<String>,
    pub cwd: Option<PathBuf>,
    pub env: Vec<(String, String)>,
    pub output: OutputMode,
}

impl CommandSpec {
    pub fn new(program: impl Into<String>) -> Self {
        Self {
            program: program.into(),
            args: Vec::new(),
            raw_args: Vec::new(),
            cwd: None,
            env: Vec::new(),
            output: OutputMode::default(),
        }
    }

    /// A command line run by the platform shell: `sh -c` or `cmd /C`.
    pub fn shell(command_line: impl Into<String>) -> Self {
        let command_line = command_line.into();
        if cfg!(windows) {
            let mut spec = Self::new("cmd");
            spec.args.push("/C".to_string());
            spec.raw_args.push(command_line);
            spec
        } else {
            let mut spec = Self::new("sh");
            spec.args = vec!["-c".to_string(), command_line];
            spec
        }
    }

    pub fn arg(mut self, argument: impl Into<String>) -> Self {
        self.args.push(argument.into());
        self
    }

    pub fn cwd(mut self, directory: impl Into<PathBuf>) -> Self {
        self.cwd = Some(directory.into());
        self
    }

    pub fn env(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
        self.env.push((key.into(), value.into()));
        self
    }

    pub fn output(mut self, mode: OutputMode) -> Self {
        self.output = mode;
        self
    }
}

/// Rewrites a command before it runs. Wrappers hold no state about the commands
/// they have seen, so one instance serves every command of a run.
pub trait CommandWrapper: Send + Sync {
    fn wrap(&self, spec: CommandSpec) -> CommandSpec;
}

/// Leaves every command as it is, for a project that opts out of a toolchain.
pub struct IdentityWrapper;

impl CommandWrapper for IdentityWrapper {
    fn wrap(&self, spec: CommandSpec) -> CommandSpec {
        spec
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shell_spec_runs_the_whole_line_as_one_argument() {
        let spec = CommandSpec::shell("echo a && echo b");
        if cfg!(windows) {
            assert_eq!(spec.program, "cmd");
            assert_eq!(spec.raw_args, vec!["echo a && echo b"]);
        } else {
            assert_eq!(spec.program, "sh");
            assert_eq!(spec.args, vec!["-c", "echo a && echo b"]);
        }
    }

    #[test]
    fn identity_wrapper_returns_the_spec_unchanged() {
        let spec = CommandSpec::new("git")
            .arg("status")
            .cwd("/tmp")
            .env("A", "1");
        assert_eq!(IdentityWrapper.wrap(spec.clone()), spec);
    }
}
