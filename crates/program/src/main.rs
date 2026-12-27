//! `industry-interface`: the program people meet, run under
//! `industry-interface.service` in the workshop container as the user
//! `interface` (the design's 4.1). All of it is [`tehas_interface_program::run`].

use std::process::ExitCode;

fn main() -> ExitCode {
    tehas_interface_program::run()
}
