//! `industry-interface`: the program people meet, run under
//! `industry-interface.service` in the workshop container as the user
//! `interface` (the design's 4.1). It takes no argument, reads no setting
//! and no secret: `run` reaches the compiled `ui.sock`, and everything
//! else comes from `hello`. systemd holds it up (`Restart=always`); a
//! version mismatch is the one thing a restart cannot mend, and the
//! program answers it by exiting 78 (the design's 2.6).

use std::process::ExitCode;
use std::time::Duration;

use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::watch;

/// The stop of one attempt: the word from the signal task, or its end.
/// A signal that lands between attempts is held by the channel, so an
/// attempt that starts after it stops at once.
async fn wait_for_stop(mut stop: watch::Receiver<bool>) {
    while !(*stop.borrow()) {
        if stop.changed().await.is_err() {
            return;
        }
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    // `Restart=always` asks for the ordinary stops to be clean: SIGTERM to
    // drain and leave, SIGINT as the terminal's stop (the design's 4.1).
    // One task minds both, and says the word once; `run` takes its stop
    // by value, so the word travels on a channel, not a borrow.
    let (stop_word, stopping) = watch::channel(false);
    tokio::spawn(async move {
        let mut term = signal(SignalKind::terminate()).expect("cannot mind SIGTERM");
        let mut interrupt = signal(SignalKind::interrupt()).expect("cannot mind SIGINT");
        tokio::select! {
            _ = term.recv() => (),
            _ = interrupt.recv() => (),
        }
        let _ = stop_word.send(true);
    });

    // systemd restarts the program, so a socket that is not up yet, or an
    // early boot where industry is still coming, is retried with a pause
    // rather than a spin (the design's 4.1: the program that finds no
    // socket gets no hello, binds nothing and restarts).
    loop {
        match tehas_interface_program::run(wait_for_stop(stopping.clone())).await {
            Ok(()) => return ExitCode::SUCCESS,
            Err(error) => {
                let code = tehas_interface_program::exit_code(&error);
                eprintln!("industry-interface: {error}");
                if code != 0 && code != 1 {
                    // 78: a broken install. A restart would only say it
                    // again, so the program stops and says so once.
                    return ExitCode::from(code);
                }
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
        }
    }
}
