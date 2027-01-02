//! `AbstractRedisStoreTestCase`: the tests of `RedisStore` over each kind
//! of connection. The connection helpers stand for the `\Redis`,
//! `\RedisArray`, `\RedisCluster` and `\Predis\Client` calls the tests
//! make. The tests skip without a server at `REDIS_HOST`, as upstream's
//! `setUpBeforeClass()` does.
//!
//! Upstream: symfony/semaphore Tests/Store/AbstractRedisStoreTestCase.php

use std::sync::OnceLock;

use php2rs_compatibility_tools::value::{PhpArray, Value};
use php2rs_rustfony_semaphore::store::RedisStore;
use php2rs_rustfony_semaphore::store::redis_store::CLASS as REDIS_STORE;
use php2rs_rustfony_semaphore::{Key, PersistingStoreInterface as _, php};
use symfony_cache::php_redis::{Command, ConnectParams, Redis, TlsOptions};
use symfony_cache::redis_trait::RedisConnection;

use crate::store::abstract_store_test_case::uniqid;

const METHOD: &str = "Symfony\\Component\\Semaphore\\Tests\\Store\\AbstractRedisStoreTestCase::";

/// `getenv('REDIS_HOST')`.
pub fn redis_host() -> String {
    std::env::var("REDIS_HOST").unwrap_or_else(|_| "localhost".to_owned())
}

/// The host and port of `REDIS_HOST`, as `explode(':')` gives them.
fn host_and_port() -> (String, u16) {
    let host = redis_host();
    match host.split_once(':') {
        Some((h, p)) => (h.to_owned(), p.parse().unwrap_or(6379)),
        None => (host, 6379),
    }
}

/// `setUpBeforeClass()`: whether a server answers at `REDIS_HOST`.
pub fn redis_available() -> bool {
    static AVAILABLE: OnceLock<bool> = OnceLock::new();
    *AVAILABLE.get_or_init(|| {
        let ok = phpredis().is_some();
        if !ok {
            eprintln!("skipped: no Redis server at REDIS_HOST ({})", redis_host());
        }
        ok
    })
}

/// `getenv('REDIS_CLUSTER_HOSTS')`, split on spaces.
pub fn cluster_hosts() -> Option<Vec<String>> {
    let hosts = std::env::var("REDIS_CLUSTER_HOSTS")
        .ok()
        .filter(|h| !h.is_empty());
    if hosts.is_none() {
        eprintln!("skipped: REDIS_CLUSTER_HOSTS env var is not defined.");
    }
    Some(hosts?.split(' ').map(str::to_owned).collect())
}

/// `$redis = new \Redis(); $redis->connect(...explode(':', getenv('REDIS_HOST')))`.
pub fn phpredis() -> Option<Redis> {
    let (host, port) = host_and_port();
    let redis = Redis::new();
    redis
        .connect(ConnectParams {
            host,
            port,
            timeout: 2.0,
            read_timeout: 0.0,
            auth: None,
            tls: TlsOptions::default(),
        })
        .ok()?;
    Some(redis)
}

/// `new \Predis\Client(['host' => ..., 'port' => ...], $options)`,
/// connected; `exceptions` is the `exceptions` option (`None` keeps
/// Predis' default).
pub fn predis(exceptions: Option<bool>) -> predis::Client {
    predis_with(exceptions.map(|exceptions| ("exceptions", Value::Bool(exceptions))))
}

/// A connected client with the option `prefix`.
pub fn predis_with_prefix(prefix: &str) -> predis::Client {
    predis_with(Some(("prefix", Value::from(prefix))))
}

fn predis_with(option: Option<(&str, Value)>) -> predis::Client {
    let (host, port) = host_and_port();
    let mut parameters = PhpArray::new();
    parameters.insert("host", Value::from(host));
    parameters.insert("port", Value::from(port.to_string()));
    let mut options = PhpArray::new();
    if let Some((name, value)) = option {
        options.insert(name, value);
    }
    let client = predis::Client::new(&Value::Array(parameters), &Value::Array(options)).unwrap();
    client.connect().unwrap();
    client
}

/// `$redis->$name($key, ...$args)` on the connection: one command whose
/// first argument is a key.
pub fn call(redis: &RedisConnection, name: &'static str, args: Vec<Vec<u8>>) -> Value {
    let command = Command {
        name,
        args: args.clone(),
        keys: vec![0],
    };
    match redis {
        RedisConnection::Redis(r) => r.command(&command).unwrap(),
        RedisConnection::Array(array) => {
            let target = array.target(&args[0]).to_owned();
            array.instance(&target).unwrap().command(&command).unwrap()
        }
        RedisConnection::Cluster(cluster) => cluster.command(&command).unwrap(),
        RedisConnection::Predis(client) => {
            let mut raw = vec![Value::from(name)];
            raw.extend(args.into_iter().map(|a| Value::String(a.into())));
            client.execute_raw(&raw).unwrap().0
        }
    }
}

/// The tests of one class, over its connection.
#[derive(Clone)]
pub struct Case {
    /// `getRedisConnection()`.
    pub connection: fn() -> RedisConnection,
}

impl Case {
    pub fn new(connection: fn() -> RedisConnection) -> Self {
        Self { connection }
    }

    /// `getStore()`: `new RedisStore($this->getRedisConnection())`.
    pub fn store(&self) -> RedisStore {
        RedisStore::new((self.connection)())
    }
}

/// `(float) $redis->zScore(sprintf('{%s}:time', $key), $key->getState(RedisStore::class))`.
fn time_score(redis: &RedisConnection, key: &Key) -> f64 {
    let token = key
        .get_state(REDIS_STORE)
        .and_then(|v| v.to_php_string())
        .unwrap();
    let score = call(
        redis,
        "ZSCORE",
        vec![
            format!("{{{key}}}:time").into_bytes(),
            token.as_bytes().to_vec(),
        ],
    );
    php2rs_compatibility_tools::value::ops::to_float(&score)
}

/// `testSaveTwicePutsOffExpiration`.
pub fn save_twice_puts_off_expiration(case: &Case) {
    let redis = (case.connection)();
    let store = RedisStore::new(redis.clone());
    let key = Key::with_limit(
        uniqid(&format!("{METHOD}testSaveTwicePutsOffExpiration")),
        1,
    )
    .unwrap();

    store.save(&key, 10.0).unwrap();
    store.save(&key, 100.0).unwrap();

    assert!(time_score(&redis, &key) > php::microtime() + 90.0);
    let ttl = call(
        &redis,
        "TTL",
        vec![format!("{{{key}}}:weight").into_bytes()],
    );
    assert!(
        php2rs_compatibility_tools::value::ops::to_int(&ttl) > 100,
        "{ttl:?}"
    );

    store.delete(&key).unwrap();
}

/// `testExpirationIsNotTruncatedToTheSecond`.
pub fn expiration_is_not_truncated_to_the_second(case: &Case) {
    let redis = (case.connection)();
    let store = RedisStore::new(redis.clone());
    let key = Key::with_limit(
        uniqid(&format!("{METHOD}testExpirationIsNotTruncatedToTheSecond")),
        1,
    )
    .unwrap();

    // Floats are sent to Redis with 14 significant digits.
    let before = php::microtime() - 0.001;
    store.save(&key, 10.0).unwrap();
    assert!(time_score(&redis, &key) >= before + 10.0);

    let before = php::microtime() - 0.001;
    store.put_off_expiration(&key, 20.0).unwrap();
    assert!(time_score(&redis, &key) >= before + 20.0);

    store.delete(&key).unwrap();
}

/// `$redis->rawCommand(...$command)`, on the first host of a `\RedisArray`.
fn execute(redis: &RedisConnection, name: &'static str, args: &[&str]) {
    let bytes = args.iter().map(|a| a.as_bytes().to_vec());
    match redis {
        RedisConnection::Redis(r) => {
            r.command(&Command::raw(name, bytes)).unwrap();
        }
        RedisConnection::Array(array) => {
            let host = array.hosts()[0].clone();
            let client = array.instance(&host).unwrap();
            client.command(&Command::raw(name, bytes)).unwrap();
        }
        RedisConnection::Predis(client) => {
            let mut raw = vec![Value::from(name)];
            raw.extend(args.iter().map(|a| Value::from(*a)));
            client.execute_raw(&raw).unwrap();
        }
        RedisConnection::Cluster(_) => unreachable!("the test skips a cluster"),
    }
}

/// `testStoreWorksWhenTheScriptCommandIsNotAvailable`.
pub fn store_works_when_the_script_command_is_not_available(case: &Case) {
    let redis = (case.connection)();
    let user = uniqid("symfony_no_script_");
    execute(
        &redis,
        "ACL",
        &["SETUSER", &user, "on", ">secret", "~*", "+@all", "-script"],
    );

    execute(&redis, "SCRIPT", &["FLUSH"]);
    execute(&redis, "AUTH", &[&user, "secret"]);
    let store = RedisStore::new(redis);
    let key = Key::with_limit(
        uniqid(&format!(
            "{METHOD}testStoreWorksWhenTheScriptCommandIsNotAvailable"
        )),
        1,
    )
    .unwrap();

    let saved = store.save(&key, 10.0).and_then(|()| store.exists(&key));
    let deleted = store.delete(&key).and_then(|()| store.exists(&key));
    execute(&(case.connection)(), "ACL", &["DELUSER", &user]);

    assert!(saved.unwrap());
    assert!(!deleted.unwrap());
}

/// `testExpiredPermitDoesNotExistBeforeCleanup`.
pub fn expired_permit_does_not_exist_before_cleanup(case: &Case) {
    let store = case.store();
    let key = Key::with_limit(
        uniqid(&format!(
            "{METHOD}testExpiredPermitDoesNotExistBeforeCleanup"
        )),
        1,
    )
    .unwrap();

    store.save(&key, 30.0).unwrap();
    assert!(store.exists(&key).unwrap());

    store.put_off_expiration(&key, 0.01).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(20));
    assert!(!store.exists(&key).unwrap());

    store.delete(&key).unwrap();
}
