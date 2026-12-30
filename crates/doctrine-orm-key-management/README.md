<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# symfony-doctrine-orm-key-management

Port of `symfony/doctrine-orm-key-management` v8.2.1 (`4503fa6c`): encrypted columns and
blind indexes of entities, on the port of doctrine/orm.

MIT; Symfony source and tests copyright Fabien Potencier. No PHP source
code is used. Unofficial, not affiliated with or endorsed by Symfony or PHP.

- `Encrypted` marks a column that is encrypted at rest, and `BlindIndexed` a column
  that has the search tag of another one. Both convert to a mapping attribute of the
  ORM port.
- `event_listener::EncryptedColumnListener` gives the columns their types, and
  `event_listener::BlindIndexListener` writes the tags on flush.
- `DataKeyStoreSchemaListener` adds the table of the data key store to the schema.
- `dependency_injection` has the compiler passes, `ConfigureEncryptedColumns` and the
  constructors of the services. `register_classes()` takes the function that reads an
  entity manager of the application's container.

The entities of the tests are recorded from PHP
(`scripts/record.sh doctrine-orm-key-management-fixtures`).

Tests: `cargo test -p symfony-doctrine-orm-key-management` (SQLite). One test is
`pending`: it needs doctrine/orm 3.9.
