//! The client's integration tests, one binary: each file here is a
//! module. They all run over the fake industry (N2a's own crate), which
//! is the only industry these calls meet until the pair ships and N9 runs
//! them against the real server.

mod calls;
mod frozen;
mod laws;
mod nobody;
mod peer;
mod people;
mod places;
mod presses;
mod reads;
mod relay;
mod round_trip;

use std::time::Duration;

use tehas_interface_fake_industry::FakeIndustry;
use tehas_interface_inside::Inside;

/// The client of one fake, on its path.
pub(crate) fn caller(fake: &FakeIndustry) -> Inside {
    Inside::new(fake.path())
}

/// Waits until the fake has a call, ten seconds at the most.
pub(crate) async fn has_a_call(fake: &FakeIndustry) {
    let called = async {
        while fake.requests().is_empty() {
            tokio::time::sleep(Duration::from_millis(1)).await;
        }
    };
    let called = tokio::time::timeout(Duration::from_secs(10), called).await;
    called.expect("the fake was never called");
}
