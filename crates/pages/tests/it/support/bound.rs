//! A program that ends with the test that started it, also when that test is
//! killed and cleans up nothing. The program's tests read this file too.

use std::path::Path;
use std::process::Command;

/// The command for `program`. Linux ends it when the thread that started it is
/// gone, asked by util-linux's `setpriv`, which then becomes the program under
/// the same process id. Without `setpriv`, `program` as it is.
pub fn bound(program: &Path) -> Command {
    let path = std::env::var_os("PATH").unwrap_or_default();
    if !std::env::split_paths(&path).any(|dir| dir.join("setpriv").is_file()) {
        return Command::new(program);
    }
    let mut command = Command::new("setpriv");
    command.args(["--pdeathsig", "TERM", "--"]).arg(program);
    command
}
