<?php
// What PhpDumper keeps of a compiled container and what it refuses, and
// how a container loaded from the dump runs (scripts/record.sh
// di-dumped-container), for ContainerBuilder::dump() and
// DumpedContainer::load().
//
// "refused": for each container, what dump() throws ([class, message]),
// or null when it dumps. "loaded": what two containers loaded from one
// dump answer, step by step: synthetic services and `kernel`, env vars
// read when a service is created, reset(), and services and parameters
// set in one container only.
//
// Output: crates/dependency-injection/tests/data/dumped_container.json

namespace Fixture {
    class Foo
    {
        public array $args;
        public array $calls = [];
        public mixed $bar = null;
        public bool $changed = false;

        public function __construct(mixed ...$args)
        {
            $this->args = $args;
        }

        public function setBar(mixed $bar): void
        {
            $this->calls[] = $bar;
        }

        public static function create(mixed ...$args): self
        {
            return new self(...$args);
        }

        public static function configure(self $foo): void
        {
        }
    }

    enum Suit
    {
        case Hearts;
    }
}

namespace {
    use Fixture\Foo;
    use Symfony\Component\DependencyInjection\Alias;
    use Symfony\Component\DependencyInjection\Argument\AbstractArgument;
    use Symfony\Component\DependencyInjection\Argument\IteratorArgument;
    use Symfony\Component\DependencyInjection\Argument\ServiceClosureArgument;
    use Symfony\Component\DependencyInjection\Container;
    use Symfony\Component\DependencyInjection\ContainerBuilder;
    use Symfony\Component\DependencyInjection\Definition;
    use Symfony\Component\DependencyInjection\Dumper\PhpDumper;
    use Symfony\Component\DependencyInjection\Reference;
    use Symfony\Component\ExpressionLanguage\Expression;

    require '/demo/vendor/autoload.php';

    $failure = static fn (Throwable $e): array => [$e::class, $e->getMessage()];
    $foo = static fn (ContainerBuilder $c, string $id = 'foo'): Definition => $c->register($id, Foo::class)->setPublic(true);

    // ----- what dump() refuses -----

    $refused = [
        'nothing' => static fn ($c) => $foo($c),
        'object argument' => static fn ($c) => $foo($c)->addArgument(new stdClass()),
        'closure argument' => static fn ($c) => $foo($c)->addArgument(static fn () => 1),
        'object in an array' => static fn ($c) => $foo($c)->addArgument(['a' => ['b' => new ArrayObject()]]),
        'resource argument' => static fn ($c) => $foo($c)->addArgument(\STDERR),
        'object property' => static fn ($c) => $foo($c)->setProperty('bar', new stdClass()),
        'object in a method call' => static fn ($c) => $foo($c)->addMethodCall('setBar', [new stdClass()]),
        'object in an iterator' => static fn ($c) => $foo($c)->addArgument(new IteratorArgument([new stdClass()])),
        'object in a service closure' => static fn ($c) => $foo($c)->addArgument(new ServiceClosureArgument(new stdClass())),
        'object in an inline definition' => static fn ($c) => $foo($c)->addArgument(new Definition(Foo::class, [new stdClass()])),
        'object in a private service in use' => static function ($c) use ($foo): void {
            $c->register('bar', Foo::class)->addArgument(new stdClass());
            $foo($c)->addArgument(new Reference('bar'));
        },
        'object in a removed service' => static function ($c) use ($foo): void {
            $c->register('bar', Foo::class)->addArgument(new stdClass());
            $foo($c);
        },
        'object in a synthetic service' => static fn ($c) => $foo($c)->setSynthetic(true)->addArgument(new stdClass()),
        'object in a service with an error' => static fn ($c) => $foo($c)->addArgument(new stdClass())->addError('broken'),
        'object in a factory' => static fn ($c) => $foo($c)->setFactory([new Definition(Foo::class, [new stdClass()]), 'create']),
        'object in a configurator' => static fn ($c) => $foo($c)->setConfigurator([new Definition(Foo::class, [new stdClass()]), 'configure']),
        'abstract argument' => static fn ($c) => $foo($c)->addArgument(new AbstractArgument('set by a pass')),
        'enum argument' => static fn ($c) => $foo($c)->addArgument(Fixture\Suit::Hearts),
        'method call of an inline argument' => static fn ($c) => $foo($c)->addArgument((new Definition(Foo::class))->addMethodCall('setBar', [1])),
        'method call in a service closure' => static fn ($c) => $foo($c)->addArgument(new ServiceClosureArgument((new Definition(Foo::class))->addMethodCall('setBar', [1]))),
        'property in an iterator' => static fn ($c) => $foo($c)->addArgument(new IteratorArgument([(new Definition(Foo::class))->setProperty('bar', 1)])),
        'configurator in a service closure' => static fn ($c) => $foo($c)->addArgument(new ServiceClosureArgument((new Definition(Foo::class))->setConfigurator([Foo::class, 'configure']))),
        'method call below a service closure' => static fn ($c) => $foo($c)->addArgument(new ServiceClosureArgument(new Definition(Foo::class, [(new Definition(Foo::class))->addMethodCall('setBar', [1])]))),
        'unused env' => static function ($c) use ($foo): void {
            $c->getParameterBag()->get('env(UNUSED_A)');
            $c->getParameterBag()->get('env(int:UNUSED_B)');
            $foo($c);
        },
        'env used by a removed service' => static function ($c) use ($foo): void {
            $c->register('bar', Foo::class)->addArgument('%env(UNUSED_A)%');
            $foo($c);
        },
        'object in a parameter' => static fn ($c) => $c->setParameter('p', ['a' => new stdClass()]),
        'closure in a parameter' => static fn ($c) => $c->setParameter('p', ['a' => static fn () => 1]),
        'reference in a parameter' => static fn ($c) => $c->setParameter('p', ['a' => ['b' => new Reference('foo')]]),
        'definition in a parameter' => static fn ($c) => $c->setParameter('p', [new Definition(Foo::class)]),
        'iterator in a parameter' => static fn ($c) => $c->setParameter('p', ['a' => new IteratorArgument([])]),
        'expression in a parameter' => static fn ($c) => $c->setParameter('p', ['a' => new Expression('1 + 1')]),
        'abstract argument in a parameter' => static fn ($c) => $c->setParameter('p', ['a' => new AbstractArgument('set by a pass')]),
        'enum in a parameter' => static fn ($c) => $c->setParameter('p', ['a' => Fixture\Suit::Hearts]),
        'env in a parameter name' => static fn ($c) => $c->setParameter('p.'.$c->getParameterBag()->get('env(NAME)'), 1),
    ];

    $out = ['refused' => [], 'loaded' => []];
    try {
        (new PhpDumper(new ContainerBuilder()))->dump();
        $out['refused']['uncompiled'] = null;
    } catch (Throwable $e) {
        $out['refused']['uncompiled'] = $failure($e);
    }
    $n = 0;
    foreach ($refused as $name => $configure) {
        $container = new ContainerBuilder();
        $configure($container);
        try {
            $container->compile();
        } catch (Throwable $e) {
            $out['refused'][$name] = ['compile', ...$failure($e)];
            continue;
        }
        try {
            $code = (new PhpDumper($container))->dump(['class' => $class = 'Refused'.++$n]);
            $out['refused'][$name] = null;
        } catch (Throwable $e) {
            $out['refused'][$name] = $failure($e);
            continue;
        }
        if (str_ends_with($name, 'in a parameter')) {
            // PHP writes it with var_export(): does it come back?
            try {
                eval('?>'.$code);
                $value = (new $class())->getParameter('p')['a'];
                $out['refused'][$name] = ['loaded', get_debug_type($value)];
            } catch (Throwable $e) {
                $out['refused'][$name] = ['load', ...$failure($e)];
            }
        }
    }

    // ----- how a loaded container runs -----

    $container = new ContainerBuilder();
    $container->setParameter('plain', 'p');
    $container->setParameter('dsn', 'dsn:%env(DUMPED_DSN)%');
    $container->register('kernel', Foo::class)->setSynthetic(true)->setPublic(true);
    $container->register('request', Foo::class)->setSynthetic(true)->setPublic(true);
    $foo($container)->setArguments(['%env(DUMPED_DSN)%', '%dsn%', new Reference('private'), new Reference('kernel')]);
    $container->register('private', Foo::class);
    $foo($container, 'shares_private')->setArguments([new Reference('private')]);
    $foo($container, 'not_shared')->setShared(false);
    $container->setAlias('foo_alias', new Alias('foo', true));
    $container->compile();

    $_ENV['DUMPED_DSN'] = 'at the dump';
    eval('?>'.(new PhpDumper($container))->dump(['class' => 'DumpedFixtureContainer']));

    $steps = [];
    $try = static function (string $step, callable $do) use (&$steps, $failure): void {
        try {
            $steps[] = [$step, $do()];
        } catch (Throwable $e) {
            $steps[] = [$step, $failure($e)];
        }
    };

    $_ENV['DUMPED_DSN'] = 'one';
    $one = new DumpedFixtureContainer();
    $try('one is compiled', static fn () => $one->isCompiled());
    $try('one has request', static fn () => $one->has('request'));
    $try('one gets request', static fn () => $one->get('request')->args);
    $try('one initialized foo', static fn () => $one->initialized('foo'));
    $try('one removed private', static fn () => isset($one->getRemovedIds()['private']));
    $try('one gets private', static fn () => $one->get('private'));
    $one->set('kernel', new Foo('kernel one'));
    $one->set('request', new Foo('request one'));
    $try('one gets request when set', static fn () => $one->get('request')->args);
    $try('one foo envs', static fn () => \array_slice($one->get('foo')->args, 0, 2));
    $try('one foo kernel', static fn () => $one->get('foo')->args[3]->args);
    $try('one initialized foo_alias', static fn () => $one->initialized('foo_alias'));
    $try('one shares private', static fn () => $one->get('foo')->args[2] === $one->get('shares_private')->args[0]);
    $try('one not_shared twice', static fn () => $one->get('not_shared') === $one->get('not_shared'));
    $try('one sets foo', static function () use ($one) {
        $one->set('foo', new Foo());
    });
    $try('one sets unknown', static function () use ($one) {
        $one->set('unknown', new Foo('unknown one'));
    });
    $one->get('foo')->changed = true;

    $_ENV['DUMPED_DSN'] = 'two';
    $two = new DumpedFixtureContainer();
    $try('two initialized foo', static fn () => $two->initialized('foo'));
    $try('two has unknown', static fn () => $two->has('unknown'));
    $try('two gets kernel', static fn () => $two->get('kernel')->args);
    $try('two gets kernel or null', static fn () => $two->get('kernel', ContainerBuilder::NULL_ON_INVALID_REFERENCE));
    $try('two foo without kernel', static fn () => $two->get('foo')->args);
    $two->set('kernel', new Foo('kernel two'));
    $try('two foo envs', static fn () => \array_slice($two->get('foo')->args, 0, 2));
    $try('two foo kernel', static fn () => $two->get('foo')->args[3]->args);
    $try('two foo changed', static fn () => $two->get('foo')->changed);
    $try('two dsn', static fn () => $two->getParameter('dsn'));
    $try('two sets a parameter', static function () use ($two) {
        $two->setParameter('plain', 'changed');
    });
    $try('one foo envs after two', static fn () => \array_slice($one->get('foo')->args, 0, 2));

    $one->reset();
    $try('one initialized foo after reset', static fn () => $one->initialized('foo'));
    $try('one has unknown after reset', static fn () => $one->has('unknown'));
    $try('one gets kernel after reset', static fn () => $one->get('kernel')->args);
    $one->set('kernel', new Foo('kernel one again'));
    $_ENV['DUMPED_DSN'] = 'three';
    $try('one foo envs after reset', static fn () => \array_slice($one->get('foo')->args, 0, 2));
    $try('one foo kernel after reset', static fn () => $one->get('foo')->args[3]->args);
    $try('one foo changed after reset', static fn () => $one->get('foo')->changed);
    $try('two initialized foo after one reset', static fn () => $two->initialized('foo'));
    $out['loaded'] = $steps;

    echo json_encode($out, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_THROW_ON_ERROR), "\n";
}
