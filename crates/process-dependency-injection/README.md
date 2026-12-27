# Symfony Process: ProcessBundle

Private workspace crate: a port of `ProcessBundle` of `symfony/process`
v8.2.2 with its `Resources/config/process.php`. MIT; Symfony source and
tests copyright Fabien Potencier. Unofficial, not affiliated with or
endorsed by Symfony.

Upstream ships these files inside symfony/process. They are a crate of
their own here because symfony-dependency-injection depends on
symfony-config, which depends on symfony-yaml, whose `lint:yaml` command
depends on symfony-console and so on symfony-process: Cargo refuses that
cycle even through optional dependencies.

`services::register_classes()` declares the message handler (with its
constructor) for the class registry of a container.
