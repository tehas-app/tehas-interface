//! The client's integration tests, one binary: each file here is a
//! module. They all run over the fake industry (N2a's own crate), which
//! is the only industry these calls meet until the pair ships and N9 runs
//! them against the real server.

mod calls;
mod laws;
mod peer;
mod people;
mod presses;
mod reads;
mod round_trip;

use tehas_interface_fake_industry::FakeIndustry;
use tehas_interface_inside::Inside;

/// The client of one fake, on its path.
pub(crate) fn caller(fake: &FakeIndustry) -> Inside {
    Inside::new(fake.path())
}
