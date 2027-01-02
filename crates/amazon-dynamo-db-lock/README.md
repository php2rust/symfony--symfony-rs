<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-amazon-dynamo-db-lock

Port of [symfony/amazon-dynamo-db-lock](https://github.com/symfony/dynamo-db-lock)
v8.2.3 (`810445d2`): the Amazon DynamoDB store of symfony/lock. The split
repository is `symfony/dynamo-db-lock`; its v8.2.3 tree is the same as
`src/Symfony/Component/Lock/Bridge/DynamoDb` of the monorepo at v8.2.3.

The DynamoDB client is the Rust port of async-aws/dynamo-db
([php2rust/async-aws--aws-rs](https://github.com/php2rust/async-aws--aws-rs)).

| PHP | Rust |
| --- | --- |
| `Store\DynamoDbStore` | `DynamoDbStore` (`PersistingStoreInterface`: `save()`, `delete()`, `exists()`, `put_off_expiration()`; `create_table()`) |
| `new DynamoDbStore(DynamoDbClient\|string $clientOrDsn, array $options, int $initialTtl)` | `DynamoDbStore::new(ClientOrDsn, &PhpArray, Option<SharedHttpClient>, i64)`: the `http_client` option, an object, is the third argument |
| the async-aws exceptions the store lets through | symfony-lock `Exception`s of class `Other`, with the async-aws class name, message, code and parent classes |
| `assertEquals()` on two stores | `PartialEq`: the same client configuration and HTTP client, and the same table, attribute, capacity and TTL settings |

- symfony/lock's `StoreFactory` cannot make this store from a `dynamodb://`
  DSN (symfony-lock does not depend on this crate): it still throws the
  "missing class" `LogicException`. Build the store with
  `DynamoDbStore::new`.

## Tests

`tests/store/dynamo_db_store_test.rs` holds the 18 unit tests;
`testOptionsAreNotExposedInTrace` is n/a (Rust errors keep no call
arguments or traces). `tests/functional/store/dynamo_db_store_test.rs` runs
the 5 `AbstractStoreTestCase` tests (symfony-lock's
`tests/abstract_store_test_case.rs`) against a DynamoDB server at
`LOCK_DYNAMODB_DSN`, and skips without it, as upstream.
