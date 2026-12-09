//! Port of AssetMapperDevServerSubscriberFunctionalTest.php, on the test
//! kernel of `kernel.rs`.
//!
//! Upstream: symfony/asset-mapper Tests/AssetMapperDevServerSubscriberFunctionalTest.php

use crate::kernel::{AssetMapperTestAppKernel, Client, lock};

fn header(client: &Client, name: &str) -> Option<String> {
    client
        .get_response()
        .with(|response| response.headers().get(name, None))
        .map(|value| value.to_string_lossy().into_owned())
}

fn status(client: &Client) -> i64 {
    client
        .get_response()
        .with(symfony_http_foundation::response::Response::get_status_code)
}

fn is_binary_file_response(client: &Client) -> bool {
    client
        .get_response()
        .with(|response| response.binary_file().is_some())
}

#[test]
fn testGettingAssetWorks() {
    let _lock = lock();
    let kernel = AssetMapperTestAppKernel::boot();
    let mut client = kernel.client();

    client.request("GET", "/assets/file1-s0Rct6h.css");
    assert_eq!(200, status(&client));
    assert!(is_binary_file_response(&client));
    assert_eq!(
        "/* file1.css */\nbody {}\n",
        String::from_utf8_lossy(&client.internal_content())
    );
    assert_eq!(
        Some("\"b3445cb7a86a0795a7af7f2004498aef\""),
        header(&client, "ETag").as_deref()
    );
    assert_eq!(
        Some("immutable, max-age=604800, public"),
        header(&client, "Cache-Control").as_deref()
    );
    assert!(header(&client, "X-Assets-Dev").is_some());
}

#[test]
fn testGettingAssetWithNonAsciiFilenameWorks() {
    let _lock = lock();
    let kernel = AssetMapperTestAppKernel::boot();
    let mut client = kernel.client();

    client.request("GET", "/assets/voilà-Y0RCLaa.css");
    assert_eq!(200, status(&client));
    assert_eq!(
        "/* voilà.css */\nbody {}\n",
        String::from_utf8_lossy(&client.internal_content())
    );
}

#[test]
fn test404OnUnknownAsset() {
    let _lock = lock();
    let kernel = AssetMapperTestAppKernel::boot();
    let mut client = kernel.client();

    client.request("GET", "/assets/unknown.css");
    assert_eq!(404, status(&client));
    assert!(header(&client, "X-Assets-Dev").is_none());
}

#[test]
fn test404OnInvalidDigest() {
    let _lock = lock();
    let kernel = AssetMapperTestAppKernel::boot();
    let mut client = kernel.client();

    client.request("GET", "/assets/file1-fakedigest.css");
    assert_eq!(404, status(&client));
}

#[test]
fn testPreDigestedAssetIsReturned() {
    let _lock = lock();
    let kernel = AssetMapperTestAppKernel::boot();
    let mut client = kernel.client();

    client.request("GET", "/assets/already-abcdefVWXYZ0123456789.digested.css");
    assert_eq!(200, status(&client));
    assert!(is_binary_file_response(&client));
    assert_eq!(
        "/* already-abcdefVWXYZ0123456789.digested.css */\nbody {}\n",
        String::from_utf8_lossy(&client.internal_content())
    );
}
