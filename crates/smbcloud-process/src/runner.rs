use {
    crate::{CommandSpec, OutputMode, Reporter},
    std::{
        collections::VecDeque,
        io::{BufRead, BufReader, Read},
        process::{Command, Stdio},
        sync::Mutex,
        thread,
    },
    thiserror::Error,
};

/// Lines of output kept in an [`Outcome`] when streaming.
const TAIL_LINES: usize = 200;

#[derive(Debug, Error)]
pub enum ProcessError {
    #[error("failed to start `{program}`: {source}")]
    Spawn {
        program: String,
        source: std::io::Error,
    },
    #[error("failed to read the output of `{program}`: {source}")]
    Read {
        program: String,
        source: std::io::Error,
    },
}

/// How a command ended. A non-zero exit is an outcome, not an error: whether it
/// matters is the caller's call.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Outcome {
    /// `None` when the process was ended by a signal.
    pub exit_code: Option<i32>,
    pub success: bool,
    /// Everything written for [`OutputMode::Capture`], the last lines for
    /// [`OutputMode::Stream`], empty for [`OutputMode::Inherit`].
    pub stdout: String,
    pub stderr: String,
}

pub trait CommandRunner: Send + Sync {
    fn run(&self, spec: &CommandSpec, reporter: &dyn Reporter) -> Result<Outcome, ProcessError>;
}

/// Runs commands as child processes of this one.
pub struct LocalRunner;

impl CommandRunner for LocalRunner {
    fn run(&self, spec: &CommandSpec, reporter: &dyn Reporter) -> Result<Outcome, ProcessError> {
        let mut command = build_command(spec);
        command.stdin(Stdio::null());

        let spawn_error = |source| ProcessError::Spawn {
            program: spec.program.clone(),
            source,
        };

        if spec.output == OutputMode::Inherit {
            let status = command.status().map_err(spawn_error)?;
            return Ok(Outcome {
                exit_code: status.code(),
                success: status.success(),
                ..Outcome::default()
            });
        }

        command.stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = command.spawn().map_err(spawn_error)?;
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();

        // Both pipes are drained while the child runs: waiting first and reading
        // after deadlocks as soon as the output outgrows the pipe buffer.
        let (stdout_text, stderr_text) = thread::scope(|scope| {
            let out = scope.spawn(|| collect(stdout, spec.output, reporter));
            let err = scope.spawn(|| collect(stderr, spec.output, reporter));
            (out.join(), err.join())
        });
        let status = child.wait().map_err(|source| ProcessError::Read {
            program: spec.program.clone(),
            source,
        })?;

        let read_error = |source| ProcessError::Read {
            program: spec.program.clone(),
            source,
        };
        let stdout = stdout_text
            .map_err(|_| read_error(std::io::Error::other("output reader panicked")))?
            .map_err(read_error)?;
        let stderr = stderr_text
            .map_err(|_| read_error(std::io::Error::other("output reader panicked")))?
            .map_err(read_error)?;

        Ok(Outcome {
            exit_code: status.code(),
            success: status.success(),
            stdout,
            stderr,
        })
    }
}

fn build_command(spec: &CommandSpec) -> Command {
    let mut command = Command::new(&spec.program);
    command.args(&spec.args);
    append_raw_args(&mut command, &spec.raw_args);
    if let Some(directory) = &spec.cwd {
        command.current_dir(directory);
    }
    command.envs(spec.env.iter().map(|(key, value)| (key, value)));
    command
}

#[cfg(windows)]
fn append_raw_args(command: &mut Command, raw_args: &[String]) {
    use std::os::windows::process::CommandExt;
    for argument in raw_args {
        command.raw_arg(argument);
    }
}

#[cfg(not(windows))]
fn append_raw_args(command: &mut Command, raw_args: &[String]) {
    command.args(raw_args);
}

fn collect(
    pipe: Option<impl Read>,
    mode: OutputMode,
    reporter: &dyn Reporter,
) -> std::io::Result<String> {
    let Some(pipe) = pipe else {
        return Ok(String::new());
    };

    if mode == OutputMode::Capture {
        let mut bytes = Vec::new();
        let mut pipe = pipe;
        pipe.read_to_end(&mut bytes)?;
        return Ok(String::from_utf8_lossy(&bytes).into_owned());
    }

    let mut tail: VecDeque<String> = VecDeque::with_capacity(TAIL_LINES);
    for line in BufReader::new(pipe).split(b'\n') {
        let line = String::from_utf8_lossy(&line?)
            .trim_end_matches('\r')
            .to_string();
        reporter.remote_line(&line);
        if tail.len() == TAIL_LINES {
            tail.pop_front();
        }
        tail.push_back(line);
    }
    Ok(tail.into_iter().collect::<Vec<_>>().join("\n"))
}

/// A runner for tests: records every spec and answers from a queue of outcomes,
/// then with a success. It starts no processes.
#[derive(Default)]
pub struct RecordingRunner {
    recorded: Mutex<Vec<CommandSpec>>,
    outcomes: Mutex<VecDeque<Outcome>>,
}

impl RecordingRunner {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_outcome(self, outcome: Outcome) -> Self {
        if let Ok(mut queue) = self.outcomes.lock() {
            queue.push_back(outcome);
        }
        self
    }

    pub fn recorded(&self) -> Vec<CommandSpec> {
        self.recorded
            .lock()
            .map(|specs| specs.clone())
            .unwrap_or_default()
    }
}

impl CommandRunner for RecordingRunner {
    fn run(&self, spec: &CommandSpec, _reporter: &dyn Reporter) -> Result<Outcome, ProcessError> {
        if let Ok(mut specs) = self.recorded.lock() {
            specs.push(spec.clone());
        }
        let next = self
            .outcomes
            .lock()
            .ok()
            .and_then(|mut queue| queue.pop_front());
        Ok(next.unwrap_or(Outcome {
            exit_code: Some(0),
            success: true,
            ..Outcome::default()
        }))
    }
}

#[cfg(all(test, unix))]
mod tests {
    use {super::*, crate::NoopReporter, std::sync::Mutex as StdMutex};

    struct Lines(StdMutex<Vec<String>>);

    impl Reporter for Lines {
        fn step_start(&self, _msg: &str) {}
        fn step_done(&self, _msg: &str) {}
        fn step_fail(&self, _msg: &str) {}
        fn remote_line(&self, line: &str) {
            if let Ok(mut lines) = self.0.lock() {
                lines.push(line.to_string());
            }
        }
    }

    #[test]
    fn capture_returns_full_stdout_and_stderr_separately() -> Result<(), ProcessError> {
        let spec = CommandSpec::shell("echo out; echo err 1>&2").output(OutputMode::Capture);
        let outcome = LocalRunner.run(&spec, &NoopReporter)?;
        assert!(outcome.success);
        assert_eq!(outcome.stdout.trim(), "out");
        assert_eq!(outcome.stderr.trim(), "err");
        Ok(())
    }

    #[test]
    fn stream_reports_each_line() -> Result<(), ProcessError> {
        let reporter = Lines(StdMutex::new(Vec::new()));
        let spec = CommandSpec::shell("echo one; echo two");
        LocalRunner.run(&spec, &reporter)?;
        let mut seen = reporter.0.lock().map(|l| l.clone()).unwrap_or_default();
        seen.sort();
        assert_eq!(seen, vec!["one", "two"]);
        Ok(())
    }

    #[test]
    fn output_larger_than_the_pipe_buffer_does_not_deadlock() -> Result<(), ProcessError> {
        let spec = CommandSpec::shell("yes line | head -n 200000").output(OutputMode::Capture);
        let outcome = LocalRunner.run(&spec, &NoopReporter)?;
        assert!(outcome.success);
        assert_eq!(outcome.stdout.lines().count(), 200_000);
        Ok(())
    }

    #[test]
    fn a_failing_command_is_an_outcome_not_an_error() -> Result<(), ProcessError> {
        let outcome = LocalRunner.run(&CommandSpec::shell("exit 3"), &NoopReporter)?;
        assert!(!outcome.success);
        assert_eq!(outcome.exit_code, Some(3));
        Ok(())
    }

    #[test]
    fn a_missing_program_is_a_spawn_error() {
        let result = LocalRunner.run(&CommandSpec::new("definitely-not-a-program"), &NoopReporter);
        assert!(matches!(result, Err(ProcessError::Spawn { .. })));
    }

    #[test]
    fn stdin_is_never_inherited() -> Result<(), ProcessError> {
        let spec = CommandSpec::shell("cat").output(OutputMode::Capture);
        let outcome = LocalRunner.run(&spec, &NoopReporter)?;
        assert!(outcome.success);
        assert!(outcome.stdout.is_empty());
        Ok(())
    }

    #[test]
    fn cwd_and_env_reach_the_child() -> Result<(), ProcessError> {
        let spec = CommandSpec::shell("pwd; echo $PROBE")
            .cwd("/")
            .env("PROBE", "set")
            .output(OutputMode::Capture);
        let outcome = LocalRunner.run(&spec, &NoopReporter)?;
        assert_eq!(outcome.stdout.lines().collect::<Vec<_>>(), vec!["/", "set"]);
        Ok(())
    }

    #[test]
    fn recording_runner_records_and_replays_outcomes() -> Result<(), ProcessError> {
        let runner = RecordingRunner::new().with_outcome(Outcome {
            exit_code: Some(1),
            success: false,
            ..Outcome::default()
        });
        let first = runner.run(&CommandSpec::new("a"), &NoopReporter)?;
        let second = runner.run(&CommandSpec::new("b"), &NoopReporter)?;
        assert!(!first.success);
        assert!(second.success);
        assert_eq!(runner.recorded().len(), 2);
        Ok(())
    }
}
