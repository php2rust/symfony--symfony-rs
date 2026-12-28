//! Port of Symfony\Component\BrowserKit\Tests\CookieTest.php
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/browser-kit Tests/CookieTest.php

use php2rs_rustfony_browser_kit::{Cookie, Error, Expires};

/// `strtotime($date)` for a date with its zone.
fn strtotime(date: &str) -> i64 {
    php2rs_compatibility_tools::value::dateparse::strtotime(
        date.as_bytes(),
        php2rs_compatibility_tools::value::clock::time(),
    )
    .unwrap()
    .unwrap()
}

/// `new Cookie(...)` with all the arguments.
#[expect(clippy::too_many_arguments, reason = "upstream's constructor")]
#[expect(clippy::fn_params_excessive_bools, reason = "upstream's flags")]
fn cookie(
    name: &str,
    value: Option<&str>,
    expires: Option<Expires>,
    path: Option<&str>,
    domain: &str,
    secure: bool,
    httponly: bool,
    encoded: bool,
    samesite: Option<&str>,
) -> Cookie {
    Cookie::with(
        name, value, expires, path, domain, secure, httponly, encoded, samesite,
    )
    .unwrap()
}

fn from(cookie: &str) -> Cookie {
    Cookie::from_string(cookie, None).unwrap()
}

#[test]
fn testToString() {
    let may = Some(Expires::Int(strtotime("Fri, 20-May-2011 15:25:52 GMT")));
    let c = cookie(
        "foo",
        Some("bar"),
        may.clone(),
        Some("/"),
        ".myfoodomain.com",
        true,
        true,
        false,
        None,
    );
    assert_eq!(
        c.to_string(),
        "foo=bar; expires=Fri, 20 May 2011 15:25:52 GMT; domain=.myfoodomain.com; path=/; secure; httponly",
        "->__toString() returns string representation of the cookie"
    );

    let c = cookie(
        "foo",
        Some("bar with white spaces"),
        may,
        Some("/"),
        ".myfoodomain.com",
        true,
        true,
        false,
        None,
    );
    assert_eq!(
        c.to_string(),
        "foo=bar%20with%20white%20spaces; expires=Fri, 20 May 2011 15:25:52 GMT; domain=.myfoodomain.com; path=/; secure; httponly",
        "->__toString() encodes the value of the cookie according to RFC 3986 (white space = %20)"
    );

    let c = cookie(
        "foo",
        None,
        Some(1.into()),
        Some("/admin/"),
        ".myfoodomain.com",
        false,
        true,
        false,
        None,
    );
    assert_eq!(
        c.to_string(),
        "foo=; expires=Thu, 01 Jan 1970 00:00:01 GMT; domain=.myfoodomain.com; path=/admin/; httponly",
        "->__toString() returns string representation of a cleared cookie if value is NULL"
    );

    let c = cookie(
        "foo",
        Some("bar"),
        Some(0.into()),
        Some("/"),
        "",
        false,
        true,
        false,
        None,
    );
    assert_eq!(
        c.to_string(),
        "foo=bar; expires=Thu, 01 Jan 1970 00:00:00 GMT; path=/; httponly"
    );

    let c = cookie(
        "foo",
        Some("bar"),
        Some(2.into()),
        Some("/"),
        "",
        true,
        true,
        false,
        Some("lax"),
    );
    assert_eq!(
        c.to_string(),
        "foo=bar; expires=Thu, 01 Jan 1970 00:00:02 GMT; path=/; secure; httponly; samesite=lax"
    );
}

#[test]
fn testToFromString() {
    for (cookie, url) in [
        ("foo=bar; path=/", None),
        ("foo=bar; path=/foo", None),
        ("foo=\"Test\"; path=/", None),
        ("foo=bar; domain=example.com; path=/", None),
        (
            "foo=bar; domain=example.com; path=/; secure",
            Some("https://example.com/"),
        ),
        ("foo=bar; path=/; httponly", None),
        (
            "foo=bar; domain=example.com; path=/foo; secure; httponly",
            Some("https://example.com/"),
        ),
        ("foo=bar=baz; path=/", None),
        ("foo=bar%3Dbaz; path=/", None),
    ] {
        assert_eq!(
            Cookie::from_string(cookie, url).unwrap().to_string(),
            cookie
        );
    }
}

#[test]
fn testFromStringIgnoreSecureFlag() {
    assert!(!from("foo=bar; secure").is_secure());
    assert!(
        !Cookie::from_string("foo=bar; secure", Some("http://example.com/"))
            .unwrap()
            .is_secure()
    );
}

#[test]
fn testFromStringAcceptsSeveralExpiresDateFormats() {
    for cookie in [
        "foo=bar; expires=Fri, 31-Jul-2020 08:49:37 GMT",
        "foo=bar; expires=Fri, 31 Jul 2020 08:49:37 GMT",
        "foo=bar; expires=Fri, 31-07-2020 08:49:37 GMT",
        "foo=bar; expires=Fri, 31-07-20 08:49:37 GMT",
        "foo=bar; expires=Friday, 31-Jul-20 08:49:37 GMT",
        "foo=bar; expires=Fri Jul 31 08:49:37 2020",
        "foo=bar; expires='Fri Jul 31 08:49:37 2020'",
        "foo=bar; expires=Friday July 31st 2020, 08:49:37 GMT",
    ] {
        assert_eq!(
            from(cookie).get_expires_time(),
            Some("1596185377"),
            "{cookie}"
        );
    }
}

#[test]
fn testFromStringWithCapitalization() {
    assert_eq!(from("Foo=Bar").to_string(), "Foo=Bar; path=/");
    assert_eq!(
        from("foo=bar; Expires=Fri, 31 Dec 2010 23:59:59 GMT").to_string(),
        "foo=bar; expires=Fri, 31 Dec 2010 23:59:59 GMT; path=/"
    );
    assert_eq!(
        from("foo=bar; DOMAIN=www.example.org; HttpOnly").to_string(),
        "foo=bar; domain=www.example.org; path=/; httponly"
    );
}

#[test]
fn testFromStringWithUrl() {
    let with =
        |cookie: &str, url: &str| Cookie::from_string(cookie, Some(url)).unwrap().to_string();
    assert_eq!(
        with("foo=bar", "http://www.example.com/"),
        "foo=bar; domain=www.example.com; path=/"
    );
    assert_eq!(
        with("foo=bar", "http://www.example.com"),
        "foo=bar; domain=www.example.com; path=/"
    );
    assert_eq!(
        with("foo=bar", "http://www.example.com?foo"),
        "foo=bar; domain=www.example.com; path=/"
    );
    assert_eq!(
        with("foo=bar", "http://www.example.com/foo/bar"),
        "foo=bar; domain=www.example.com; path=/foo"
    );
    assert_eq!(
        with("foo=bar; path=/", "http://www.example.com/foo/bar"),
        "foo=bar; domain=www.example.com; path=/"
    );
    assert_eq!(
        with(
            "foo=bar; domain=www.myotherexample.com",
            "http://www.example.com/"
        ),
        "foo=bar; domain=www.myotherexample.com; path=/"
    );
}

#[test]
fn testFromStringTrimsAttributeNamesAndValues() {
    let cookie = Cookie::from_string("foo=bar; Domain = .example.com; Path = /account; Expires = Fri, 20 May 2011 15:25:52 GMT; SameSite = Lax", Some("http://www.example.com/")).unwrap();
    assert_eq!(cookie.get_domain(), ".example.com");
    assert_eq!(cookie.get_path(), "/account");
    assert_eq!(cookie.get_expires_time(), Some("1305905152"));
    assert_eq!(cookie.get_same_site(), Some("Lax"));
    assert!(from("foo=bar; Max-Age = 0").is_expired());
}

#[test]
fn testFromStringUsesTheDefaultPathWhenThePathAttributeDoesNotStartWithASlash() {
    assert_eq!(
        Cookie::from_string("foo=bar; Path=relative", Some("http://example.com/foo/bar"))
            .unwrap()
            .get_path(),
        "/foo"
    );
    assert_eq!(
        Cookie::from_string("foo=bar; Path=", Some("http://example.com/foo/bar"))
            .unwrap()
            .get_path(),
        "/foo"
    );
    assert_eq!(from("foo=bar; Path=relative").get_path(), "/");
}

#[test]
fn testFromStringIgnoresUnknownAttributes() {
    let cookie = Cookie::from_string(
        "foo=bar; name=baz; value=qux; secure=1; unknown=value",
        Some("http://example.com/"),
    )
    .unwrap();
    assert_eq!(cookie.get_name(), "foo");
    assert_eq!(*cookie.get_value(), "bar");
    assert!(!cookie.is_secure());
    assert_eq!(cookie.to_string(), "foo=bar; domain=example.com; path=/");
}

#[test]
fn testFromStringIgnoresTheValueOfSecureAndHttpOnly() {
    let cookie = Cookie::from_string(
        "foo=bar; Secure=0; HttpOnly=0",
        Some("https://example.com/"),
    )
    .unwrap();
    assert!(cookie.is_secure());
    assert!(cookie.is_http_only());

    let cookie = Cookie::from_string(
        "foo=bar; Secure; Secure=; HttpOnly; HttpOnly =",
        Some("https://example.com/"),
    )
    .unwrap();
    assert!(cookie.is_secure());
    assert!(cookie.is_http_only());

    assert!(
        !Cookie::from_string("foo=bar; Secure=1", Some("http://example.com/"))
            .unwrap()
            .is_secure()
    );
}

#[test]
fn testFromStringWithMaxAge() {
    let before = php2rs_compatibility_tools::value::clock::time();
    let cookie = from("foo=bar; expires=Fri, 20 May 2011 15:25:52 GMT; Max-Age=60");
    let expires: i64 = cookie.get_expires_time().unwrap().parse().unwrap();
    assert!(expires >= before + 60);
    assert!(expires <= php2rs_compatibility_tools::value::clock::time() + 60);
    assert!(!cookie.is_expired());
    assert_eq!(
        from("foo=bar; Max-Age=99999999999999999999").get_expires_time(),
        Some(i64::MAX.to_string().as_str())
    );
}

#[test]
fn testFromStringExpiresCookiesWithNonPositiveMaxAge() {
    assert!(from("foo=bar; Max-Age=0").is_expired());
    assert!(from("foo=bar; Max-Age=-1").is_expired());
    assert!(from("foo=bar; Max-Age=-99999999999999999999").is_expired());
    assert!(from("foo=bar; expires=Fri, 20 May 2099 15:25:52 GMT; Max-Age=0").is_expired());
    assert!(from("foo=bar; Max-Age=0; expires=Fri, 20 May 2099 15:25:52 GMT").is_expired());
}

#[test]
fn testFromStringIgnoresInvalidMaxAge() {
    for max_age in ["", "1.5", "+60", "60s"] {
        let cookie = from(&format!(
            "foo=bar; expires=Fri, 20 May 2011 15:25:52 GMT; Max-Age={max_age}"
        ));
        assert_eq!(cookie.get_expires_time(), Some("1305905152"), "{max_age}");
        assert!(
            from(&format!("foo=bar; Max-Age=0; Max-Age={max_age}")).is_expired(),
            "{max_age}"
        );
    }
}

#[test]
fn testFromStringThrowsAnExceptionIfCookieIsNotValid() {
    assert!(matches!(
        Cookie::from_string("foo", None),
        Err(Error::InvalidArgument(_))
    ));
}

#[test]
fn testFromStringIgnoresInvalidExpiresDate() {
    let cookie = from("foo=bar; expires=Flursday July 31st 2020, 08:49:37 GMT");
    assert!(!cookie.is_expired());
}

#[test]
fn testFromStringThrowsAnExceptionIfUrlIsNotValid() {
    assert!(matches!(
        Cookie::from_string("foo=bar", Some("foobar")),
        Err(Error::InvalidArgument(_))
    ));
}

#[test]
fn testGetName() {
    assert_eq!(
        Cookie::new("foo", Some("bar")).get_name(),
        "foo",
        "->getName() returns the cookie name"
    );
}

#[test]
fn testGetValue() {
    assert_eq!(
        *Cookie::new("foo", Some("bar")).get_value(),
        "bar",
        "->getValue() returns the cookie value"
    );
    let raw = |value: &str| {
        cookie(
            "foo",
            Some(value),
            None,
            Some("/"),
            "",
            false,
            true,
            true,
            None,
        )
    };
    assert_eq!(
        *raw("bar%3Dbaz").get_value(),
        "bar=baz",
        "->getValue() returns the urldecoded cookie value"
    );
    assert_eq!(
        *raw("bar+baz").get_value(),
        "bar+baz",
        "->getValue() keeps plus signs of the raw cookie value"
    );
    assert_eq!(
        *raw("bar%2Bbaz").get_value(),
        "bar+baz",
        "->getValue() decodes percent-encoded plus signs"
    );
    assert_eq!(*from("foo=bar+baz").get_value(), "bar+baz");
}

#[test]
fn testGetRawValue() {
    assert_eq!(
        Cookie::new("foo", Some("bar=baz")).get_raw_value(),
        "bar%3Dbaz",
        "->getRawValue() returns the urlencoded cookie value"
    );
    let raw = cookie(
        "foo",
        Some("bar%3Dbaz"),
        None,
        Some("/"),
        "",
        false,
        true,
        true,
        None,
    );
    assert_eq!(
        raw.get_raw_value(),
        "bar%3Dbaz",
        "->getRawValue() returns the non-urldecoded cookie value"
    );
    assert_eq!(
        Cookie::new("foo", Some("bar+baz")).get_raw_value(),
        "bar%2Bbaz",
        "->getRawValue() encodes plus signs of the cookie value"
    );
}

#[test]
fn testGetPath() {
    let c = cookie(
        "foo",
        Some("bar"),
        Some(0.into()),
        None,
        "",
        false,
        true,
        false,
        None,
    );
    assert_eq!(
        c.get_path(),
        "/",
        "->getPath() returns / is no path is defined"
    );
    let c = cookie(
        "foo",
        Some("bar"),
        Some(0.into()),
        Some("/foo"),
        "",
        false,
        true,
        false,
        None,
    );
    assert_eq!(c.get_path(), "/foo", "->getPath() returns the cookie path");
}

#[test]
fn testGetDomain() {
    let c = cookie(
        "foo",
        Some("bar"),
        Some(0.into()),
        Some("/"),
        "foo.com",
        false,
        true,
        false,
        None,
    );
    assert_eq!(
        c.get_domain(),
        "foo.com",
        "->getDomain() returns the cookie domain"
    );
}

#[test]
fn testIsHostOnly() {
    let is_host_only =
        |cookie: &str, url: Option<&str>| Cookie::from_string(cookie, url).unwrap().is_host_only();
    let url = Some("http://example.com/");
    assert!(is_host_only("foo=bar", url));
    assert!(is_host_only("foo=bar; Domain=", url));
    assert!(!is_host_only("foo=bar; Domain=example.com", url));
    assert!(!is_host_only("foo=bar", None));
    let c = cookie(
        "foo",
        Some("bar"),
        None,
        Some("/"),
        "example.com",
        false,
        true,
        false,
        None,
    );
    assert!(!c.is_host_only());
}

#[test]
fn testIsSecure() {
    assert!(
        !Cookie::new("foo", Some("bar")).is_secure(),
        "->isSecure() returns false if not defined"
    );
    let c = cookie(
        "foo",
        Some("bar"),
        Some(0.into()),
        Some("/"),
        "foo.com",
        true,
        true,
        false,
        None,
    );
    assert!(c.is_secure(), "->isSecure() returns the cookie secure flag");
}

#[test]
fn testIsHttponly() {
    assert!(
        Cookie::new("foo", Some("bar")).is_http_only(),
        "->isHttpOnly() returns false if not defined"
    );
    let c = cookie(
        "foo",
        Some("bar"),
        Some(0.into()),
        Some("/"),
        "foo.com",
        false,
        true,
        false,
        None,
    );
    assert!(
        c.is_http_only(),
        "->isHttpOnly() returns the cookie httponly flag"
    );
}

#[test]
fn testGetExpiresTime() {
    assert_eq!(
        Cookie::new("foo", Some("bar")).get_expires_time(),
        None,
        "->getExpiresTime() returns the expires time"
    );
    let time = php2rs_compatibility_tools::value::clock::time() - 86400;
    let c = cookie(
        "foo",
        Some("bar"),
        Some(time.into()),
        None,
        "",
        false,
        true,
        false,
        None,
    );
    assert_eq!(
        c.get_expires_time(),
        Some(time.to_string().as_str()),
        "->getExpiresTime() returns the expires time"
    );
}

#[test]
fn testIsExpired() {
    assert!(
        !Cookie::new("foo", Some("bar")).is_expired(),
        "->isExpired() returns false when the cookie never expires (null as expires time)"
    );
    let c = cookie(
        "foo",
        Some("bar"),
        Some((php2rs_compatibility_tools::value::clock::time() - 86400).into()),
        None,
        "",
        false,
        true,
        false,
        None,
    );
    assert!(
        c.is_expired(),
        "->isExpired() returns true when the cookie is expired"
    );
    let c = cookie(
        "foo",
        Some("bar"),
        Some(0.into()),
        None,
        "",
        false,
        true,
        false,
        None,
    );
    assert!(!c.is_expired());
}

#[test]
fn testConstructException() {
    let error = Cookie::with(
        "foo",
        Some("bar"),
        Some("string".into()),
        None,
        "",
        false,
        true,
        false,
        None,
    )
    .unwrap_err();
    assert!(matches!(error, Error::UnexpectedValue(_)));
    assert_eq!(
        error.message(),
        "The cookie expiration time \"string\" is not valid."
    );
}

#[test]
fn testSameSite() {
    assert_eq!(Cookie::new("foo", Some("bar")).get_same_site(), None);
    let c = cookie(
        "foo",
        Some("bar"),
        Some(0.into()),
        Some("/"),
        "foo.com",
        false,
        true,
        false,
        Some("lax"),
    );
    assert_eq!(c.get_same_site(), Some("lax"));
}

#[test]
fn testFromStringExpiresCookiesAtTheUnixEpoch() {
    let expired = |cookie: &str| Cookie::from_string(cookie, None).unwrap().is_expired();
    assert!(expired("foo=bar; Expires=Thu, 01 Jan 1970 00:00:00 GMT"));
    assert!(!expired(
        "foo=bar; Expires=Thu, 01 Jan 1970 00:00:00 GMT; Max-Age=60"
    ));
    let session = cookie(
        "foo",
        Some("bar"),
        Some(0.into()),
        None,
        "",
        false,
        true,
        false,
        None,
    );
    assert!(!session.is_expired());
}
