<a href="https://php2rust.io"><img src="https://raw.githubusercontent.com/php2rust/.github/main/php2rust.svg" alt="php2rust — PHP to Rust" width="360" height="88"></a>

[Website](https://php2rust.io) · [All projects](https://github.com/php2rust)

_php2rust is an independent project. It is not affiliated with, or endorsed by, the authors of the original PHP software._

# Symfony EventDispatcher Contracts

A port of `symfony/event-dispatcher-contracts`
v3.8.1 (`658e2975`). MIT; Symfony source copyright Fabien Potencier.
Unofficial, not affiliated with or endorsed by Symfony.

| Contract | Source | Evidence |
|---|---|---|
| `Event`: propagation flag, `stopPropagation()`, class `Symfony\Contracts\EventDispatcher\Event` | `Event.php` | Unit tests; used by every symfony-event-dispatcher test |
| `EventDispatcherInterface::dispatch(event, ?name)` | `EventDispatcherInterface.php` | symfony-event-dispatcher |
| PSR-14 `StoppableEventInterface`, folded into `EventObject::is_propagation_stopped()` (default `false`, which dispatches like an object without the interface) | psr/event-dispatcher | symfony-event-dispatcher oracle vectors |

The package has no PHPUnit tests upstream. `EventObject::class()` is the
PHP class name, the default event name.
