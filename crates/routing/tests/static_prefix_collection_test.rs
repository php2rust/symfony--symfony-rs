//! Port of Symfony\Component\Routing\Tests\Matcher\Dumper\StaticPrefixCollectionTest.php.
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Tests/Matcher/Dumper/StaticPrefixCollectionTest.php

use php2rs_rustfony_routing::route::Route;
use php2rs_rustfony_routing::static_prefix_collection::{Item, StaticPrefixCollection};

type TestResult = Result<(), Box<dyn std::error::Error>>;

/// A case of `routeProvider()`: its name, `[$path, $name]` pairs and the
/// dump expected.
type Case = (
    &'static str,
    &'static [(&'static str, &'static str)],
    &'static str,
);

/// `routeProvider()`.
const ROUTES: &[Case] = &[
    (
        "Simple - not nested",
        &[
            ("/", "root"),
            ("/prefix/segment/", "prefix_segment"),
            ("/leading/segment/", "leading_segment"),
        ],
        "root\nprefix_segment\nleading_segment",
    ),
    (
        "Nested - small group",
        &[
            ("/", "root"),
            ("/prefix/segment/aa", "prefix_segment"),
            ("/prefix/segment/bb", "leading_segment"),
        ],
        "root\n/prefix/segment/\n-> prefix_segment\n-> leading_segment",
    ),
    (
        "Nested - contains item at intersection",
        &[
            ("/", "root"),
            ("/prefix/segment/", "prefix_segment"),
            ("/prefix/segment/bb", "leading_segment"),
        ],
        "root\n/prefix/segment/\n-> prefix_segment\n-> leading_segment",
    ),
    (
        "Simple one level nesting",
        &[
            ("/", "root"),
            ("/group/segment/", "nested_segment"),
            ("/group/thing/", "some_segment"),
            ("/group/other/", "other_segment"),
        ],
        "root\n/group/\n-> nested_segment\n-> some_segment\n-> other_segment",
    ),
    (
        "Retain matching order with groups",
        &[
            ("/group/aa/", "aa"),
            ("/group/bb/", "bb"),
            ("/group/cc/", "cc"),
            ("/(.*)", "root"),
            ("/group/dd/", "dd"),
            ("/group/ee/", "ee"),
            ("/group/ff/", "ff"),
        ],
        "/group/\n-> aa\n-> bb\n-> cc\nroot\n/group/\n-> dd\n-> ee\n-> ff",
    ),
    (
        "Retain complex matching order with groups at base",
        &[
            ("/aaa/111/", "first_aaa"),
            ("/prefixed/group/aa/", "aa"),
            ("/prefixed/group/bb/", "bb"),
            ("/prefixed/group/cc/", "cc"),
            ("/prefixed/(.*)", "root"),
            ("/prefixed/group/dd/", "dd"),
            ("/prefixed/group/ee/", "ee"),
            ("/prefixed/", "parent"),
            ("/prefixed/group/ff/", "ff"),
            ("/aaa/222/", "second_aaa"),
            ("/aaa/333/", "third_aaa"),
        ],
        "/aaa/\n-> first_aaa\n-> second_aaa\n-> third_aaa\n/prefixed/\n-> /prefixed/group/\n-> -> aa\n-> -> bb\n-> -> cc\n-> root\n-> /prefixed/group/\n-> -> dd\n-> -> ee\n-> -> ff\n-> parent",
    ),
    (
        "Group regardless of segments",
        &[
            ("/aaa-111/", "a1"),
            ("/aaa-222/", "a2"),
            ("/aaa-333/", "a3"),
            ("/group-aa/", "g1"),
            ("/group-bb/", "g2"),
            ("/group-cc/", "g3"),
        ],
        "/aaa-\n-> a1\n-> a2\n-> a3\n/group-\n-> g1\n-> g2\n-> g3",
    ),
];

#[test]
fn testGrouping() -> TestResult {
    for (case, routes, expected) in ROUTES {
        let mut collection = StaticPrefixCollection::new(b"/");

        for (path, name) in *routes {
            let static_prefix = Route::new(*path)?.compile()?.static_prefix().clone();
            collection.add_route(static_prefix.as_bytes(), Item::Route(vec![*name]));
        }

        let dumped = dump_collection(&collection, "");
        assert_eq!(*expected, dumped, "{case}");
    }
    Ok(())
}

/// `dumpCollection($collection, $prefix)`.
fn dump_collection(collection: &StaticPrefixCollection<Vec<&str>>, prefix: &str) -> String {
    let mut lines = Vec::new();

    for item in collection.routes() {
        match item {
            Item::Collection(item) => {
                lines.push(format!(
                    "{prefix}{}",
                    String::from_utf8_lossy(item.prefix())
                ));
                lines.push(dump_collection(item, &format!("{prefix}-> ")));
            }
            Item::Route(item) => lines.push(format!("{prefix}{}", item.join(" "))),
        }
    }

    lines.join("\n")
}
