<?php
// ContainerBuilder::get() creating services (scripts/record.sh
// di-create-service): constructors, named arguments, factories (static,
// service and function), properties, method calls and withers,
// configurators, sharing, inline definitions, circular references,
// eviction after a failed setup, deprecated classes, and the errors.
//
// The fixture classes log what happens to them in order ("new Foo#1",
// "call Foo#1->setBar", "configure Foo#1", ...); each object carries its
// number ("n"), its constructor arguments ("args") and what its methods
// saw. For each scenario: what each get() returned (an object as its
// class and public properties, objects inside as "Class#n") or threw, the
// log, and the deprecations.
//
// Output: crates/dependency-injection/tests/data/create_service.json

namespace Fixture {
    class Log
    {
        public static array $events = [];
        public static int $count = 0;

        public static function reset(): void
        {
            self::$events = [];
            self::$count = 0;
        }
    }

    class Foo
    {
        public int $n;
        public array $args;
        public array $seen = [];

        public function __construct(mixed ...$args)
        {
            $this->n = ++Log::$count;
            $this->args = $args;
            Log::$events[] = 'new Foo#'.$this->n;
        }

        public static function create(mixed ...$args): self
        {
            Log::$events[] = 'static Foo::create';

            return new self(...$args);
        }

        public function setBar(mixed ...$args): void
        {
            Log::$events[] = 'call Foo#'.$this->n.'->setBar';
            $this->seen[] = ['setBar', $args, isset($this->p) ? $this->p : null];
        }

        public function withBar(mixed ...$args): static
        {
            Log::$events[] = 'call Foo#'.$this->n.'->withBar';
            $clone = clone $this;
            $clone->n = ++Log::$count;
            $clone->seen[] = ['withBar', $args, null];
            Log::$events[] = 'clone Foo#'.$this->n.' as Foo#'.$clone->n;

            return $clone;
        }

        public function fail(): void
        {
            Log::$events[] = 'call Foo#'.$this->n.'->fail';
            throw new \RuntimeException('Foo#'.$this->n.' failed.');
        }
    }

    class Named
    {
        public int $n;
        public array $args;

        public function __construct(mixed $a = 'A', mixed $b = 'B', mixed $c = 'C')
        {
            $this->n = ++Log::$count;
            $this->args = ['a' => $a, 'b' => $b, 'c' => $c];
            Log::$events[] = 'new Named#'.$this->n;
        }
    }

    class NoConstructor
    {
        public string $kind = 'none';
    }

    class FooFactory
    {
        public int $n;

        public function __construct()
        {
            $this->n = ++Log::$count;
            Log::$events[] = 'new FooFactory#'.$this->n;
        }

        public function make(mixed ...$args): Foo
        {
            Log::$events[] = 'call FooFactory#'.$this->n.'->make';

            return new Foo(...$args);
        }
    }

    class Configurator
    {
        public int $n;

        public function __construct()
        {
            $this->n = ++Log::$count;
            Log::$events[] = 'new Configurator#'.$this->n;
        }

        public function configure(object $service): void
        {
            Log::$events[] = 'configure '.(new \ReflectionClass($service))->getShortName().'#'.$service->n;
            $service->seen[] = ['configured', [], null];
        }

        public static function configureStatic(object $service): void
        {
            Log::$events[] = 'configureStatic '.(new \ReflectionClass($service))->getShortName().'#'.$service->n;
        }
    }

// Unindented: upstream looks for a line " * @deprecated " in the doc comment.
/**
 * @deprecated since 1.0
 */
    class Old
    {
        public int $n;

        public function __construct()
        {
            $this->n = ++Log::$count;
            Log::$events[] = 'new Old#'.$this->n;
        }

        public static function create(): Foo
        {
            return new Foo();
        }
    }

    function make_foo(mixed ...$args): Foo
    {
        Log::$events[] = 'function make_foo';

        return new Foo(...$args);
    }
}

namespace {
    ini_set('display_errors', 'stderr');
    error_reporting(E_ALL);
    require __DIR__.'/lib/di_autoload.php';

    use Fixture\Log;
    use Symfony\Component\DependencyInjection\ContainerBuilder;
    use Symfony\Component\DependencyInjection\ContainerInterface;
    use Symfony\Component\DependencyInjection\Definition;
    use Symfony\Component\DependencyInjection\Reference;

    $deprecations = [];
    set_error_handler(function (int $type, string $message) use (&$deprecations): bool {
        if (E_USER_DEPRECATED === $type) {
            $deprecations[] = $message;

            return true;
        }

        return false;
    });

    function describe(mixed $value, int $depth = 0): mixed
    {
        if (is_object($value)) {
            $short = (new \ReflectionClass($value))->getShortName();
            if ($depth > 0) {
                return isset($value->n) ? $short.'#'.$value->n : $short;
            }
            $props = [];
            foreach (get_object_vars($value) as $k => $v) {
                $props[] = [$k, describe($v, $depth + 1)];
            }

            return ['class' => $value::class, 'props' => $props];
        }
        if (is_array($value)) {
            $out = [];
            foreach ($value as $k => $v) {
                $out[] = [$k, describe($v, $depth + 1)];
            }

            return ['array' => $out];
        }

        return $value;
    }

    // name => [function(ContainerBuilder): void, ids to get in order]
    $scenarios = [
        'constructor' => [function (ContainerBuilder $c) {
            $c->setParameter('p', 'P');
            $c->register('bar', 'stdClass');
            $c->register('foo', Fixture\Foo::class)->setArguments([1, '%p%', new Reference('bar'), '%%escaped']);
        }, ['foo', 'foo', 'bar']],
        'non_shared' => [function (ContainerBuilder $c) {
            $c->register('foo', Fixture\Foo::class)->setShared(false);
        }, ['foo', 'foo']],
        'named' => [function (ContainerBuilder $c) {
            $c->register('named', Fixture\Named::class)->setArguments(['$c' => 3, '$a' => 1]);
            $c->register('positional_then_named', Fixture\Named::class)->setArguments([1, '$c' => 3]);
        }, ['named', 'positional_then_named']],
        'class_parameter' => [function (ContainerBuilder $c) {
            $c->setParameter('class', Fixture\Foo::class);
            $c->register('foo', '%class%')->setArguments(['x']);
        }, ['foo']],
        'no_constructor' => [function (ContainerBuilder $c) {
            $c->register('none', Fixture\NoConstructor::class)->setArguments(['ignored']);
            $c->register('std', 'stdClass');
        }, ['none', 'std']],
        'unknown_class' => [function (ContainerBuilder $c) {
            $c->register('nope', 'Fixture\\Nope');
        }, ['nope']],
        'properties_calls_configurator' => [function (ContainerBuilder $c) {
            $c->register('configurator', Fixture\Configurator::class);
            $c->register('foo', Fixture\Foo::class)
                ->setProperty('p', 'P1')
                ->setProperty('q', new Reference('configurator'))
                ->addMethodCall('setBar', ['%%x', new Reference('configurator')])
                ->addMethodCall('setBar', [2])
                ->setConfigurator([new Reference('configurator'), 'configure']);
        }, ['foo', 'configurator']],
        'static_configurator' => [function (ContainerBuilder $c) {
            $c->register('foo', Fixture\Foo::class)->setConfigurator([Fixture\Configurator::class, 'configureStatic']);
        }, ['foo']],
        'inline_configurator' => [function (ContainerBuilder $c) {
            $c->register('foo', Fixture\Foo::class)->setConfigurator([new Definition(Fixture\Configurator::class), 'configure']);
        }, ['foo']],
        'not_callable_configurator' => [function (ContainerBuilder $c) {
            $c->register('foo', Fixture\Foo::class)->setConfigurator([new Reference('configurator'), 'nope']);
            $c->register('configurator', Fixture\Configurator::class);
        }, ['foo', 'foo']],
        'wither' => [function (ContainerBuilder $c) {
            $c->register('foo', Fixture\Foo::class)
                ->addMethodCall('setBar', [1])
                ->addMethodCall('withBar', [2], true)
                ->addMethodCall('setBar', [3])
                ->addMethodCall('withBar', [4], true);
        }, ['foo', 'foo']],
        'factory_static' => [function (ContainerBuilder $c) {
            $c->register('foo', Fixture\Foo::class)->setFactory([Fixture\Foo::class, 'create'])->setArguments([1, 2]);
        }, ['foo']],
        'factory_service' => [function (ContainerBuilder $c) {
            $c->register('factory', Fixture\FooFactory::class);
            $c->register('foo', Fixture\Foo::class)->setFactory([new Reference('factory'), 'make'])->setArguments(['a']);
            $c->register('foo2', Fixture\Foo::class)->setFactory([new Reference('factory'), 'make'])->setArguments(['b']);
        }, ['foo', 'foo2', 'factory']],
        'factory_inline' => [function (ContainerBuilder $c) {
            $c->register('foo', Fixture\Foo::class)->setFactory([new Definition(Fixture\FooFactory::class), 'make']);
        }, ['foo']],
        'factory_function' => [function (ContainerBuilder $c) {
            $c->register('foo', Fixture\Foo::class)->setFactory('Fixture\\make_foo')->setArguments(['f']);
        }, ['foo']],
        'factory_named' => [function (ContainerBuilder $c) {
            $c->register('named', Fixture\Named::class)->setFactory([Fixture\FooFactory::class, 'nope']);
        }, ['named']],
        'factory_invalid' => [function (ContainerBuilder $c) {
            $c->register('foo', Fixture\Foo::class)->setFactory([new Reference('missing'), 'make']);
        }, ['foo']],
        'method_call_fails' => [function (ContainerBuilder $c) {
            $c->register('foo', Fixture\Foo::class)->addMethodCall('setBar', [1])->addMethodCall('fail');
        }, ['foo', 'foo']],
        'method_call_undefined' => [function (ContainerBuilder $c) {
            $c->register('foo', Fixture\Foo::class)->addMethodCall('nope');
        }, ['foo']],
        'wither_fails' => [function (ContainerBuilder $c) {
            $c->register('foo', Fixture\Foo::class)->addMethodCall('withBar', [1], true)->addMethodCall('fail');
        }, ['foo', 'foo']],
        'conditional_call' => [function (ContainerBuilder $c) {
            $c->register('bar', 'stdClass');
            $c->register('foo', Fixture\Foo::class)
                ->addMethodCall('setBar', [new Reference('missing', ContainerInterface::IGNORE_ON_INVALID_REFERENCE)])
                ->addMethodCall('setBar', [new Reference('bar', ContainerInterface::IGNORE_ON_UNINITIALIZED_REFERENCE)])
                ->addMethodCall('setBar', [new Reference('missing', ContainerInterface::NULL_ON_INVALID_REFERENCE)]);
        }, ['foo', 'bar', 'foo']],
        'inline_shared' => [function (ContainerBuilder $c) {
            $inline = new Definition(Fixture\Foo::class);
            $c->register('foo', Fixture\Foo::class)->setArguments([$inline, $inline, new Definition(Fixture\Foo::class)]);
        }, ['foo']],
        'setter_cycle' => [function (ContainerBuilder $c) {
            $c->register('a', Fixture\Foo::class)->addMethodCall('setBar', [new Reference('b')]);
            $c->register('b', Fixture\Foo::class)->addMethodCall('setBar', [new Reference('a')]);
        }, ['a', 'b']],
        'constructor_cycle' => [function (ContainerBuilder $c) {
            $c->register('a', Fixture\Foo::class)->setArguments([new Reference('b')]);
            $c->register('b', Fixture\Foo::class)->setArguments([new Reference('a')]);
        }, ['a']],
        'self_reference' => [function (ContainerBuilder $c) {
            $c->register('a', Fixture\Foo::class)->setArguments([new Reference('a')]);
        }, ['a']],
        'deprecated_class' => [function (ContainerBuilder $c) {
            $c->register('old', Fixture\Old::class);
            $c->register('old_deprecated', Fixture\Old::class)->setDeprecated('acme', '1.0', 'The "%service_id%" service is deprecated.');
            $c->register('from_old', Fixture\Foo::class)->setFactory([Fixture\Old::class, 'create']);
        }, ['old', 'old_deprecated', 'from_old']],
        'synthetic' => [function (ContainerBuilder $c) {
            $c->register('s')->setSynthetic(true);
        }, ['s']],
        'alias' => [function (ContainerBuilder $c) {
            $c->register('foo', Fixture\Foo::class);
            $c->setAlias('alias', 'foo');
        }, ['alias', 'foo']],
        'argument_array' => [function (ContainerBuilder $c) {
            $c->register('bar', 'stdClass');
            $c->register('foo', Fixture\Foo::class)->setArguments([['k' => new Reference('bar'), 'l' => [new Reference('bar')]]]);
        }, ['foo']],
    ];

    $out = [];
    foreach ($scenarios as $name => [$build, $ids]) {
        Log::reset();
        $deprecations = [];
        $container = new ContainerBuilder();
        $build($container);
        $gets = [];
        foreach ($ids as $id) {
            try {
                $gets[] = ['id' => $id, 'value' => describe($container->get($id))];
            } catch (\Throwable $e) {
                $gets[] = ['id' => $id, 'error' => sprintf('%s: %s', $e::class, $e->getMessage())];
            }
        }
        $initialized = [];
        foreach (array_keys($container->getDefinitions()) as $id) {
            if ('service_container' !== $id && $container->initialized($id)) {
                $initialized[] = $id;
            }
        }
        $out[] = ['name' => $name, 'gets' => $gets, 'log' => Log::$events, 'deprecations' => $deprecations, 'initialized' => $initialized];
    }

    echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
}
