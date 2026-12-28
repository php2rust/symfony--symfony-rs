//! Port of Symfony\Component\HttpKernel\Tests\DataCollector\MemoryDataCollectorTest.php.
//!
//! Upstream: symfony/http-kernel Tests/DataCollector/MemoryDataCollectorTest.php

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_http_kernel::data_collector::{DataCollectorInterface, MemoryDataCollector};
use rstest::rstest;
use symfony_http_foundation::request::Request;
use symfony_http_foundation::response::Response;

#[rstest]
fn testCollect() {
    let mut collector = MemoryDataCollector::new();
    collector.collect(&Request::default(), &Response::default(), None);

    // getMemory() is an int.
    assert!(collector.get_memory() >= 0);
    assert!(matches!(collector.get_memory_limit(), Value::Int(_)));
    assert_eq!("memory", collector.get_name());
}

#[rstest]
#[case("2k", 2048)]
#[case("2 k", 2048)]
#[case("8m", 8 * 1024 * 1024)]
#[case("+2 k", 2048)]
#[case("+2???k", 2048)]
#[case("0x10", 16)]
#[case("0xf", 15)]
#[case("010", 8)]
#[case("+0x10 k", 16 * 1024)]
#[case("1g", 1024 * 1024 * 1024)]
#[case("1G", 1024 * 1024 * 1024)]
#[case("-1", -1)]
#[case("0", 0)]
// the unit must be the last char, so in this case 'k', not 'm'
#[case("2mk", 2048)]
fn testBytesConversion(#[case] limit: &str, #[case] bytes: i64) {
    assert_eq!(
        Value::Int(bytes),
        MemoryDataCollector::convert_to_bytes(limit)
    );
}
