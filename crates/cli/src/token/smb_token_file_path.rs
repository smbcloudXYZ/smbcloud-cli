use {
    crate::private_file,
    dirs::home_dir,
    log::debug,
    smbcloud_network::environment::Environment,
    std::path::{Path, PathBuf},
};

/// The pre-multi-account `token` file, if it exists. Accounts now live in
/// `accounts.json` (see [`crate::accounts`]); this file is only read until the
/// next account command migrates it.
pub fn smb_token_file_path(env: Environment) -> Option<PathBuf> {
    match home_dir() {
        Some(home_path) => {
            let token_path = [&env.smb_dir(), "/token"].join("");
            let token_file = home_path.join(Path::new(&token_path));
            if token_file.exists() && token_file.is_file() {
                // Older releases wrote it readable by other users.
                if let Err(e) = private_file::restrict(&token_file) {
                    debug!("Could not restrict the token file: {e}");
                }
                return Some(token_file);
            }
            None
        }
        None => {
            debug!("Failed to get home directory.");
            None
        }
    }
}
