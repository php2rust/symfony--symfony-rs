//! Port of Symfony\Component\BrowserKit\Tests\CookieJarTest.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/browser-kit Tests/CookieJarTest.php

use php2rs_compatibility_tools::date::DateTimeImmutable;
use php2rs_compatibility_tools::value::{PhpArray, php_array};
use php2rs_rustfony_browser_kit::{Cookie, CookieJar, Expires, Response};

use crate::{assert_equals, assert_same, keys};

/// `new Cookie($name, $value, $expires, $path, $domain, $secure)`.
fn cookie(
    name: &str,
    value: &str,
    expires: Option<Expires>,
    path: &str,
    domain: &str,
    secure: bool,
) -> Cookie {
    Cookie::with(
        name,
        Some(value),
        expires,
        Some(path),
        domain,
        secure,
        true,
        false,
        None,
    )
    .unwrap()
}

fn updated(set_cookies: &[&str], uri: Option<&str>) -> CookieJar {
    let mut jar = CookieJar::new();
    jar.update_from_set_cookie(
        &set_cookies
            .iter()
            .map(|&s| s.to_owned())
            .collect::<Vec<_>>(),
        uri,
    );
    jar
}

#[test]
fn testSetGet() {
    let mut cookie_jar = CookieJar::new();
    let cookie = Cookie::new("foo", Some("bar"));
    cookie_jar.set(cookie.clone());
    assert_eq!(
        cookie_jar.get("foo", "/", None),
        Some(cookie),
        "->set() sets a cookie"
    );
    assert_eq!(
        cookie_jar.get("foobar", "/", None),
        None,
        "->get() returns null if the cookie does not exist"
    );
    cookie_jar.set(cookie_with_expires(
        "foo",
        "bar",
        php2rs_compatibility_tools::value::clock::time() - 86400,
    ));
    assert_eq!(
        cookie_jar.get("foo", "/", None),
        None,
        "->get() returns null if the cookie is expired"
    );
}

fn cookie_with_expires(name: &str, value: &str, expires: i64) -> Cookie {
    Cookie::with(
        name,
        Some(value),
        Some(expires.into()),
        None,
        "",
        false,
        true,
        false,
        None,
    )
    .unwrap()
}

#[test]
fn testExpire() {
    let mut cookie_jar = CookieJar::new();
    cookie_jar.set(Cookie::new("foo", Some("bar")));
    cookie_jar.expire("foo", Some("/"), None);
    assert_eq!(
        cookie_jar.get("foo", "/", None),
        None,
        "->get() returns null if the cookie is expired"
    );
}

#[test]
fn testAll() {
    let mut cookie_jar = CookieJar::new();
    let cookie1 = Cookie::new("foo", Some("bar"));
    let cookie2 = Cookie::new("bar", Some("foo"));
    cookie_jar.set(cookie1.clone());
    cookie_jar.set(cookie2.clone());
    assert_eq!(
        cookie_jar.all(),
        [cookie1, cookie2],
        "->all() returns all cookies in the jar"
    );
}

#[test]
fn testClear() {
    let mut cookie_jar = CookieJar::new();
    cookie_jar.set(Cookie::new("foo", Some("bar")));
    cookie_jar.set(Cookie::new("bar", Some("foo")));
    cookie_jar.clear();
    assert_eq!(
        cookie_jar.all(),
        Vec::<Cookie>::new(),
        "->clear() expires all cookies"
    );
}

#[test]
fn testUpdateFromResponse() {
    let response = Response::new("", 200, php_array!["Set-Cookie" => "foo=foo"]);
    let mut cookie_jar = CookieJar::new();
    cookie_jar.update_from_response(&response, None);
    assert_eq!(
        *cookie_jar.get("foo", "/", None).unwrap().get_value(),
        "foo",
        "->updateFromResponse() updates cookies from a Response objects"
    );
}

#[test]
fn testUpdateFromSetCookie() {
    let mut cookie_jar = CookieJar::new();
    cookie_jar.set(Cookie::new("bar", Some("bar")));
    cookie_jar.update_from_set_cookie(&["foo=foo".to_owned()], None);
    assert!(cookie_jar.get("foo", "/", None).is_some());
    assert!(cookie_jar.get("bar", "/", None).is_some());
    assert_eq!(
        *cookie_jar.get("foo", "/", None).unwrap().get_value(),
        "foo",
        "->updateFromSetCookie() updates cookies from a Set-Cookie header"
    );
    assert_eq!(
        *cookie_jar.get("bar", "/", None).unwrap().get_value(),
        "bar",
        "->updateFromSetCookie() keeps existing cookies"
    );
}

#[test]
fn testUpdateFromSetCookieWithMaxAge() {
    let mut cookie_jar = updated(&["foo=bar", "baz=qux"], Some("http://example.com/"));
    cookie_jar.update_from_set_cookie(
        &[
            "foo=bar; Max-Age=0".to_owned(),
            "baz=qux; Max-Age=60".to_owned(),
        ],
        Some("http://example.com/"),
    );
    assert_same(
        &php_array!["baz" => "qux"],
        &cookie_jar.all_values("http://example.com/"),
    );
    assert_eq!(cookie_jar.get("foo", "/", None), None);
}

#[test]
fn testUpdateFromSetCookieIgnoresAnEmptyDomainAttribute() {
    let mut cookie_jar = updated(&["foo=bar; Domain="], Some("http://example.com/"));
    assert_same(
        &php_array!["foo" => "bar"],
        &cookie_jar.all_values("http://example.com/"),
    );
    assert_same(
        &PhpArray::new(),
        &cookie_jar.all_values("http://other.example/"),
    );
    assert_eq!(
        cookie_jar.get("foo", "/", None).unwrap().get_domain(),
        "example.com"
    );
}

#[test]
fn testUpdateFromEmptySetCookie() {
    let mut cookie_jar = updated(&[""], None);
    assert_eq!(cookie_jar.all(), Vec::<Cookie>::new());
}

#[test]
fn testUpdateFromSetCookieWithMultipleCookies() {
    let timestamp = php2rs_compatibility_tools::value::clock::time() + 3600;
    let date = DateTimeImmutable::create_from_timestamp(timestamp)
        .unwrap()
        .format("D, d M Y H:i:s \\G\\M\\T");
    let set_cookie = format!(
        "foo=foo; expires={date}; domain=.symfony.com; path=/, bar=bar; domain=.blog.symfony.com, PHPSESSID=id; expires={date}"
    );

    let mut cookie_jar = updated(&[&set_cookie], None);

    let foo_cookie = cookie_jar.get("foo", "/", Some(".symfony.com")).unwrap();
    let bar_cookie = cookie_jar
        .get("bar", "/", Some(".blog.symfony.com"))
        .unwrap();
    let php_cookie = cookie_jar.get("PHPSESSID", "/", None).unwrap();

    assert_eq!(*foo_cookie.get_value(), "foo");
    assert_eq!(*bar_cookie.get_value(), "bar");
    assert_eq!(*php_cookie.get_value(), "id");
    assert_eq!(
        foo_cookie.get_expires_time(),
        Some(timestamp.to_string().as_str())
    );
    assert_eq!(bar_cookie.get_expires_time(), None);
    assert_eq!(
        php_cookie.get_expires_time(),
        Some(timestamp.to_string().as_str())
    );
}

#[test]
fn testAllValues() {
    for (uri, values) in [
        ("http://www.example.com", &["foo_nothing", "foo_domain"][..]),
        ("http://www.example.com/", &["foo_nothing", "foo_domain"]),
        ("http://foo.example.com/", &["foo_nothing", "foo_domain"]),
        ("http://foo.example1.com/", &["foo_nothing"]),
        (
            "https://foo.example.com/",
            &["foo_nothing", "foo_secure", "foo_domain"],
        ),
        (
            "http://www.example.com/foo/bar",
            &["foo_nothing", "foo_path", "foo_domain"],
        ),
        (
            "http://www4.example.com/",
            &["foo_nothing", "foo_domain", "foo_strict_domain"],
        ),
    ] {
        let mut cookie_jar = CookieJar::new();
        cookie_jar.set(Cookie::new("foo_nothing", Some("foo")));
        cookie_jar.set(cookie_with_expires(
            "foo_expired",
            "foo",
            php2rs_compatibility_tools::value::clock::time() - 86400,
        ));
        cookie_jar.set(cookie("foo_path", "foo", None, "/foo", "", false));
        cookie_jar.set(cookie(
            "foo_domain",
            "foo",
            None,
            "/",
            ".example.com",
            false,
        ));
        cookie_jar.set(cookie(
            "foo_strict_domain",
            "foo",
            None,
            "/",
            ".www4.example.com",
            false,
        ));
        cookie_jar.set(cookie("foo_secure", "foo", None, "/", "", true));
        assert_eq!(keys(&cookie_jar.all_values(uri)), values, "{uri}");
    }
}

#[test]
fn testEncodedValues() {
    let mut cookie_jar = CookieJar::new();
    cookie_jar.set(
        Cookie::with(
            "foo",
            Some("bar%3Dbaz"),
            None,
            Some("/"),
            "",
            false,
            true,
            true,
            None,
        )
        .unwrap(),
    );
    assert_equals(&php_array!["foo" => "bar=baz"], &cookie_jar.all_values("/"));
    assert_equals(
        &php_array!["foo" => "bar%3Dbaz"],
        &cookie_jar.all_raw_values("/"),
    );
}

#[test]
fn testCookieExpireWithSameNameButDifferentPaths() {
    let mut cookie_jar = CookieJar::new();
    cookie_jar.set(cookie("foo", "bar1", None, "/foo", "", false));
    cookie_jar.set(cookie("foo", "bar2", None, "/bar", "", false));
    cookie_jar.expire("foo", Some("/foo"), None);
    assert_eq!(
        cookie_jar.get("foo", "/", None),
        None,
        "->get() returns null if the cookie is expired"
    );
    assert_eq!(
        keys(&cookie_jar.all_values("http://example.com/")),
        Vec::<String>::new()
    );
    assert_equals(
        &PhpArray::new(),
        &cookie_jar.all_values("http://example.com/foo"),
    );
    assert_equals(
        &php_array!["foo" => "bar2"],
        &cookie_jar.all_values("http://example.com/bar"),
    );
}

#[test]
fn testCookieExpireWithNullPaths() {
    let mut cookie_jar = CookieJar::new();
    cookie_jar.set(cookie("foo", "bar1", None, "/", "", false));
    cookie_jar.expire("foo", None, None);
    assert_eq!(
        cookie_jar.get("foo", "/", None),
        None,
        "->get() returns null if the cookie is expired"
    );
    assert_eq!(
        keys(&cookie_jar.all_values("http://example.com/")),
        Vec::<String>::new()
    );
}

#[test]
fn testCookieExpireWithDomain() {
    let mut cookie_jar = CookieJar::new();
    cookie_jar.set(cookie(
        "foo",
        "bar1",
        None,
        "/foo",
        "http://example2.com/",
        false,
    ));
    cookie_jar.expire("foo", Some("/foo"), Some("http://example2.com/"));
    assert_eq!(
        cookie_jar.get("foo", "/", None),
        None,
        "->get() returns null if the cookie is expired"
    );
    assert_eq!(
        keys(&cookie_jar.all_values("http://example2.com/")),
        Vec::<String>::new()
    );
}

#[test]
fn testCookieWithSameNameButDifferentPaths() {
    let mut cookie_jar = CookieJar::new();
    cookie_jar.set(cookie("foo", "bar1", None, "/foo", "", false));
    cookie_jar.set(cookie("foo", "bar2", None, "/bar", "", false));
    assert_eq!(
        keys(&cookie_jar.all_values("http://example.com/")),
        Vec::<String>::new()
    );
    assert_equals(
        &php_array!["foo" => "bar1"],
        &cookie_jar.all_values("http://example.com/foo"),
    );
    assert_equals(
        &php_array!["foo" => "bar2"],
        &cookie_jar.all_values("http://example.com/bar"),
    );
}

#[test]
fn testCookieWithSameNameButDifferentDomains() {
    let mut cookie_jar = CookieJar::new();
    cookie_jar.set(cookie("foo", "bar1", None, "/", "foo.example.com", false));
    cookie_jar.set(cookie("foo", "bar2", None, "/", "bar.example.com", false));
    assert_eq!(
        keys(&cookie_jar.all_values("http://example.com/")),
        Vec::<String>::new()
    );
    assert_equals(
        &php_array!["foo" => "bar1"],
        &cookie_jar.all_values("http://foo.example.com/"),
    );
    assert_equals(
        &php_array!["foo" => "bar2"],
        &cookie_jar.all_values("http://bar.example.com/"),
    );
}

#[test]
fn testCookieGetPrefersTheMostSpecificDomain() {
    let parent = cookie("foo", "bar1", None, "/", "example.com", false);
    let child = cookie("foo", "bar2", None, "/", "admin.example.com", false);

    let mut cookie_jar = CookieJar::new();
    cookie_jar.set(parent.clone());
    cookie_jar.set(child.clone());
    assert_eq!(
        cookie_jar.get("foo", "/", Some("admin.example.com")),
        Some(child.clone())
    );
    assert_eq!(
        cookie_jar.get("foo", "/", Some("www.example.com")),
        Some(parent.clone())
    );

    let mut cookie_jar = CookieJar::new();
    cookie_jar.set(child.clone());
    cookie_jar.set(parent.clone());
    assert_eq!(
        cookie_jar.get("foo", "/", Some("admin.example.com")),
        Some(child)
    );
    assert_eq!(
        cookie_jar.get("foo", "/", Some("www.example.com")),
        Some(parent)
    );
}

#[test]
fn testCookieGetPrefersTheLongestPath() {
    let mut cookie_jar = CookieJar::new();
    let root = cookie("foo", "bar1", None, "/", "", false);
    let admin = cookie("foo", "bar2", None, "/admin", "", false);
    cookie_jar.set(root.clone());
    cookie_jar.set(admin.clone());
    assert_eq!(cookie_jar.get("foo", "/admin", None), Some(admin));
    assert_eq!(cookie_jar.get("foo", "/", None), Some(root));
}

#[test]
fn testAllValuesPrefersTheMostSpecificCookie() {
    let mut cookie_jar = CookieJar::new();
    cookie_jar.set(cookie("foo", "bar2", None, "/", "admin.example.com", false));
    cookie_jar.set(cookie("foo", "bar1", None, "/", "example.com", false));
    assert_equals(
        &php_array!["foo" => "bar2"],
        &cookie_jar.all_values("http://admin.example.com/"),
    );
    assert_equals(
        &php_array!["foo" => "bar1"],
        &cookie_jar.all_values("http://www.example.com/"),
    );

    let mut cookie_jar = CookieJar::new();
    cookie_jar.set(cookie("foo", "bar2", None, "/admin", "", false));
    cookie_jar.set(cookie("foo", "bar1", None, "/", "", false));
    assert_equals(
        &php_array!["foo" => "bar2"],
        &cookie_jar.all_values("http://example.com/admin"),
    );
    assert_equals(
        &php_array!["foo" => "bar1"],
        &cookie_jar.all_values("http://example.com/"),
    );
}

#[test]
fn testCookieGetWithSubdomain() {
    let mut cookie_jar = CookieJar::new();
    let cookie1 = cookie("foo", "bar", None, "/", ".example.com", false);
    let cookie2 = cookie("foo1", "bar", None, "/", "test.example.com", false);
    cookie_jar.set(cookie1.clone());
    cookie_jar.set(cookie2.clone());
    assert_eq!(
        cookie_jar.get("foo", "/", Some("foo.example.com")),
        Some(cookie1.clone())
    );
    assert_eq!(
        cookie_jar.get("foo", "/", Some("example.com")),
        Some(cookie1)
    );
    assert_eq!(
        cookie_jar.get("foo1", "/", Some("test.example.com")),
        Some(cookie2)
    );
}

#[test]
fn testCookieGetWithWrongSubdomain() {
    let mut cookie_jar = CookieJar::new();
    cookie_jar.set(cookie("foo1", "bar", None, "/", "test.example.com", false));
    assert_eq!(cookie_jar.get("foo1", "/", Some("foo.example.com")), None);
}

#[test]
fn testCookieGetWithSubdirectory() {
    let mut cookie_jar = CookieJar::new();
    let cookie1 = cookie("foo", "bar", None, "/test", ".example.com", false);
    let cookie2 = cookie("foo1", "bar1", None, "/", ".example.com", false);
    cookie_jar.set(cookie1.clone());
    cookie_jar.set(cookie2.clone());
    assert_eq!(cookie_jar.get("foo", "/", Some(".example.com")), None);
    assert_eq!(cookie_jar.get("foo", "/bar", Some(".example.com")), None);
    assert_eq!(
        cookie_jar.get("foo", "/test", Some("example.com")),
        Some(cookie1)
    );
    assert_eq!(
        cookie_jar.get("foo1", "/", Some("example.com")),
        Some(cookie2.clone())
    );
    assert_eq!(
        cookie_jar.get("foo1", "/bar", Some("example.com")),
        Some(cookie2.clone())
    );
    assert_eq!(cookie_jar.get("foo1", "/bar", None), Some(cookie2));
}

#[test]
fn testCookieWithWildcardDomain() {
    let mut cookie_jar = CookieJar::new();
    cookie_jar.set(cookie("foo", "bar", None, "/", ".example.com", false));
    assert_equals(
        &php_array!["foo" => "bar"],
        &cookie_jar.all_values("http://www.example.com"),
    );
    assert_same(
        &PhpArray::new(),
        &cookie_jar.all_values("http://wwwexample.com"),
    );
}

#[test]
fn testCookiePathMatchesAtSegmentBoundaries() {
    let mut cookie_jar = updated(
        &["foo=bar; Path=/foo", "baz=qux; Path=/baz/"],
        Some("http://example.com/"),
    );
    assert_same(
        &php_array!["foo" => "bar"],
        &cookie_jar.all_values("http://example.com/foo"),
    );
    assert_same(
        &php_array!["foo" => "bar"],
        &cookie_jar.all_values("http://example.com/foo/bar"),
    );
    assert_same(
        &PhpArray::new(),
        &cookie_jar.all_values("http://example.com/foobar"),
    );
    assert_same(
        &php_array!["baz" => "qux"],
        &cookie_jar.all_values("http://example.com/baz/qux"),
    );
    assert_same(
        &PhpArray::new(),
        &cookie_jar.all_values("http://example.com/baz"),
    );
    assert_eq!(
        *cookie_jar.get("foo", "/foo/bar", None).unwrap().get_value(),
        "bar"
    );
    assert_eq!(cookie_jar.get("foo", "/foobar", None), None);
}

/// `new Cookie('sid', $value, null, '/', $domain)`.
fn sid(value: &str, domain: &str) -> Cookie {
    cookie("sid", value, None, "/", domain, false)
}

fn sid_value(jar: &mut CookieJar, domain: &str) -> String {
    let cookie = jar.get("sid", "/", Some(domain)).unwrap();
    String::from_utf8_lossy(cookie.get_value().as_bytes()).into_owned()
}

#[test]
fn testCookiesMatchEquivalentIpv6Hosts() {
    for (first_host, second_host) in [
        ("[0:0:0:0:0:0:0:1]", "[::1]"),
        ("[2001:0DB8:0:0:0:0:0:1]", "[2001:db8::1]"),
        ("[0:0:0:0:0:ffff:c000:280]", "[::ffff:192.0.2.128]"),
    ] {
        let first = format!("https://{first_host}/");
        let second = format!("https://{second_host}/");
        let mut cookie_jar = updated(&["sid=old"], Some(&first));

        assert_same(&php_array!["sid" => "old"], &cookie_jar.all_values(&second));
        assert_eq!(sid_value(&mut cookie_jar, second_host), "old");

        cookie_jar.update_from_set_cookie(&["sid=new".to_owned()], Some(&second));
        assert_eq!(cookie_jar.all().len(), 1);
        assert_same(&php_array!["sid" => "new"], &cookie_jar.all_values(&first));

        cookie_jar.expire("sid", Some("/"), Some(first_host));
        assert_eq!(cookie_jar.all(), []);
    }
}

#[test]
fn testCookiesWithLeadingDotIpv6Domains() {
    for prefix in [".", ".."] {
        let long = format!("{prefix}[0:0:0:0:0:0:0:1]");
        let mut cookie_jar = CookieJar::new();
        let cookie = sid("old", &long);
        cookie_jar.set(cookie.clone());

        assert_eq!(
            cookie_jar.get("sid", "/", Some("[0:0:0:0:0:0:0:1]")),
            Some(cookie.clone())
        );
        for uri in ["https://[0:0:0:0:0:0:0:1]/", "https://[::1]/"] {
            assert_same(&php_array!["sid" => "old"], &cookie_jar.all_values(uri));
        }
        assert_eq!(cookie.get_domain(), long);

        cookie_jar.set(sid("new", &format!("{prefix}[::1]")));
        assert_eq!(cookie_jar.all().len(), 1);
        assert_eq!(sid_value(&mut cookie_jar, "[::1]"), "new");

        cookie_jar.expire("sid", Some("/"), Some(&long));
        assert_eq!(cookie_jar.all(), []);
    }
}

#[test]
fn testCookieIpv6DomainPrefixesStaySeparate() {
    let mut cookie_jar = CookieJar::new();
    for prefix in ["", ".", ".."] {
        cookie_jar.set(sid("value", &format!("{prefix}[0:0:0:0:0:0:0:1]")));
    }

    assert_eq!(cookie_jar.all().len(), 3);

    cookie_jar.expire("sid", Some("/"), Some("[::1]"));
    assert_eq!(cookie_jar.all().len(), 2);

    cookie_jar.expire("sid", Some("/"), Some(".[::1]"));
    assert_eq!(cookie_jar.all().len(), 1);
    assert_eq!(cookie_jar.all()[0].get_domain(), "..[0:0:0:0:0:0:0:1]");
}

#[test]
fn testManuallySetCookiesMatchEquivalentIpv6Domains() {
    let mut cookie_jar = CookieJar::new();
    let cookie = sid("old", "0:0:0:0:0:0:0:1");
    cookie_jar.set(cookie.clone());

    assert_eq!(
        cookie_jar.get("sid", "/", Some("::1")),
        Some(cookie.clone())
    );
    assert_eq!(cookie.get_domain(), "0:0:0:0:0:0:0:1");

    cookie_jar.set(sid("new", "::1"));
    assert_eq!(cookie_jar.all().len(), 1);
    assert_eq!(sid_value(&mut cookie_jar, "0:0:0:0:0:0:0:1"), "new");

    cookie_jar.expire("sid", Some("/"), Some("0:0:0:0:0:0:0:1"));
    assert_eq!(cookie_jar.all(), []);
}

#[test]
fn testCookieIpv6DomainsStaySeparate() {
    let mut cookie_jar = CookieJar::new();
    for (value, domain) in [
        ("bare", "::1"),
        ("bracketed", "[::1]"),
        ("other", "[::2]"),
        ("invalid", "[invalid:address]"),
    ] {
        cookie_jar.set(sid(value, domain));
    }

    assert_eq!(cookie_jar.all().len(), 4);
    assert_eq!(sid_value(&mut cookie_jar, "::1"), "bare");
    assert_same(
        &php_array!["sid" => "bracketed"],
        &cookie_jar.all_values("https://[::1]/"),
    );
    assert_same(
        &php_array!["sid" => "other"],
        &cookie_jar.all_values("https://[::2]/"),
    );
    assert_eq!(sid_value(&mut cookie_jar, "[invalid:address]"), "invalid");
}

#[test]
fn testUpdateFromSetCookieDeletesCookiesAtTheUnixEpoch() {
    let mut cookie_jar = updated(&["foo=bar"], Some("https://example.com/"));
    cookie_jar.update_from_set_cookie(
        &["foo=bar; Expires=Thu, 01 Jan 1970 00:00:00 GMT".to_owned()],
        Some("https://example.com/"),
    );

    assert_eq!(cookie_jar.get("foo", "/", None), None);
    assert_same(
        &PhpArray::new(),
        &cookie_jar.all_values("https://example.com/"),
    );
}

#[test]
fn testDomainAttributeIsCaseInsensitive() {
    let mut cookie_jar = updated(
        &["foo=bar; Domain=Example.COM"],
        Some("http://example.com/"),
    );

    for uri in ["http://example.com/", "http://WWW.Example.com/"] {
        assert_same(&php_array!["foo" => "bar"], &cookie_jar.all_values(uri));
    }
    let cookie = cookie_jar.get("foo", "/", Some("EXAMPLE.com")).unwrap();
    assert_eq!(*cookie.get_value(), "bar");

    cookie_jar.expire("foo", Some("/"), Some("example.COM"));
    assert_eq!(cookie_jar.all(), []);
}

#[test]
fn testDomainFromTheUriIsCaseInsensitive() {
    let mut cookie_jar = updated(&["foo=bar"], Some("http://EXAMPLE.com/"));

    for uri in ["http://example.com/", "http://Example.Com/"] {
        assert_same(&php_array!["foo" => "bar"], &cookie_jar.all_values(uri));
    }
    let cookie = cookie_jar.get("foo", "/", Some("example.com")).unwrap();
    assert_eq!(*cookie.get_value(), "bar");
}

#[test]
fn testCookiesWithDifferentlyCasedDomainsOverwriteEachOther() {
    let mut cookie_jar = CookieJar::new();
    cookie_jar.set(cookie("foo", "first", None, "/", "Example.com", false));
    cookie_jar.set(cookie("foo", "second", None, "/", "example.COM", false));

    assert_eq!(cookie_jar.all().len(), 1);
    assert_same(
        &php_array!["foo" => "second"],
        &cookie_jar.all_values("http://example.com/"),
    );
}

#[test]
fn testCookieStringKeepsTheHostOfHostOnlyCookies() {
    let cookie = Cookie::from_string("sid=value; Path=/", Some("https://example.com/")).unwrap();
    let mut jar = CookieJar::new();
    jar.set(Cookie::from_string(&cookie.to_string(), None).unwrap());

    assert_same(
        &php_array! {"sid" => "value"},
        &jar.all_values("https://example.com/"),
    );
    assert_same(&PhpArray::new(), &jar.all_values("https://example.org/"));
}

#[test]
fn testCookiesWithEquivalentIpv6DomainAttributes() {
    for (origin, domain) in [
        ("[0:0:0:0:0:0:0:1]", "[::1]"),
        ("[::1]", "[0:0:0:0:0:0:0:1]"),
    ] {
        let uri = format!("https://{origin}/");
        let mut jar = updated(&[&format!("sid=value; Domain={domain}")], Some(&uri));

        assert_same(&php_array! {"sid" => "value"}, &jar.all_values(&uri));
    }
}

/// `updateFromSetCookie($setCookies, $uri)` on `jar`.
fn update(jar: &mut CookieJar, set_cookies: &[&str], uri: &str) {
    let set_cookies: Vec<String> = set_cookies.iter().map(ToString::to_string).collect();
    jar.update_from_set_cookie(&set_cookies, Some(uri));
}

fn names(jar: &mut CookieJar) -> Vec<String> {
    jar.all()
        .iter()
        .map(|cookie| cookie.get_name().to_owned())
        .collect()
}

#[test]
fn testUpdateFromSetCookieIgnoresCookiesForAnotherDomain() {
    let mut jar = CookieJar::new();
    update(
        &mut jar,
        &[
            "foreign=value; Domain=bank.example",
            "sibling=value; Domain=other.example.com",
            "suffix=value; Domain=ample.com",
            "parent=value; Domain=.Example.com",
            "self=value; Domain=www.example.com",
        ],
        "http://www.example.com/",
    );
    update(
        &mut jar,
        &["ip=value; Domain=127.0.0.1", "ipsuffix=value; Domain=0.0.1"],
        "http://127.0.0.1/",
    );
    update(
        &mut jar,
        &["mappedsuffix=value; Domain=0.1]"],
        "http://[::ffff:127.0.0.1]/",
    );

    assert_eq!(vec!["parent", "self", "ip"], names(&mut jar));
    assert_same(&PhpArray::new(), &jar.all_values("http://bank.example/"));
}

#[test]
fn testUpdateFromSetCookieIgnoresCookiesForTopLevelDomain() {
    let mut jar = CookieJar::new();
    update(
        &mut jar,
        &[
            "tld=value; Domain=com",
            "dotted=value; Domain=.COM",
            "site=value; Domain=evil.com",
        ],
        "https://evil.com/",
    );
    update(
        &mut jar,
        &["rooted=value; Domain=com.", "root=value; Domain=."],
        "https://evil.com./",
    );
    update(
        &mut jar,
        &["parent=value; Domain=localhost"],
        "http://app.localhost/",
    );
    update(
        &mut jar,
        &["self=value; Domain=localhost"],
        "http://localhost/",
    );

    assert_eq!(vec!["site", "self"], names(&mut jar));
    assert_same(&PhpArray::new(), &jar.all_values("https://bank.com/"));
    assert_same(&PhpArray::new(), &jar.all_values("https://bank.com./"));
    assert!(
        jar.get("self", "/", Some("localhost"))
            .unwrap()
            .is_host_only()
    );
    assert_same(
        &php_array! {"self" => "value"},
        &jar.all_values("http://localhost/"),
    );
    assert_same(&PhpArray::new(), &jar.all_values("http://app.localhost/"));
}

#[test]
fn testHostOnlyCookiesAreNotSentToSubdomains() {
    let mut jar = CookieJar::new();
    update(
        &mut jar,
        &["host=value", "domain=value; Domain=example.com"],
        "http://example.com/",
    );

    assert_same(
        &php_array! {"host" => "value", "domain" => "value"},
        &jar.all_values("http://example.com/"),
    );
    assert_same(
        &php_array! {"domain" => "value"},
        &jar.all_values("http://sub.example.com/"),
    );
    assert_eq!(
        b"value",
        jar.get("host", "/", Some("example.com"))
            .unwrap()
            .get_value()
            .as_bytes()
    );
    assert!(jar.get("host", "/", Some("sub.example.com")).is_none());
}
