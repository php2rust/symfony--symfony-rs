//! Port of Symfony\Component\WebLink\Tests\GenericLinkProviderTest.php.
//! PHPUnit's `assertContains()` compares objects by identity (`===`):
//! here, by `Arc::ptr_eq`.
//!
//! Upstream: symfony/web-link Tests/GenericLinkProviderTest.php

use std::sync::Arc;

use php2rs_rustfony_web_link::{GenericLinkProvider, Link};

fn link(href: &str, rel: &str) -> Arc<Link> {
    Arc::new(
        Link::default()
            .with_href(href)
            .with_rel(rel)
            .with_attribute("me", "you"),
    )
}

fn contains(links: &[Arc<Link>], link: &Arc<Link>) -> bool {
    links.iter().any(|l| Arc::ptr_eq(l, link))
}

#[test]
fn testCanAddLinksByMethod() {
    let link = link("http://www.google.com", "next");

    let provider = GenericLinkProvider::default().with_link(Arc::clone(&link));

    assert!(contains(&provider.get_links(), &link));
}

#[test]
fn testCanAddLinksByConstructor() {
    let link = link("http://www.google.com", "next");

    let provider = GenericLinkProvider::default().with_link(Arc::clone(&link));

    assert!(contains(&provider.get_links(), &link));
}

#[test]
fn testCanGetLinksByRel() {
    let link1 = link("http://www.google.com", "next");
    let link2 = link("http://www.php-fig.org/", "home");

    let provider = GenericLinkProvider::default()
        .with_link(Arc::clone(&link1))
        .with_link(Arc::clone(&link2));

    let home_links = provider.get_links_by_rel("home");
    assert!(contains(&home_links, &link2));
    assert!(!contains(&home_links, &link1));
}

#[test]
fn testCanRemoveLinks() {
    let link = link("http://www.google.com", "next");

    let provider = GenericLinkProvider::default()
        .with_link(Arc::clone(&link))
        .without_link(&link);

    assert!(!contains(&provider.get_links(), &link));
}
