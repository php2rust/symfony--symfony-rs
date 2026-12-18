# symfony-redis-messenger

Port of [symfony/redis-messenger](https://github.com/symfony/redis-messenger)
v8.1.15 (`3320a260`): the Redis Streams transport of symfony/messenger.

| PHP | Rust |
| --- | --- |
| `Transport\Connection` | `transport::Connection` (`from_dsn()`, `new()`; `get()`, `ack()`, `reject()`, `add()`, `setup()`, `keepalive()`, `cleanup()`, `get_message_count()`, `find_all()`, `find()`, `close()`) |
| the methods of `Connection` that the receiver and sender call | `ConnectionInterface` (what upstream's tests mock) |
| `\Redis`, `\RedisCluster` | `RedisClient` (the ext-redis methods the transport calls), implemented by `PhpRedis` and `PhpRedisCluster` on symfony-cache's Redis client |
| `\RedisSentinel` | `php_redis::sentinel_master_address()` |
| `RedisReceivedStamp`, `RedisReceiver`, `RedisSender`, `RedisTransport`, `RedisTransportFactory` | the same |
| the exceptions | symfony-messenger's `MessengerException` with upstream's messages; a Redis error is a `RedisException` or `RedisClusterException` |

- A delayed message waits in the `<stream>__queue` sorted set and moves to
  the stream with upstream's Lua script, so a message whose `XADD` fails is
  claimed again after `redeliver_timeout`.
- `persistent_id` and the `ssl` context options are accepted and checked as
  upstream does; the connection is not persistent and TLS uses the system's
  root certificates (symfony-cache's client).
- `Relay\Relay` is not ported: the 29 tests of `RelayExtIntegrationTest`
  stay pending, as the Relay tests of symfony/cache and symfony/lock.

## Tests

`tests/` holds the 133 other upstream tests. The mocks of `\Redis`,
`\RedisCluster`, `Connection` and `SerializerInterface` are in
`tests/support.rs`; a method without a configured return value returns what
PHPUnit generates from its declared type. `RedisExtIntegrationTest` and
`RedisListableIntegrationTest` run against a Redis server
(`MESSENGER_REDIS_DSN`, `REDIS_HOST`, `REDIS_CLUSTER_HOSTS`, and the Sentinel
variables) and skip without one, one test at a time. Upstream's
`time-sensitive` group mocks `sleep()`; here those tests sleep for real.
