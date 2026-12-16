//! `industry-interface`: the program people meet, run under
//! `industry-interface.service` in the workshop container as the user
//! `interface` (the design's 4.1). It takes no argument, reads no setting
//! and no secret: `run_with` reaches the compiled `ui.sock`, and everything
//! else comes from `hello`. systemd holds it up (`Restart=always`); a
//! version mismatch is the one thing a restart cannot mend, and the
//! program answers it by exiting 78 (the design's 2.6).

use std::process::ExitCode;
use std::time::Duration;

use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::watch;

use tehas_interface_program::{UI_SOCK, exit_code, run_with, sessions, stop_word};

/// The pause between starts that could not be made: the design's 4.2
/// gives the program that finds no socket no hello, no bind, and a
/// restart every 30 seconds.
const RETRY: Duration = Duration::from_secs(30);

#[tokio::main]
async fn main() -> ExitCode {
    // `Restart=always` asks for the ordinary stops to be clean: SIGTERM to
    // drain and leave, SIGINT as the terminal's stop (the design's 4.1).
    // One task minds both, and says the word once; `run_with` takes its
    // stop by value, so the word travels on a channel, not a borrow.
    let (word, mut stopping) = watch::channel(false);
    tokio::spawn(async move {
        let mut term = signal(SignalKind::terminate()).expect("cannot mind SIGTERM");
        let mut interrupt = signal(SignalKind::interrupt()).expect("cannot mind SIGINT");
        tokio::select! {
            _ = term.recv() => (),
            _ = interrupt.recv() => (),
        }
        let _ = word.send(true);
    });

    // systemd restarts the program, and so does this loop within one
    // process: an early boot where industry is still coming is retried
    // with the design's pause rather than a spin (the design's 4.2).
    // The people's sessions are mounted from the first word (N6a, the
    // design's 3.1): the sign-in family, the gate and the cookies answer
    // while the pages are still industry's. The provider of sign-in is
    // the refusing one until N6b brings the people's endpoints, so a
    // press of the button says there is no provider yet and nothing
    // else. No setting and no secret ride in besides the socket path
    // compiled in (the design's 4.1, the E6 condition).
    loop {
        match run_with(
            std::path::Path::new(UI_SOCK),
            stop_word(stopping.clone()),
            sessions::refusing(),
        )
        .await
        {
            Ok(()) => return ExitCode::SUCCESS,
            Err(error) => {
                let code = exit_code(&error);
                eprintln!("industry-interface: {error}");
                if code != 1 {
                    // 78: a broken install. A restart would only say it
                    // again, so the program stops and says so once.
                    return ExitCode::from(code);
                }
                // A stop that lands during the pause ends the life
                // normally, on the next round's first look.
                if *stopping.borrow_and_update() {
                    return ExitCode::SUCCESS;
                }
                tokio::time::sleep(RETRY).await;
            }
        }
    }
}
