//! Port of Path/PublicAssetsPathResolverTest.php.
//!
//! Upstream: symfony/asset-mapper Tests/Path/PublicAssetsPathResolverTest.php

use php2rs_rustfony_asset_mapper::path::{
    PublicAssetsPathResolver, PublicAssetsPathResolverInterface,
};

#[test]
fn testResolvePublicPath() {
    let resolver = PublicAssetsPathResolver::new(b"/assets-prefix/");
    assert_eq!(resolver.resolve_public_path(b""), b"/assets-prefix/");
    assert_eq!(
        resolver.resolve_public_path(b"/foo/bar"),
        b"/assets-prefix/foo/bar"
    );
    assert_eq!(
        resolver.resolve_public_path(b"foo/bar"),
        b"/assets-prefix/foo/bar"
    );

    // The leading and trailing slash should be added automatically
    let resolver = PublicAssetsPathResolver::new(b"assets-prefix");
    assert_eq!(resolver.resolve_public_path(b""), b"/assets-prefix/");
    assert_eq!(
        resolver.resolve_public_path(b"/foo/bar"),
        b"/assets-prefix/foo/bar"
    );
    assert_eq!(
        resolver.resolve_public_path(b"foo/bar"),
        b"/assets-prefix/foo/bar"
    );
}
