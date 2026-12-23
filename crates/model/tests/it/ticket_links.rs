//! Where a ticket links. `TicketLinks::href` rests on two private copies,
//! industry's `settings::is_name` and `web::shell_ticket_path`: the names and
//! the address here are what industry's answer at the commit `sync.toml`
//! records, and the record names both files, so a change there is seen.

use std::collections::BTreeMap;

use tehas_interface_model::TicketLinks;

fn links(landing: Option<&str>, name: &str) -> TicketLinks {
    TicketLinks {
        landing: landing.map(str::to_owned),
        repos: BTreeMap::from([(name.to_owned(), "acme/web".to_owned())]),
    }
}

#[test]
fn a_ticket_links_to_its_page_in_the_shell() {
    for origin in [
        "https://industry.example.org",
        "https://industry.example.org/",
    ] {
        assert_eq!(
            links(Some(origin), "acme-web")
                .href("acme-web", 12)
                .as_deref(),
            Some("https://industry.example.org/f/acme-web/t/12")
        );
    }
}

#[test]
fn no_landing_site_or_no_repository_is_no_link() {
    assert_eq!(links(None, "acme-web").href("acme-web", 12), None);
    let known = links(Some("https://industry.example.org"), "acme-web");
    assert_eq!(known.href("acme-api", 12), None);
}

#[test]
fn only_a_name_that_can_be_a_dns_label_links() {
    let (longest, longer) = ("a".repeat(63), "a".repeat(64));
    for (name, is_name) in [
        ("a", true),
        ("9", true),
        ("acme-web-2", true),
        (longest.as_str(), true),
        ("", false),
        (longer.as_str(), false),
        ("Acme", false),
        ("acme_web", false),
        ("acme.web", false),
        ("acme/web", false),
        ("-acme", false),
        ("acme-", false),
        ("é", false),
    ] {
        let href = links(Some("https://industry.example.org"), name).href(name, 1);
        assert_eq!(href.is_some(), is_name, "{name:?}");
    }
}

#[test]
fn the_tickets_of_a_factory_have_one_address_that_a_number_ends() {
    let known = links(Some("https://industry.example.org/"), "acme-web");
    let base = known.base("acme-web").expect("an address");
    assert_eq!(base, "https://industry.example.org/f/acme-web/t/");
    assert_eq!(known.href("acme-web", 12), Some(format!("{base}12")));
    assert_eq!(known.base("acme-api"), None);
    assert_eq!(links(None, "acme-web").base("acme-web"), None);
}
