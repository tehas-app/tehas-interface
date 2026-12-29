//! The pages' integration tests, one binary: each file here is a module.
//! A test file of its own would link a program of its own, with every
//! dependency in it again.

mod activity;
mod alerts;
mod ask_readers;
mod browser;
mod feature_record;
mod flags;
#[path = "../recorded/frozen.rs"]
mod frozen;
mod islands;
mod kit;
mod liveness;
mod markdown_shown;
mod node;
mod page_scripts;
mod pages;
mod pages_frozen;
mod press_again;
mod presses;
mod prototype_kit;
mod record;
mod routes;
mod served;
mod support;
mod test_pages;
mod ticket_parts;
mod usage;
mod workflows;
