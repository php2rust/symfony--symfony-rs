//! Port of symfony/json-streamer Tests/CacheWarmer/StreamerCacheWarmerTest.php.
//!
//! The directories are this test's own (upstream's tests share them and
//! run one at a time).
//!
//! Upstream: symfony/json-streamer Tests/CacheWarmer/StreamerCacheWarmerTest.php

use std::sync::Arc;

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_json_streamer::cache_warmer::{Streamable, StreamerCacheWarmer};
use php2rs_rustfony_json_streamer::mapping::PropertyMetadataLoader;
use php2rs_rustfony_json_streamer::transformers::Transformers;
use symfony_type_info::type_resolver::TypeResolver;

use crate::declared::{declare, model};
use crate::fixtures::service_container;

fn emptied(name: &str) -> String {
    let dir = std::env::temp_dir()
        .join("symfony_json_streamer_test")
        .join("streamer_cache_warmer")
        .join(name);
    let _ = std::fs::remove_dir_all(&dir);
    dir.to_string_lossy().into_owned()
}

/// `glob($dir.'/*')`: the paths, sorted.
fn glob(dir: &str) -> Vec<String> {
    let mut paths: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|entry| format!("{dir}/{}", entry.unwrap().file_name().to_string_lossy()))
        .collect();
    paths.sort();
    paths
}

fn cache_warmer(
    streamable: Vec<(String, Streamable)>,
    stream_writers_dir: &str,
    stream_readers_dir: &str,
) -> StreamerCacheWarmer {
    let type_resolver = Arc::new(TypeResolver::create(None));
    StreamerCacheWarmer::new(
        streamable,
        Arc::new(PropertyMetadataLoader::new(Arc::clone(&type_resolver) as _)),
        Arc::new(PropertyMetadataLoader::new(type_resolver)),
        stream_writers_dir,
        stream_readers_dir,
        None,
        Some(service_container(Vec::new()) as Arc<dyn Transformers>),
        PhpArray::new(),
    )
}

#[test]
fn testWarmUp() {
    declare();
    let stream_writers_dir = emptied("stream_writer");
    let stream_readers_dir = emptied("stream_reader");
    cache_warmer(
        vec![
            (
                model("ClassicDummy"),
                Streamable {
                    object: true,
                    list: true,
                },
            ),
            (
                model("DummyWithNameAttributes"),
                Streamable {
                    object: true,
                    list: false,
                },
            ),
        ],
        &stream_writers_dir,
        &stream_readers_dir,
    )
    .warm_up("useless", None)
    .unwrap();
    let writers = |name: &str| format!("{stream_writers_dir}/{name}");
    let readers = |name: &str| format!("{stream_readers_dir}/{name}");
    assert_eq!(
        vec![
            writers("0298ebfc1e506bf5ee0c524f00cf5f84.json.php"),
            writers("4b8ee05a4df30791c5432398e4658476.json.php"),
            writers("620465ac8aabc3bbf686ee39e0e9f195.json.php"),
        ],
        glob(&stream_writers_dir)
    );
    assert_eq!(
        vec![
            readers("0298ebfc1e506bf5ee0c524f00cf5f84.json.php"),
            readers("0298ebfc1e506bf5ee0c524f00cf5f84.json.stream.php"),
            readers("4b8ee05a4df30791c5432398e4658476.json.php"),
            readers("4b8ee05a4df30791c5432398e4658476.json.stream.php"),
            readers("620465ac8aabc3bbf686ee39e0e9f195.json.php"),
            readers("620465ac8aabc3bbf686ee39e0e9f195.json.stream.php"),
        ],
        glob(&stream_readers_dir)
    );
}

#[test]
fn testWarmUpSkipsTypesThatCannotBeResolved() {
    declare();
    let stream_writers_dir = emptied("unresolved_stream_writer");
    let stream_readers_dir = emptied("unresolved_stream_reader");
    let streamable = ["DummyWithUnresolvableType", "ClassicDummy"].map(|name| {
        (
            model(name),
            Streamable {
                object: true,
                list: false,
            },
        )
    });
    cache_warmer(
        streamable.to_vec(),
        &stream_writers_dir,
        &stream_readers_dir,
    )
    .warm_up("useless", None)
    .unwrap();

    assert_eq!(1, glob(&stream_writers_dir).len());
    assert_eq!(2, glob(&stream_readers_dir).len());
}
