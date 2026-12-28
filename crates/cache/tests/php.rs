//! `CacheItem::expiresAfter()` with a `DateInterval` against PHP 8.4.27's
//! answers recorded by `oracle/recorders/cache.php` (`scripts/record.sh
//! cache`): the seconds `createFromFormat('U', 0)->add($interval)` gives.
//!
//! Upstream: none

use php2rs_compatibility_tools::value::Value;
use php2rs_compatibility_tools::value::date_interval::DateInterval;
use php2rs_rustfony_cache::CacheItem;
use php2rs_rustfony_cache::cache_item::interval_seconds;
use php2rs_rustfony_cache::exception::Exception;
use serde_json::Value as Json;

#[test]
fn interval_seconds_match_php() {
    let data: Json = serde_json::from_str(include_str!("data/php.json")).unwrap();
    let cases = data["intervals"].as_array().unwrap();
    assert_eq!(cases.len(), 88);
    for case in cases {
        let spec = case["spec"].as_str().unwrap();
        let mut interval = DateInterval::new(spec.as_bytes()).unwrap().unwrap();
        interval.invert = case["invert"].as_i64().unwrap() == 1;
        interval.microsecond = case["microseconds"].as_i64().unwrap();
        // `format('U.u')` writes floor(seconds) and a non-negative fraction,
        // so `-11.750000` is -10.25 seconds.
        let (whole, fraction) = case["seconds"].as_str().unwrap().split_once('.').unwrap();
        let expected = whole.parse::<f64>().unwrap() + fraction.parse::<f64>().unwrap() / 1e6;
        assert!(
            (interval_seconds(&interval) - expected).abs() < 1e-6,
            "{spec} invert {} f {}: {} != {expected}",
            interval.invert,
            interval.microsecond,
            interval_seconds(&interval)
        );
    }
}

/// `expiresAfter(mixed $time)`: the values PHP takes and the message of
/// the ones it refuses (`get_debug_type()`).
#[test]
fn expires_after_takes_null_an_int_or_an_interval() {
    let mut item = CacheItem::new();
    item.expires_after_value(&Value::Null).unwrap();
    item.expires_after_value(&Value::Int(10)).unwrap();
    let interval = DateInterval::new(b"PT10S").unwrap().unwrap();
    item.expires_after_value(&Value::new_object(interval))
        .unwrap();
    for (value, given) in [
        (Value::from("10"), "string"),
        (Value::Float(1.5), "float"),
        (Value::Bool(true), "bool"),
    ] {
        let error = item.expires_after_value(&value).unwrap_err();
        let exception = Exception::of(error.as_ref()).unwrap();
        assert!(exception.instance_of(r"Psr\Cache\InvalidArgumentException"));
        assert_eq!(
            exception.message,
            format!(
                "Expiration date must be an integer, a DateInterval or null, \"{given}\" given."
            )
        );
    }
}
