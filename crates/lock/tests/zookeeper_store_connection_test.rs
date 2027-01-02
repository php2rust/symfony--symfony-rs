//! Upstream: symfony/lock Tests/Store/ZookeeperStoreConnectionTest.php

use php2rs_rustfony_lock::store::zookeeper_store::ZookeeperStore;
use rstest::rstest;

#[rstest]
#[case::default_port("zookeeper://h1", "h1:2181")]
#[case::default_port_of_two_hosts("zookeeper://h1,h2", "h1:2181,h2:2181")]
#[case::port("zookeeper://h1:2181", "h1:2181")]
#[case::port_of_the_last_host("zookeeper://h1,h2:2181", "h1:2181,h2:2181")]
#[case::port_of_each_host("zookeeper://h1:2181,h2:2182,h3:2183", "h1:2181,h2:2182,h3:2183")]
#[case::host_without_port("zookeeper://h1:2181,h2,h3:2182", "h1:2181,h2:2182,h3:2182")]
#[case::ipv6(
    "zookeeper://[::1],[::2]:2181,[::3]:2182",
    "[::1]:2182,[::2]:2181,[::3]:2182"
)]
fn testCreateConnectionPassesHostsAndPorts(#[case] dsn: &str, #[case] hosts: &str) {
    assert_eq!(
        hosts,
        ZookeeperStore::create_connection(dsn).unwrap().hosts()
    );
}
