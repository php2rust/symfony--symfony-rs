# Symfony Service Contracts

A port of `symfony/service-contracts` v3.8.1
(`052852a9`). MIT; Symfony source copyright Fabien Potencier. Unofficial,
not affiliated with or endorsed by Symfony.

| Contract | Source | Evidence |
|---|---|---|
| `ResetInterface::reset()` (`&self`: shared services reset through interior mutability) | `ResetInterface.php` | trait only |
| `ShutdownInterface::shutdown()`: `reset(true)`; `ResetInterface::reset()` is `reset(false)` | `ShutdownInterface.php` | trait only |
| `ServiceSubscriberInterface::get_subscribed_services()` | `ServiceSubscriberInterface.php` | trait only |
| `ServiceProviderInterface` (a PSR-11 container with `get_provided_services()`), `ServiceCollectionInterface` (with `count()` and `get_iterator()`) | `ServiceProviderInterface.php`, `ServiceCollectionInterface.php` | traits only |
| `ContainerProviderInterface::get_container()` and the deprecated `ContainerAwareInterface` | `ContainerProviderInterface.php`, `ContainerAwareInterface.php` | traits only |
| `#[Required]` (`priority`) and `#[SubscribedService]` (`key`, `type`, `nullable`, one attribute object or a list): the objects PHP builds | `Attribute/Required.php`, `Attribute/SubscribedService.php` | `tests/main.rs` (recorded by `scripts/record.sh service-contracts-attributes`) |

Each interface's class name is a constant (`RESET_INTERFACE`, …) for the
`instanceof` checks on class metadata. `ServiceLocatorTrait`,
`ServiceMethodsSubscriberTrait` and the deprecated `ServiceSubscriberTrait`
read the container's class metadata, so they are in
`php2rs-rustfony-dependency-injection`. The package has no PHPUnit tests upstream
besides `Test/ServiceLocatorTestCase.php`, ported there.
