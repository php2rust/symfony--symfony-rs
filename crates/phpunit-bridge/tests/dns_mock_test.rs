//! Upstream: symfony/phpunit-bridge Tests/DnsMockTest.php
//!
//! The mocked hosts are thread-local and each test runs on its own
//! thread, so `tearDown()` (`DnsMock::withMockedHosts([])`) has nothing to
//! undo and no lock is needed.

use php2rs_rustfony_phpunit_bridge::dns_mock::{
    DNS_A, DNS_ALL, DNS_ANY, DNS_PTR, DnsRecord, DnsValue, checkdnsrr, dns_get_record,
    gethostbyaddr, gethostbyname, gethostbynamel, getmxrr, with_mocked_hosts,
};

fn s(text: &str) -> DnsValue {
    DnsValue::from(text)
}

#[test]
fn testCheckdnsrr() {
    with_mocked_hosts([("example.com", vec![DnsRecord::from([("type", s("MX"))])])]);
    assert!(checkdnsrr("example.com", "MX"));

    with_mocked_hosts([("example.com", vec![DnsRecord::from([("type", s("A"))])])]);
    assert!(!checkdnsrr("example.com", "MX"));
    assert!(checkdnsrr("example.com", "a"));
    assert!(checkdnsrr("example.com", "any"));
    assert!(!checkdnsrr("foobar.com", "ANY"));
}

#[test]
fn testGetmxrr() {
    with_mocked_hosts([(
        "example.com",
        vec![DnsRecord::from([
            ("type", s("MX")),
            ("host", s("mx.example.com")),
            ("pri", DnsValue::Int(10)),
        ])],
    )]);

    let mut mxhosts = Vec::new();
    let mut weight = Vec::new();
    assert!(!getmxrr("foobar.com", &mut mxhosts, Some(&mut weight)));
    assert!(getmxrr("example.com", &mut mxhosts, Some(&mut weight)));
    assert_eq!(vec!["mx.example.com".to_owned()], mxhosts);
    assert_eq!(vec![10], weight);
}

#[test]
fn testGethostbyaddr() {
    with_mocked_hosts([(
        "example.com",
        vec![
            DnsRecord::from([("type", s("A")), ("ip", s("1.2.3.4"))]),
            DnsRecord::from([("type", s("AAAA")), ("ipv6", s("::12"))]),
        ],
    )]);

    assert_eq!(Some("::21".to_owned()), gethostbyaddr("::21"));
    assert_eq!(Some("example.com".to_owned()), gethostbyaddr("::12"));
    assert_eq!(Some("example.com".to_owned()), gethostbyaddr("1.2.3.4"));
}

#[test]
fn testGethostbyname() {
    with_mocked_hosts([(
        "example.com",
        vec![
            DnsRecord::from([("type", s("AAAA")), ("ipv6", s("::12"))]),
            DnsRecord::from([("type", s("A")), ("ip", s("1.2.3.4"))]),
        ],
    )]);

    assert_eq!("foobar.com", gethostbyname("foobar.com"));
    assert_eq!("1.2.3.4", gethostbyname("example.com"));
}

#[test]
fn testGethostbynamel() {
    with_mocked_hosts([(
        "example.com",
        vec![
            DnsRecord::from([("type", s("A")), ("ip", s("1.2.3.4"))]),
            DnsRecord::from([("type", s("A")), ("ip", s("2.3.4.5"))]),
        ],
    )]);

    assert_eq!(None, gethostbynamel("foobar.com"));
    assert_eq!(
        Some(vec!["1.2.3.4".to_owned(), "2.3.4.5".to_owned()]),
        gethostbynamel("example.com")
    );
}

#[test]
fn testDnsGetRecord() {
    with_mocked_hosts([(
        "example.com",
        vec![
            DnsRecord::from([("type", s("A")), ("ip", s("1.2.3.4"))]),
            DnsRecord::from([("type", s("PTR")), ("ip", s("2.3.4.5"))]),
        ],
    )]);

    let ptr = DnsRecord::from([
        ("host", s("example.com")),
        ("class", s("IN")),
        ("ttl", DnsValue::Int(1)),
        ("type", s("PTR")),
        ("ip", s("2.3.4.5")),
    ]);
    let records = vec![
        DnsRecord::from([
            ("host", s("example.com")),
            ("class", s("IN")),
            ("ttl", DnsValue::Int(1)),
            ("type", s("A")),
            ("ip", s("1.2.3.4")),
        ]),
        ptr.clone(),
    ];

    assert_eq!(
        None,
        dns_get_record("foobar.com", DNS_ANY, None, None, false)
    );
    assert_eq!(
        Some(records.clone()),
        dns_get_record("example.com", DNS_ANY, None, None, false)
    );
    assert_eq!(
        Some(records.clone()),
        dns_get_record("example.com", DNS_ALL, None, None, false)
    );
    assert_eq!(
        Some(records),
        dns_get_record("example.com", DNS_A | DNS_PTR, None, None, false)
    );
    assert_eq!(
        Some(vec![ptr]),
        dns_get_record("example.com", DNS_PTR, None, None, false)
    );
}
