# php2rs-rustfony-phpunit-bridge

An unofficial Rust port of `symfony/phpunit-bridge`: the parts that are not
PHPUnit's runner. MIT; Symfony source and tests copyright Fabien Potencier.
Not affiliated with or endorsed by Symfony SAS or the PHPUnit project.

- `ClockMock`, `DnsMock` and `ClassExistsMock` replace PHP functions for the
  current thread, not in the namespace of a test class.
- The deprecation handler's configuration, deprecations and their grouping
  work on the deprecations that the caller collects.
- Feature `http-client`: HTTP recordings (`http_recorder`).
- Feature `error-handler`: the deprecations of `DebugClassLoader`.

The ported classes and tests are listed in `parity/classes/symfony/` and
`parity/symfony/` of the
[repository](https://github.com/php2rust/symfony--symfony-rs). The
differences from PHP are in its `docs/differences.md`.
