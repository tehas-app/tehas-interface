//! The people's listener as systemd hands it over (the design's 4.1): which
//! descriptor it is, by the names of `sd_listen_fds_with_names(3)`.
//!
//! systemd says it in the environment of the process it starts, and to that
//! process alone: `LISTEN_PID` is its pid, `LISTEN_FDS` how many descriptors
//! follow the standard three, and `LISTEN_FDNAMES` their names.

use std::io;
use std::net::{SocketAddr, TcpListener};

use listenfd::ListenFd;
use socket2::SockRef;

use crate::Error;

/// The descriptor's name: `FileDescriptorName=` of the socket's unit.
pub const PEOPLE_SOCKET: &str = "people";

/// Where the people's listener of a program comes from.
#[derive(Debug)]
pub enum Listener {
    /// It was handed over, listening. The program holds it for its whole life,
    /// and serves nothing where `hello` names another address.
    Handed(TcpListener),
    /// Each life binds the address `hello` names. The tests of the program take
    /// this one; [`run`](crate::run) has no way to it.
    BindsItself,
}

impl Listener {
    /// The listener of one life, at the address `hello` names.
    pub(crate) async fn at(&self, listen: &str) -> Result<tokio::net::TcpListener, Error> {
        match self {
            Listener::BindsItself => tokio::net::TcpListener::bind(listen).await,
            Listener::Handed(handed) => {
                let own = handed.local_addr().map_err(Error::Bind)?;
                // By address and port: the rest of an IPv6 one is not in `hello`.
                let named = listen.parse::<SocketAddr>();
                let same = |to: SocketAddr| (to.ip(), to.port()) == (own.ip(), own.port());
                if !named.is_ok_and(same) {
                    let (handed, named) = (own.to_string(), listen.to_owned());
                    return Err(Error::Address { handed, named });
                }
                copy(handed)
            }
        }
        .map_err(Error::Bind)
    }
}

/// Another descriptor of the same socket, so that the end of a life closes this
/// one alone.
fn copy(handed: &TcpListener) -> io::Result<tokio::net::TcpListener> {
    tokio::net::TcpListener::from_std(handed.try_clone()?)
}

/// The names of the descriptors handed to process `pid`, in their order, as
/// the environment `var` says. Words that do not agree are refused rather
/// than guessed at.
fn names(pid: u32, var: impl Fn(&str) -> Option<String>) -> Result<Vec<String>, String> {
    let (Some(of), Some(count)) = (var("LISTEN_PID"), var("LISTEN_FDS")) else {
        return Ok(Vec::new());
    };
    let of: u32 = of
        .parse()
        .map_err(|_| format!("LISTEN_PID {of:?} is no process"))?;
    if of != pid {
        return Ok(Vec::new());
    }
    let count: u16 = count
        .parse()
        .map_err(|_| format!("LISTEN_FDS {count:?} is no count"))?;
    let count = usize::from(count);
    let names: Vec<String> = match var("LISTEN_FDNAMES") {
        Some(names) if count > 0 => names.split(':').map(str::to_owned).collect(),
        // What systemd calls one with no name.
        _ => vec!["unknown".to_owned(); count],
    };
    if names.len() != count {
        return Err(format!(
            "LISTEN_FDNAMES names {} descriptors and LISTEN_FDS counts {count}",
            names.len()
        ));
    }
    Ok(names)
}

/// The one listener named [`PEOPLE_SOCKET`] that systemd handed this process,
/// closed on an exec and ready for the runtime. Err: there is none, or something
/// else was handed over, and the program must not start.
///
/// Called first of all, while the process has one thread: `LISTEN_PID` and
/// `LISTEN_FDS` leave the environment here, so nothing this process starts takes
/// itself for the one they were meant for.
pub(crate) fn people() -> Result<TcpListener, String> {
    let names = names(std::process::id(), |k| std::env::var(k).ok())?;
    if names.is_empty() {
        return Err(format!(
            "systemd handed over no socket called {PEOPLE_SOCKET:?}, and this program \
             does not open the people's address by itself"
        ));
    }
    if names != [PEOPLE_SOCKET] {
        return Err(format!(
            "systemd handed over {names:?}, and this program takes one socket called \
             {PEOPLE_SOCKET:?} alone"
        ));
    }
    let why = |e: io::Error| format!("the socket {PEOPLE_SOCKET:?}: {e}");
    let handed = ListenFd::from_env().take_tcp_listener(0).map_err(why)?;
    let handed = handed.ok_or("the descriptor handed over cannot be read")?;
    if !SockRef::from(&handed).is_listener().map_err(why)? {
        return Err(format!("the socket {PEOPLE_SOCKET:?} does not listen"));
    }
    handed.set_nonblocking(true).map_err(why)?;
    Ok(handed)
}

#[cfg(test)]
mod tests;
