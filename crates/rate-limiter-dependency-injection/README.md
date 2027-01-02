<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony RateLimiter: RateLimiterBundle

Private workspace crate: a port of `RateLimiterBundle` and
`DefaultLockFactoryPass` of `symfony/rate-limiter` v8.2.3, with
`Resources/config/rate_limiter.php`. MIT; Symfony source and tests
copyright Fabien Potencier. Unofficial, not affiliated with or endorsed by
Symfony.

Upstream ships these files inside symfony/rate-limiter. They are a crate of
their own here because the services hold locks and cache pools: the ports
of symfony/lock and symfony/cache depend on symfony-rate-limiter, and Cargo
refuses that cycle even through optional dependencies.

`services::register_classes()` declares the factories, the builder and the
storages (with their constructors) for the class registry of a container.
