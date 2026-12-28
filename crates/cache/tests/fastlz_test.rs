//! Not upstream's: `FastLZ` against the values ext-memcached stored
//! (`tests/data/memcached.json`, `stored`): the compressed bytes after the
//! 4-byte length are the ones `fastlz::compress()` gives, and they
//! decompress to the value.
//!
//! Upstream: none

use php2rs_rustfony_cache::fastlz;

fn hex(text: &serde_json::Value) -> Vec<u8> {
    let text = text.as_str().unwrap().as_bytes();
    text.chunks(2)
        .map(|pair| u8::from_str_radix(std::str::from_utf8(pair).unwrap(), 16).unwrap())
        .collect()
}

fn compressed() -> Vec<(String, Vec<u8>, Vec<u8>)> {
    let json: serde_json::Value =
        serde_json::from_str(include_str!("data/memcached.json")).unwrap();
    json["stored"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|stored| stored["flags"].as_i64().unwrap() & 16 != 0)
        .map(|stored| {
            let data = hex(&stored["data"]);
            (
                stored["name"].as_str().unwrap().to_owned(),
                hex(&stored["value"]),
                data[4..].to_vec(),
            )
        })
        .collect()
}

#[test]
fn compresses_as_php_memcached() {
    let cases = compressed();
    assert!(cases.len() >= 5);
    for (name, value, data) in cases {
        assert_eq!(fastlz::compress(&value), data, "{name}");
    }
}

#[test]
fn decompresses_what_php_memcached_stored() {
    for (name, value, data) in compressed() {
        assert_eq!(
            fastlz::decompress(&data, value.len()),
            Some(value),
            "{name}"
        );
    }
}

#[test]
fn round_trips_short_and_level_2_inputs() {
    for value in [
        b"".to_vec(),
        b"a".to_vec(),
        b"abc".to_vec(),
        b"abcd".to_vec(),
        (0..200_000_u32).map(|i| (i % 251) as u8).collect(),
        vec![7; 70_000],
    ] {
        let data = fastlz::compress(&value);
        assert_eq!(fastlz::decompress(&data, value.len()), Some(value));
    }
}
