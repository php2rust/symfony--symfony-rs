//! Upstream: symfony/intl Tests/TimezonesTest.php
#![allow(clippy::expect_used)]

use php2rs_compatibility_tools::date::{
    DateTimeImmutable, DateTimeZone, date_default_timezone_set,
};
use php2rs_rustfony_intl::{Error, Timezones};

use crate::resource_bundle_test_case::{
    assert_missing, constant, diff, entries, for_each_locale, json, keys, list, locale_aliases,
    set_up, sorted, values,
};

const T: &str = "TimezonesTest";

#[test]
fn testGetIds() {
    set_up();
    assert_eq!(list(T, "ZONES"), Timezones::get_ids().expect("ids"));
}

#[test]
fn testGetNames() {
    set_up();
    let all = list(T, "ZONES");
    for_each_locale(|display_locale| {
        let zones = sorted(keys(&Timezones::get_names(Some(display_locale))?));
        assert_ne!(Vec::<String>::new(), zones);
        assert_eq!(Vec::<String>::new(), diff(&zones, &all), "{display_locale}");
        Ok(())
    });
}

#[test]
fn testGetNamesDefaultLocale() {
    set_up();
    php2rs_compatibility_tools::intl::Locale::set_default("de_AT");
    assert_eq!(
        json(&Timezones::get_names(Some("de_AT")).expect("names")),
        json(&Timezones::get_names(None).expect("names"))
    );
}

#[test]
fn testGetNamesSupportsAliases() {
    set_up();
    for (alias, of_locale) in locale_aliases() {
        // Can't use assertSame(), because some aliases contain scripts with
        // different collation (=order of output) than their aliased locale
        // e.g. sr_Latn_ME => sr_ME
        assert_eq!(
            entries(&Timezones::get_names(Some(&of_locale)).expect("names")),
            entries(&Timezones::get_names(Some(&alias)).expect("names")),
            "{alias} => {of_locale}"
        );
    }
}

#[test]
fn testGetName() {
    set_up();
    for_each_locale(|display_locale| {
        let names = Timezones::get_names(Some(display_locale))?;
        for (zone, name) in keys(&names).into_iter().zip(values(&names)) {
            assert_eq!(
                name,
                Timezones::get_name(&zone, Some(display_locale))?,
                "{zone}"
            );
        }
        Ok(())
    });
}

#[test]
fn testGetNameDefaultLocale() {
    set_up();
    php2rs_compatibility_tools::intl::Locale::set_default("de_AT");
    let names = Timezones::get_names(Some("de_AT")).expect("names");
    for (zone, name) in keys(&names).into_iter().zip(values(&names)) {
        assert_eq!(name, Timezones::get_name(&zone, None).expect("name"));
    }
}

#[test]
fn testGetNameWithInvalidTimezone() {
    set_up();
    assert_missing(Timezones::get_name("foo", None));
}

#[test]
fn testGetNameWithAliasTimezone() {
    set_up();
    assert_missing(Timezones::get_name("US/Pacific", None)); // alias in icu (not compiled), name unavailable in php
}

#[test]
fn testExists() {
    set_up();
    assert!(Timezones::exists("Europe/Amsterdam").expect("exists"));
    assert!(Timezones::exists("US/Pacific").expect("exists")); // alias in icu (not compiled), identifier available in php
    assert!(!Timezones::exists("Etc/Unknown").expect("exists"));
}

#[test]
fn testExistsWithNullByte() {
    set_up();
    assert!(!Timezones::exists("Europe/Paris\0").expect("exists"));
    assert!(!Timezones::exists("\0").expect("exists"));
}

#[test]
fn testGetRawOffset() {
    set_up();
    // timezones free from DST changes to avoid time-based variance
    assert_eq!(
        0,
        Timezones::get_raw_offset("Etc/UTC", None).expect("offset")
    );
    assert_eq!(
        -10800,
        Timezones::get_raw_offset("America/Buenos_Aires", None).expect("offset")
    );
    assert_eq!(
        20700,
        Timezones::get_raw_offset("Asia/Katmandu", None).expect("offset")
    );

    // ensure we support identifiers available in php (not compiled from icu)
    Timezones::get_raw_offset("US/Pacific", None).expect("offset");
}

#[test]
fn testGetRawOffsetWithUnknownTimezone() {
    set_up();
    let e = Timezones::get_raw_offset("foobar", None).expect_err("an exception");
    assert!(matches!(e, Error::Date { .. }));
    assert!(
        e.message().contains("Unknown or bad timezone (foobar)"),
        "{}",
        e.message()
    );
}

#[test]
fn testGetGmtOffset() {
    set_up();
    let offset = |zone: &str, locale: Option<&str>| {
        Timezones::get_gmt_offset(zone, None, locale).expect("offset")
    };
    // timezones free from DST changes to avoid time-based variance
    assert_eq!("GMT+00:00", offset("Etc/UTC", None));
    assert_eq!("UTC+00:00", offset("Etc/UTC", Some("fr")));
    assert_eq!("GMT +00:00", offset("Etc/GMT", Some("ur")));
    assert_eq!("GMT+00:00", offset("Etc/GMT", Some("ur_IN")));
    assert_eq!("GMT-03:00", offset("America/Buenos_Aires", None));
    assert_eq!("ཇི་ཨེམ་ཏི་-03:00", offset("America/Buenos_Aires", Some("dz")));
    assert_eq!("GMT+05:45", offset("Asia/Katmandu", None));
    assert_eq!("GMT+5:45", offset("Asia/Katmandu", Some("cs")));
}

#[test]
fn testGetCountryCode() {
    set_up();
    assert_eq!(
        "NL",
        Timezones::get_country_code("Europe/Amsterdam").expect("country")
    );
    assert_eq!(
        "US",
        Timezones::get_country_code("America/New_York").expect("country")
    );
}

#[test]
fn testForCountryCode() {
    set_up();
    assert_eq!(
        vec!["Europe/Amsterdam"],
        Timezones::for_country_code("NL").expect("zones")
    );
    assert_eq!(
        vec!["Europe/Berlin", "Europe/Busingen"],
        Timezones::for_country_code("DE").expect("zones")
    );
}

#[test]
fn testForCountryCodeWithUnknownCountry() {
    set_up();
    assert_missing(Timezones::for_country_code("foobar"));
}

#[test]
fn testForCountryCodeWithWrongCountryCode() {
    set_up();
    let e = Timezones::for_country_code("nl").expect_err("an exception");
    assert!(e.is_missing_resource());
    assert_eq!(
        "Country codes must be in uppercase, but \"nl\" was passed. Try with \"NL\" country code instead.",
        e.message()
    );
}

#[test]
fn testGetCountryCodeWithUnknownTimezone() {
    set_up();
    assert_missing(Timezones::get_country_code("foobar"));
}

#[test]
fn testGetGmtOffsetAvailability() {
    set_up();
    for timezone in list(T, "ZONES") {
        // markTestSkipped() for a zone PHP does not know.
        if DateTimeZone::new(&timezone).is_err() {
            continue;
        }
        // ensure each timezone identifier has a corresponding GMT offset
        Timezones::get_raw_offset(&timezone, None).expect("offset");
        Timezones::get_gmt_offset(&timezone, None, None).expect("offset");
    }
}

#[test]
fn testGetCountryCodeAvailability() {
    set_up();
    let no_country = list(T, "ZONES_NO_COUNTRY");
    for timezone in list(T, "ZONES") {
        // ensure each timezone identifier has a corresponding country code
        match Timezones::get_country_code(&timezone) {
            Ok(_) => {}
            Err(e) if e.is_missing_resource() => {
                assert!(no_country.contains(&timezone), "{timezone}");
            }
            Err(e) => panic!("{timezone}: {e:?}"),
        }
    }
}

#[test]
fn testForCountryCodeAvailability() {
    set_up();
    for country in constant(T, "COUNTRIES").as_array().expect("countries") {
        let country = country[0].as_str().expect("a country");
        // ensure each country code has a list of timezone identifiers (possibly empty)
        Timezones::for_country_code(country).expect("zones");
    }
}

#[test]
fn testGetRawOffsetChangeTimeCountry() {
    set_up();
    let at = |text: &str| {
        DateTimeImmutable::new(text, None)
            .expect("a date")
            .get_timestamp()
    };
    assert_eq!(
        7200,
        Timezones::get_raw_offset("Europe/Paris", Some(at("2022-07-16 00:00:00+00:00")))
            .expect("offset")
    );
    assert_eq!(
        3600,
        Timezones::get_raw_offset("Europe/Paris", Some(at("2022-02-16 00:00:00+00:00")))
            .expect("offset")
    );
}

#[test]
fn testGetRawOffsetAroundTransitionsDoesNotDependOnDefaultTimezone() {
    for default_timezone in ["UTC", "Asia/Tokyo", "America/New_York"] {
        set_up();
        date_default_timezone_set(default_timezone);
        let at = |text: &str| {
            Some(
                DateTimeImmutable::new(text, None)
                    .expect("a date")
                    .get_timestamp(),
            )
        };
        for (time, offset) in [
            ("2022-03-27 00:30:00+00:00", 3600),
            ("2022-03-27 01:30:00+00:00", 7200),
            ("2022-10-30 00:30:00+00:00", 7200),
            ("2022-10-30 01:30:00+00:00", 3600),
        ] {
            assert_eq!(
                offset,
                Timezones::get_raw_offset("Europe/Paris", at(time)).expect("offset"),
                "{time} with {default_timezone}"
            );
        }
        assert_eq!(
            "GMT+02:00",
            Timezones::get_gmt_offset("Europe/Paris", at("2022-03-27 01:30:00+00:00"), None)
                .expect("offset")
        );
    }
}

#[test]
fn testGetGmtOffsetWithSecondsInTheOffset() {
    set_up();
    let timestamp = DateTimeImmutable::new("1880-01-01 00:00:00+00:00", None)
        .expect("a date")
        .get_timestamp();
    assert_eq!(
        "GMT-04:56",
        Timezones::get_gmt_offset("America/New_York", Some(timestamp), None).expect("offset")
    );
}
