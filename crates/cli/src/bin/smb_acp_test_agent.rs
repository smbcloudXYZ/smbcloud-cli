//! `smb agent <arguments>` under the command line `ed-acp-testkit` expects: it launches the
//! agent as `<binary> --acp`, with no subcommand.

use std::process::Command;

fn main() {
    let Some(smb) = std::env::current_exe().ok().and_then(|executable| {
        Some(
            executable
                .parent()?
                .join(format!("smb{}", std::env::consts::EXE_SUFFIX)),
        )
    }) else {
        eprintln!("cannot locate this executable");
        std::process::exit(1);
    };
    let mut command = Command::new(smb);
    command.arg("agent").args(std::env::args_os().skip(1));

    // Replace this process, so a test that kills the agent kills `smb` itself.
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        let error = command.exec();
        eprintln!("cannot start smb: {error}");
        std::process::exit(1);
    }

    #[cfg(not(unix))]
    match command.status() {
        Ok(status) => std::process::exit(status.code().unwrap_or(1)),
        Err(error) => {
            eprintln!("cannot start smb: {error}");
            std::process::exit(1);
        }
    }
}
