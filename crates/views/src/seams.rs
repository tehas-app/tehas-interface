//! The two traits industry supplies.

use std::collections::BTreeSet;
use std::net::SocketAddr;

/// The registered annexes and their addresses.
pub trait Registry: Send + Sync {
    /// Every annex industry knows, by name, in the registry's order.
    fn known(&self) -> &[&str];

    /// The origin `annex` is registered at, `[annex.<name>] url`. None when
    /// nothing registers it.
    fn url(&self, annex: &str) -> Option<String>;

    /// The bridge's door, through which every annex's site is asked under
    /// its own `Host`. None when the workshop was told none: then nothing is
    /// asked, and each annex's entry says `no door`. A workshop with no access
    /// to ask with at all does not start the poll
    /// ([`Kept::keep`](crate::view_lists::Kept::keep)).
    fn door(&self) -> Option<SocketAddr>;

    /// The annexes whose view site is served: registered with a release and
    /// on for at least one factory when the workshop started. One that is
    /// off or removed is not among them.
    fn served(&self) -> BTreeSet<String>;

    /// The origin of `annex`'s view site beside the landing site. None while
    /// there is no landing site, that is with no sign-in set up. The frame of
    /// a view and the policy of its files name it, when it is a plain origin.
    fn view_site(&self, annex: &str) -> Option<String>;
}

/// The copies of the annexes' plugin files, each with its vouched set
/// beside it. Where they are is the supplier's.
///
/// What [`set`](Vouched::set) and [`file`](Vouched::file) give is checked
/// here, the file against its index and the index against the set. These
/// cannot be checked here and are the supplier's to hold:
///
/// - **the folder of the copies is root's itself**, and all in it: who runs
///   the sessions can neither write there nor rename anything aside. The
///   supplier looks at each part of the way and then reads, and that is safe
///   only where nobody can change the way in between;
/// - the set is the one the apply wrote **beside** the copy, root's and out
///   of reach of who runs the sessions, never the one inside the copy;
/// - **no link is followed**: not the folder of the copies, not the copy,
///   not a folder on the way nor the file. Each is looked at without
///   following it, a folder must be a folder and the file a regular file,
///   and anything else is None;
/// - no file larger than [`LARGEST`](crate::annex_view::LARGEST) is read
///   whole: it is None, also when it grows while it is read, and the log
///   says why;
/// - the pin is read when it is asked, not kept from the start, and is None
///   whenever it cannot be read.
///
/// The calls block, and are made in the async handler of the view site and
/// while a page is drawn, several for one answer, as in industry. So each is
/// a small read of the local disk: none waits for a network, another process
/// or a lock held over one.
pub trait Vouched: Send + Sync {
    /// The release tag the settings pin `annex` at now.
    fn pinned(&self, annex: &str) -> Option<String>;

    /// The names of what is in the `plugin` folder of `annex`'s copy, in any
    /// order and unchecked. Empty when there is none.
    fn plugins(&self, annex: &str) -> Vec<String>;

    /// The bytes of the set beside `annex`'s copy.
    fn set(&self, annex: &str) -> Option<Vec<u8>>;

    /// The bytes of the file of `annex`'s copy that `parts` name, each a
    /// folder of the one before and the last the file. No part is empty, `.`
    /// or `..`, or holds a `/`, a `\`, a `%` or a NUL.
    fn file(&self, annex: &str, parts: &[&str]) -> Option<Vec<u8>>;
}
