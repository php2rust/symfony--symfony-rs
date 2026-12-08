# Symfony TwigBundle

Private workspace crate: a port of `symfony/twig-bundle` v8.1.9
(`127b678d`), grown one part at a time: so far the bundle's service files.
MIT; Symfony source and tests copyright Fabien Potencier. Unofficial, not
affiliated with or endorsed by Symfony.

The bundle wires Twig's classes into the container by name; it runs no
template, so this crate needs no Twig port. It works on
symfony-dependency-injection's `ContainerBuilder`.

## The service files

Each `Resources/config/*.php` file is embedded under
`vendor://symfony/twig-bundle/Resources/config` with its Rust port, which
the `PhpFileLoader` that loads the file runs (`resources::config::
php_files()`). None of the six files asks PHP about the install.

| Contract | Source | Evidence |
|---|---|---|
| The six service files (`console.php`, `form.php`, `importmap.php`, `mailer.php`, `twig.php`, `validator.php`): each loaded into an empty container leaves upstream's definitions (class, flags, factory, configurator, arguments, method calls, tags, decoration), aliases and parameters, in upstream's order; `twig.php`'s `container.preload` classes | `Resources/config/*.php` | 6 recorded containers |

The recorded containers come from PHP (`scripts/record.sh
twig-bundle-services`, `tests/data/services.json`). The replay compares
only what PHP recorded, with framework-bundle's dump helpers.

## Not ported yet

`Configuration`, `TwigExtension`, the compiler passes,
`EnvironmentConfigurator`, `TwigBundle::build()`, `TemplateIterator` and
the cache warmer.
