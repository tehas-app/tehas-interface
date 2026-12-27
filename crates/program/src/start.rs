//! The program from its start to its end: [`run`] hears the signals and holds
//! one life after another until it is stopped (the design's 4.1 and 4.2).

use std::io;
use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

use tokio::signal::unix::{SignalKind, signal};
use tokio::sync::watch;
use tokio::time::Instant;

use crate::{Error, Listener, UI_SOCK, exit_code, handed, run_with, sessions, stop_word};

/// The pause after a start that could not be made: the design's 4.2
/// gives the program that finds no socket no hello, no bind, and a
/// restart every 30 seconds.
const RETRY: Duration = Duration::from_secs(30);

/// The pause while industry is likely to be on its way: it answers on its socket
/// at the end of its own start, and the pages wait for that.
const SOON: Duration = Duration::from_millis(1500);

/// How long after the program's start the pause is [`SOON`].
const FIRST: Duration = Duration::from_secs(60);

/// The whole program, for a `main` that does nothing else: `main.rs` here, and
/// the one of industry's release, which builds the program from the tag it pins
/// (the design's 4.3). It takes no argument, reads no setting and no secret: the
/// compiled [`UI_SOCK`] is reached, and everything else comes from `hello`. The
/// people's listener comes from systemd, as
/// [`PEOPLE_SOCKET`](crate::PEOPLE_SOCKET); the program opens none by itself. It is
/// taken first of all, so `main` starts no thread before this, and it makes a
/// runtime of its own, so it is not called from within one.
///
/// It returns when it is stopped, by SIGTERM or SIGINT, with success, and with 78
/// for a broken install, which a restart cannot mend (the design's 2.6): another
/// release than industry's, or anything but that one listener handed over.
pub fn run() -> ExitCode {
    run_handed(Path::new(UI_SOCK))
}

/// [`run`] on the socket named, so that the tests hold it to a fake industry.
fn run_handed(socket: &Path) -> ExitCode {
    match handed::people() {
        Ok(listener) => run_on(socket, &Listener::Handed(listener)),
        Err(why) => {
            eprintln!("industry-interface: a broken install: {why}");
            ExitCode::from(78)
        }
    }
}

/// [`run_handed`] once it is known where the people's listener comes from. It is
/// the one listener of the whole run, every life of it.
#[tokio::main]
async fn run_on(socket: &Path, listener: &Listener) -> ExitCode {
    let stopping = match signals() {
        Ok(stopping) => stopping,
        Err(e) => {
            eprintln!("industry-interface: the signals to stop cannot be heard: {e}");
            return ExitCode::FAILURE;
        }
    };
    // The people's sessions are mounted from the first word (N6a, the
    // design's 3.1). People sign in through industry, over the same socket. No
    // setting and no secret ride in besides the socket path compiled in (the
    // design's 4.1, the E6 condition).
    let life = |stopping| {
        let mount = sessions::through_industry(socket);
        run_with(socket, listener, stop_word(stopping), mount)
    };
    let say = |line: &str| eprintln!("industry-interface: {line}");
    ExitCode::from(lives(socket, stopping, life, say).await)
}

/// The word of a stop. `Restart=always` asks for the ordinary stops to be clean:
/// SIGTERM to drain and leave, SIGINT as the terminal's stop (the design's 4.1).
/// Both are minded once this returns. One task hears both, and says the word
/// once; `run_with` takes its stop by value, so the word travels on a channel.
fn signals() -> io::Result<watch::Receiver<bool>> {
    let mut term = signal(SignalKind::terminate())?;
    let mut interrupt = signal(SignalKind::interrupt())?;
    let (word, stopping) = watch::channel(false);
    tokio::spawn(async move {
        tokio::select! {
            _ = term.recv() => (),
            _ = interrupt.recv() => (),
        }
        let _ = word.send(true);
    });
    Ok(stopping)
}

/// One `life` after another, until one ends well or `stopping` says so: the exit
/// code. systemd restarts the program, and so does this loop within one process:
/// an early boot where industry is still coming is tried again after a pause.
///
/// While the pause is short the log has a failure once, and again when its
/// reason is another one, so that it does not fill. After that it has each one.
async fn lives<L: Future<Output = Result<(), Error>>>(
    socket: &Path,
    stopping: watch::Receiver<bool>,
    mut life: impl FnMut(watch::Receiver<bool>) -> L,
    mut say: impl FnMut(&str),
) -> u8 {
    let start = Instant::now();
    let mut said = None;
    loop {
        let Err(error) = life(stopping.clone()).await else {
            return 0;
        };
        let code = exit_code(&error);
        let error = error.to_string();
        if code != 1 {
            // 78: a broken install. A restart would only say it
            // again, so the program stops and says so once.
            say(&error);
            return code;
        }
        let soon = start.elapsed() < FIRST;
        if soon && said.is_none() {
            say(&format!(
                "{error}; {} is asked again {} seconds after a try ended, \
                 and after the first minute {} seconds",
                socket.display(),
                SOON.as_secs_f64(),
                RETRY.as_secs()
            ));
        } else if !soon || said.as_ref() != Some(&error) {
            say(&error);
        }
        said = Some(error);
        tokio::select! {
            // The stop first: where the pause ends with it, nothing new starts.
            biased;
            () = stop_word(stopping.clone()) => return 0,
            () = tokio::time::sleep(if soon { SOON } else { RETRY }) => (),
        }
    }
}

#[cfg(test)]
mod tests;
