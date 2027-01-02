//! `AbstractRedisStoreTestCase`: the tests of `RedisStore` over each
//! kind of connection, and the `Symfony51Store` of its backward
//! compatibility test. The connection helpers stand for the `\Redis`,
//! `\RedisArray`, `\RedisCluster` and `\Predis\Client` calls the tests
//! make.
//!
//! The tests share one Redis server and the same key names, as PHPUnit
//! runs them one after the other; [`guard`] runs them one at a time here
//! too. They skip without a server at `REDIS_HOST`, as upstream's
//! `setUpBeforeClass()` does.
//!
//! Upstream: symfony/lock Tests/Store/AbstractRedisStoreTestCase.php

use std::sync::{Mutex, MutexGuard, OnceLock, PoisonError};

use php2rs_compatibility_tools::value::Value;
use php2rs_rustfony_lock::persisting_store_interface::{
    PersistingStoreInterface as _, SharedLockStoreInterface as _,
};
use php2rs_rustfony_lock::store::RedisStore;
use php2rs_rustfony_lock::store::redis_store::CLASS as REDIS_STORE;
use php2rs_rustfony_lock::{Key, php};
use symfony_cache::php_redis::{Command, ConnectParams, Redis, TlsOptions};
use symfony_cache::redis_trait::RedisConnection;

/// `getClockDelay()`.
pub const CLOCK_DELAY: i32 = 250_000;

const METHOD: &str = "Symfony\\Component\\Lock\\Tests\\Store\\AbstractRedisStoreTestCase::";

/// `getenv('REDIS_HOST')`.
pub fn redis_host() -> String {
    std::env::var("REDIS_HOST").unwrap_or_else(|_| "localhost".to_owned())
}

/// The host and port of `REDIS_HOST`, as `explode(':')` gives them.
pub fn host_and_port() -> (String, u16) {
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

/// Runs the Redis tests one at a time.
pub fn guard() -> MutexGuard<'static, ()> {
    static GUARD: Mutex<()> = Mutex::new(());
    GUARD.lock().unwrap_or_else(PoisonError::into_inner)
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

/// `['host' => ..., 'port' => ...]` of `REDIS_HOST`.
fn host_parameters() -> Value {
    let (host, port) = host_and_port();
    let mut array = php2rs_compatibility_tools::value::PhpArray::new();
    array.insert(
        php2rs_compatibility_tools::value::Key::from("host"),
        Value::from(host),
    );
    array.insert(
        php2rs_compatibility_tools::value::Key::from("port"),
        Value::from(port.to_string()),
    );
    Value::Array(array)
}

/// `new \Predis\Client(['host' => ..., 'port' => ...], $options)`,
/// connected; `exceptions` is the `exceptions` option (`None` keeps
/// Predis' default).
pub fn predis(exceptions: Option<bool>) -> predis::Client {
    let mut options = php2rs_compatibility_tools::value::PhpArray::new();
    if let Some(exceptions) = exceptions {
        options.insert(
            php2rs_compatibility_tools::value::Key::from("exceptions"),
            Value::Bool(exceptions),
        );
    }
    let client = predis::Client::new(&host_parameters(), &Value::Array(options)).unwrap();
    client.connect().unwrap();
    client
}

/// `uniqid($prefix, true)`: unique per call.
pub fn uniqid(prefix: &str) -> String {
    format!(
        "{prefix}{:x}.{}",
        php::random_int(0, i64::MAX),
        php::random_int(0, 99_999_999)
    )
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

/// The tests of the class, over its connection.
pub struct Case {
    /// `static::class`.
    pub class: &'static str,
    /// `getRedisConnection()`.
    pub connection: fn() -> RedisConnection,
}

impl Case {
    /// `getStore()`: `new RedisStore($this->getRedisConnection())`.
    pub fn store(&self) -> RedisStore {
        RedisStore::with_connection((self.connection)()).unwrap()
    }
}

/// `testBackwardCompatibility`.
pub fn backward_compatibility(case: &Case) {
    let resource = format!("{}{METHOD}testBackwardCompatibility", case.class);
    let key1 = Key::new(&resource);
    let key2 = Key::new(&resource);

    let old_store = Symfony51Store::new((case.connection)());
    let new_store = case.store();

    old_store.save(&key1);
    assert!(old_store.exists(&key1));

    let result = new_store.save(&key2);
    call(&(case.connection)(), "DEL", vec![resource.into_bytes()]);
    let e = result.expect_err("LockConflictedException");
    assert!(e.is_conflicted(), "{e:?}");
}

/// `testSaveReportsErrorReplies` and `testExistsReportsErrorReplies`:
/// the `WRONGTYPE` error reply of a hash becomes a
/// `LockStorageException`.
pub fn reports_error_replies(case: &Case, test: &str, exists: bool) {
    let resource = uniqid(&format!("{METHOD}{test}"));
    let redis = (case.connection)();
    call(
        &redis,
        "HSET",
        vec![
            resource.clone().into_bytes(),
            b"field".to_vec(),
            b"value".to_vec(),
        ],
    );

    let store = case.store();
    let key = Key::new(&resource);
    let e = if exists {
        key.set_state(REDIS_STORE, Value::from("token"));
        store
            .exists(&key)
            .map(|_| ())
            .expect_err("LockStorageException")
    } else {
        store.save(&key).expect_err("LockStorageException")
    };
    call(&redis, "DEL", vec![resource.into_bytes()]);
    assert!(
        e.is_a("Symfony\\Component\\Lock\\Exception\\LockStorageException"),
        "{e:?}"
    );
    assert!(e.message().contains("WRONGTYPE"), "{e:?}");
}

/// A key whose `RedisStore` state is the reserved `__write__` member.
fn write_member_key(resource: &str) -> Key {
    let key = Key::new(resource);
    key.set_state(REDIS_STORE, Value::from("__write__"));
    key
}

/// `testWriteMemberIsNotOwnedByTheKeyThatNamesIt`.
pub fn write_member_is_not_owned_by_the_key_that_names_it(case: &Case) {
    let store = case.store();

    let resource = uniqid(&format!(
        "{METHOD}testWriteMemberIsNotOwnedByTheKeyThatNamesIt"
    ));
    let key1 = Key::new(&resource);
    store.save(&key1).unwrap();

    let key2 = write_member_key(&resource);
    assert!(!store.exists(&key2).unwrap());
}

/// `testWriteMemberDoesNotGrantASecondWriteLock`.
pub fn write_member_does_not_grant_a_second_write_lock(case: &Case) {
    let store = case.store();

    let resource = uniqid(&format!(
        "{METHOD}testWriteMemberDoesNotGrantASecondWriteLock"
    ));
    let key1 = Key::new(&resource);
    store.save(&key1).unwrap();

    let key2 = write_member_key(&resource);
    let e = store.save(&key2).expect_err("LockConflictedException");
    assert!(e.is_conflicted(), "{e:?}");
}

/// `testWriteMemberCannotBeDeletedByAnotherKey`.
pub fn write_member_cannot_be_deleted_by_another_key(case: &Case) {
    let store = case.store();

    let resource = uniqid(&format!(
        "{METHOD}testWriteMemberCannotBeDeletedByAnotherKey"
    ));
    let key1 = Key::new(&resource);
    store.save(&key1).unwrap();

    let key2 = write_member_key(&resource);
    store.delete(&key2).unwrap();

    assert!(store.exists(&key1).unwrap());

    let e = store
        .save_read(&Key::new(&resource))
        .expect_err("LockConflictedException");
    assert!(e.is_conflicted(), "{e:?}");
}

/// `Symfony51Store`: the store of Symfony 5.1, a plain string per lock.
pub struct Symfony51Store {
    redis: RedisConnection,
}

/// `Symfony51Store::save()`'s script.
const SYMFONY51_SAVE: &str = r#"
            if redis.call("GET", KEYS[1]) == ARGV[1] then
                return redis.call("PEXPIRE", KEYS[1], ARGV[2])
            elseif redis.call("SET", KEYS[1], ARGV[1], "NX", "PX", ARGV[2]) then
                return 1
            else
                return 0
            end
        "#;

const SYMFONY51_STORE: &str = "Symfony\\Component\\Lock\\Tests\\Store\\Symfony51Store";

impl Symfony51Store {
    pub fn new(redis: RedisConnection) -> Self {
        Self { redis }
    }

    /// `save($key)`.
    pub fn save(&self, key: &Key) {
        let token = Self::unique_token(key);
        let result = self.evaluate(
            SYMFONY51_SAVE,
            key.resource(),
            vec![token, b"5000".to_vec()],
        );
        assert!(result.is_truthy(), "LockConflictedException");
    }

    /// `exists($key)`.
    pub fn exists(&self, key: &Key) -> bool {
        let value = call(&self.redis, "GET", vec![key.resource().as_bytes().to_vec()]);
        value.identical(&Value::String(Self::unique_token(key).into()))
    }

    fn evaluate(&self, script: &str, resource: &str, args: Vec<Vec<u8>>) -> Value {
        let mut all = vec![resource.as_bytes().to_vec()];
        all.extend(args);
        let command = Command::eval(script, all.clone(), 1);
        match &self.redis {
            RedisConnection::Redis(r) => r.command(&command).unwrap(),
            RedisConnection::Array(array) => {
                let target = array.target(resource.as_bytes()).to_owned();
                array.instance(&target).unwrap().command(&command).unwrap()
            }
            RedisConnection::Cluster(cluster) => cluster.command(&command).unwrap(),
            RedisConnection::Predis(client) => {
                let mut eval = vec![Value::from(script), Value::Int(1)];
                eval.extend(all.into_iter().map(|a| Value::String(a.into())));
                client.call("EVAL", eval).unwrap().to_value()
            }
        }
    }

    fn unique_token(key: &Key) -> Vec<u8> {
        if !key.has_state(SYMFONY51_STORE) {
            let token = php::base64_encode(&php::random_bytes(32));
            key.set_state(SYMFONY51_STORE, Value::from(token));
        }
        key.get_state(SYMFONY51_STORE)
            .and_then(|v| v.to_php_string())
            .map_or_else(Vec::new, |s| s.as_bytes().to_vec())
    }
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
    let store = RedisStore::with_connection(redis).unwrap();
    let key = Key::new(uniqid(&format!(
        "{METHOD}testStoreWorksWhenTheScriptCommandIsNotAvailable"
    )));

    let saved = store.save(&key).and_then(|()| store.exists(&key));
    let deleted = store.delete(&key).and_then(|()| store.exists(&key));
    execute(&(case.connection)(), "ACL", &["DELUSER", &user]);

    assert!(saved.unwrap());
    assert!(!deleted.unwrap());
}
