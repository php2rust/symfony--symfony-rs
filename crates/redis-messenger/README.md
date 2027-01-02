<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-redis-messenger

Port of [symfony/redis-messenger](https://github.com/symfony/redis-messenger)
v8.2.3 (`3244cc67`): the Redis Streams transport of symfony/messenger.

| PHP | Rust |
| --- | --- |
| `Transport\Connection` | `transport::Connection` (`from_dsn()`, `new()`; `get()`, `ack()`, `reject()`, `add()`, `add_batch()`, `setup()`, `keepalive()`, `cleanup()`, `get_message_count()`, `find_all()`, `find_all_in_batches()`, `find()`, `close()`) |
| the methods of `Connection` that the receiver and sender call | `ConnectionInterface` (what upstream's tests mock) |
| `\Redis`, `\RedisCluster` | `RedisClient` (the ext-redis methods the transport calls), implemented by `PhpRedis` and `PhpRedisCluster` on symfony-cache's Redis client |
| `\RedisSentinel` | `php_redis::sentinel_master_address()` |
| `RedisReceivedStamp`, `RedisReceiver`, `RedisSender`, `RedisTransport`, `RedisTransportFactory` | the same |
| the exceptions | symfony-messenger's `MessengerException` with upstream's messages; a Redis error is a `RedisException` or `RedisClusterException` |

- A delayed message waits in the `<stream>__queue` sorted set and moves to
  the stream with upstream's Lua script, so a message whose `XADD` fails is
  claimed again after `redeliver_timeout`.
- `persistent_id` and the `ssl` context options are accepted and checked as
  upstream does; the connection is not persistent. symfony-cache's client
  gives `cafile`, `local_cert`, `local_pk`, `verify_peer` and
  `verify_peer_name` to the TLS connection, and refuses the other options.
- `Relay\Relay` is not ported: the 33 tests of `RelayExtIntegrationTest`
  are n/a, as the Relay tests of symfony/cache and symfony/lock.

The feature `dependency-injection` has
`dependency_injection::register_classes()`, which gives the constructor of
the transport factory to a container.

## Tests

`tests/` holds the other upstream tests. The mocks of `\Redis`,
`\RedisCluster`, `Connection` and `SerializerInterface` are in
`tests/support.rs`; a method without a configured return value returns what
PHPUnit generates from its declared type. `RedisExtIntegrationTest` and
`RedisListableIntegrationTest` run against a Redis server
(`MESSENGER_REDIS_DSN`, `REDIS_HOST`, `REDIS_CLUSTER_HOSTS`, and the Sentinel
variables) and skip without one, one test at a time. Upstream's
`time-sensitive` group mocks `sleep()`; here those tests sleep for real.
