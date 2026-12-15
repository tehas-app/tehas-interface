//! The routes' integration tests, one binary: each file here is a module.

mod door;
mod prefix;
mod props;
mod table;

use tehas_interface_routes::{Audience, Kind, Method, Part, Prefix, Registration};

fn part(name: &str) -> Part {
    Part::parse(name).expect("a part's name")
}

/// A registration for the signed in, no stream.
fn route(kind: Kind, name: &str, prefix: &str, methods: &[Method]) -> Registration {
    Registration {
        prefix: Prefix::parse(prefix).expect(prefix),
        part: part(name),
        kind,
        methods: methods.iter().copied().collect(),
        audience: Audience::SignedIn,
        stream: false,
    }
}
