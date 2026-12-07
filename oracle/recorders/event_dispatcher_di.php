<?php
// RegisterListenersPass and AddEventAliasesPass vectors
// (scripts/record.sh event-dispatcher-di).
//
// Each case builds a ContainerBuilder, runs AddEventAliasesPass (when the
// case has one) and RegisterListenersPass, and records:
// - "calls": per dispatcher definition, its addListener() calls as
//   [event, service id, method, priority];
// - "tags": per service, its container.hot_path / container.no_preload
//   tags;
// - "parameters": the event_dispatcher.* parameters after the passes;
// or "error": the exception as "Class: message".
//
// The cases cover the listener method built from the event name, the
// subscriber array shapes and priority coercion, event aliases, the
// dispatcher attribute, and the merging of the hot-path and no-preload
// lists. The Rust test (crates/event-dispatcher/tests/register_listeners_pass.rs)
// builds the same containers by case name.
//
// Output: crates/event-dispatcher/tests/data/di_passes.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL & ~E_DEPRECATED & ~E_USER_DEPRECATED & ~E_WARNING);
require __DIR__.'/lib/di_autoload.php';

spl_autoload_register(static function (string $class): void {
    foreach ([
        'Symfony\\Component\\EventDispatcher\\' => '/work/upstream/symfony/event-dispatcher/',
        'Symfony\\Contracts\\EventDispatcher\\' => '/work/upstream/symfony/event-dispatcher-contracts/',
    ] as $prefix => $dir) {
        if (str_starts_with($class, $prefix)) {
            $file = $dir.str_replace('\\', '/', substr($class, \strlen($prefix))).'.php';
            if (is_file($file)) {
                require $file;
            }

            return;
        }
    }
});

use Symfony\Component\DependencyInjection\ContainerBuilder;
use Symfony\Component\EventDispatcher\DependencyInjection\AddEventAliasesPass;
use Symfony\Component\EventDispatcher\DependencyInjection\RegisterListenersPass;
use Symfony\Component\EventDispatcher\EventSubscriberInterface;

/** A subscriber whose getSubscribedEvents() returns Sub::$events. */
abstract class Sub implements EventSubscriberInterface
{
    public static array $events = [];

    public static function getSubscribedEvents(): array
    {
        return static::$events;
    }
}

final class StringShapes extends Sub
{
    public static array $events = [
        'plain' => 'onPlain',
        'pair' => ['onPair', 5],
        'single' => ['onSingle'],
        'numeric' => ['onNumeric', '7'],
        'spaced' => ['onSpaced', ' 12 '],
        'bool' => ['onBool', true],
        'float' => ['onFloat', 2.0],
        'fraction' => ['onFraction', 1.9],
        'exponent' => ['onExponent', '1e2'],
        'list' => [['onFirst', 3], ['onSecond'], ['onThird', '-4']],
        0 => 'onZero',
        'nomethod' => [[]],
        'scalar' => 12,
    ];
}

final class BadPriority extends Sub
{
    public static array $events = ['bad' => ['onBad', 'abc']];
}

final class BadListPriority extends Sub
{
    public static array $events = ['bad' => [['onBad', []]]];
}

final class BadStringListener extends Sub
{
    public static array $events = ['bad' => ['ok', 'yz']];
}

final class BadStringListenerInList extends Sub
{
    public static array $events = ['bad' => [['ok'], 'yz']];
}

final class Aliased extends Sub
{
    public static array $events = ['A\\Event' => 'onA', 'b' => 'onB', 'C\\Event' => 'onC'];
}

$cases = [];

$cases['listener_methods'] = static function (ContainerBuilder $c): void {
    $c->register('event_dispatcher');
    $l = $c->register('l');
    foreach (['kernel.view_2x-foo', "1abc.D\u{e9}f", 'a__b', '_x', "\u{c0}BC", 'foo..bar', 'Foo.BAR', '', '0', 42, 'x-1y'] as $event) {
        $l->addTag('kernel.event_listener', ['event' => $event]);
    }
};

$cases['listener_attributes'] = static function (ContainerBuilder $c): void {
    $c->register('event_dispatcher');
    $c->register('other');
    $c->setAlias('other_alias', 'other');
    $c->register('l')
        ->addTag('kernel.event_listener', ['event' => 'e1', 'method' => 'm1', 'priority' => '3'])
        ->addTag('kernel.event_listener', ['event' => 'e2', 'priority' => null])
        ->addTag('kernel.event_listener', ['event' => 'e3', 'method' => null, 'priority' => 1.5])
        ->addTag('kernel.event_listener', ['event' => 'e4', 'dispatcher' => 'other_alias'])
        ->addTag('kernel.event_listener', ['event' => 'e5', 'dispatcher' => null]);
};

$cases['subscriber_shapes'] = static function (ContainerBuilder $c): void {
    $c->register('event_dispatcher');
    $c->register('s', StringShapes::class)->addTag('kernel.event_subscriber');
};

foreach (['BadPriority', 'BadListPriority', 'BadStringListener', 'BadStringListenerInList'] as $class) {
    $cases['subscriber_'.$class] = static function (ContainerBuilder $c) use ($class): void {
        $c->register('event_dispatcher');
        $c->register('s', $class)->addTag('kernel.event_subscriber');
    };
}

$cases['subscriber_dispatchers'] = static function (ContainerBuilder $c): void {
    $c->register('event_dispatcher');
    $c->register('d1');
    $c->register('d2');
    $c->register('s', StringShapes::class)
        ->addTag('kernel.event_subscriber', ['dispatcher' => 'd2'])
        ->addTag('kernel.event_subscriber', ['dispatcher' => 'd1'])
        ->addTag('kernel.event_subscriber', ['dispatcher' => 'd2'])
        ->addTag('kernel.event_subscriber');
};

$cases['subscriber_aliases'] = static function (ContainerBuilder $c): void {
    $c->register('event_dispatcher');
    $c->setParameter('event_dispatcher.event_aliases', ['A\\Event' => 'b', 'C\\Event' => 7]);
    $c->register('s', Aliased::class)->addTag('kernel.event_subscriber');
};

$cases['missing_dispatcher'] = static function (ContainerBuilder $c): void {
    $c->register('event_dispatcher');
    $c->register('l')->addTag('kernel.event_listener', ['event' => 'e', 'dispatcher' => 'nope']);
};

$cases['alias_dispatcher'] = static function (ContainerBuilder $c): void {
    $c->register('real');
    $c->setAlias('event_dispatcher', 'real');
    $c->register('l')->addTag('kernel.event_listener', ['event' => 'e']);
};

$cases['no_dispatcher'] = static function (ContainerBuilder $c): void {
    $c->register('l')->addTag('kernel.event_listener', ['event' => 'e']);
};

$cases['subscriber_missing_class'] = static function (ContainerBuilder $c): void {
    $c->register('event_dispatcher');
    $c->register('s', 'Missing\\Subscriber')->addTag('kernel.event_subscriber');
};

$cases['subscriber_no_class'] = static function (ContainerBuilder $c): void {
    $c->register('event_dispatcher');
    $c->register('s')->addTag('kernel.event_subscriber');
};

$cases['subscriber_is_interface'] = static function (ContainerBuilder $c): void {
    $c->register('event_dispatcher');
    $c->register('s', EventSubscriberInterface::class)->addTag('kernel.event_subscriber');
};

$cases['hot_path_lists'] = static function (ContainerBuilder $c): void {
    $c->register('event_dispatcher');
    $c->setParameter('event_dispatcher.hot_path_events', ['x' => 'a', 'b']);
    $c->setParameter('event_dispatcher.no_preload_events', ['cold']);
    $c->register('hot')->addTag('kernel.event_listener', ['event' => 'c']);
    $c->register('cold')
        ->addTag('kernel.event_listener', ['event' => 'cold'])
        ->addTag('kernel.event_listener', ['event' => '1']);
    $c->register('mixed')
        ->addTag('kernel.event_listener', ['event' => 'cold'])
        ->addTag('kernel.event_listener', ['event' => 'warm']);
    $c->register('s', StringShapes::class)->addTag('kernel.event_subscriber');
    $c->addCompilerPass(new AddEventAliasesPass(['E' => 'e', 3 => 'three'], ['b', 'c', 1, '1'], ['cold', 1, 'plain']));
};

$cases['aliases_merge'] = static function (ContainerBuilder $c): void {
    $c->setParameter('event_dispatcher.event_aliases', ['A' => 'a', 0 => 'zero', 'B' => 'b']);
    $c->addCompilerPass(new AddEventAliasesPass(['B' => 'bee', 5 => 'five'], [], []));
};

$cases['aliases_not_array'] = static function (ContainerBuilder $c): void {
    $c->setParameter('event_dispatcher.hot_path_events', 'x');
    $c->addCompilerPass(new AddEventAliasesPass([], ['a'], []));
};

$cases['hot_path_not_array'] = static function (ContainerBuilder $c): void {
    $c->register('event_dispatcher');
    $c->setParameter('event_dispatcher.hot_path_events', 'x');
};

$out = [];
foreach ($cases as $name => $build) {
    $c = new ContainerBuilder();
    $build($c);
    $case = ['name' => $name];
    try {
        foreach ($c->getCompilerPassConfig()->getBeforeOptimizationPasses() as $pass) {
            if ($pass instanceof AddEventAliasesPass) {
                $pass->process($c);
            }
        }
        (new RegisterListenersPass())->process($c);

        $calls = [];
        $tags = [];
        foreach ($c->getDefinitions() as $id => $definition) {
            foreach ($definition->getMethodCalls() as [$method, $arguments]) {
                if ('addListener' === $method) {
                    $calls[$id][] = [$arguments[0], (string) $arguments[1][0]->getValues()[0], $arguments[1][1], $arguments[2]];
                }
            }
            foreach (['container.hot_path', 'container.no_preload'] as $tag) {
                if ($definition->hasTag($tag)) {
                    $tags[$id][] = $tag;
                }
            }
        }
        $parameters = [];
        foreach (['event_aliases', 'hot_path_events', 'no_preload_events'] as $p) {
            if ($c->hasParameter('event_dispatcher.'.$p)) {
                $value = $c->getParameter('event_dispatcher.'.$p);
                $pairs = [];
                foreach ($value as $k => $v) {
                    $pairs[] = [$k, $v];
                }
                $parameters[$p] = $pairs;
            }
        }
        $case['calls'] = (object) $calls;
        $case['tags'] = (object) $tags;
        $case['parameters'] = (object) $parameters;
    } catch (\Throwable $e) {
        $case['error'] = $e::class.': '.$e->getMessage();
    }
    $out[] = $case;
}

echo json_encode($out, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_PRESERVE_ZERO_FRACTION | \JSON_THROW_ON_ERROR), "\n";
