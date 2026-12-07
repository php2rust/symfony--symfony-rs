<?php
// ContainerBuilder::hash() vectors (scripts/record.sh di-hash): the
// serialized form and the hash of definitions, references, aliases and
// arguments, whose __serialize() methods leave default values out.
//
// Output: crates/dependency-injection/tests/data/hash.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL & ~E_DEPRECATED & ~E_USER_DEPRECATED);
require __DIR__.'/lib/di_autoload.php';

use Symfony\Component\DependencyInjection\Alias;
use Symfony\Component\DependencyInjection\Argument\AbstractArgument;
use Symfony\Component\DependencyInjection\Argument\BoundArgument;
use Symfony\Component\DependencyInjection\Argument\IteratorArgument;
use Symfony\Component\DependencyInjection\Argument\ServiceClosureArgument;
use Symfony\Component\DependencyInjection\Argument\ServiceLocatorArgument;
use Symfony\Component\DependencyInjection\Argument\TaggedIteratorArgument;
use Symfony\Component\DependencyInjection\ChildDefinition;
use Symfony\Component\DependencyInjection\ContainerBuilder;
use Symfony\Component\DependencyInjection\ContainerInterface;
use Symfony\Component\DependencyInjection\Definition;
use Symfony\Component\DependencyInjection\Reference;
use Symfony\Component\DependencyInjection\TypedReference;

$cases = [];

$cases['empty_definition'] = new Definition();
$cases['locator'] = (new Definition('Symfony\Component\DependencyInjection\ServiceLocator'))
    ->addArgument([])
    ->addTag('container.service_locator');
$cases['locator_with_refs'] = (new Definition('Symfony\Component\DependencyInjection\ServiceLocator'))
    ->addArgument(['a' => new ServiceClosureArgument(new TypedReference('a', 'A')), 'b' => new ServiceClosureArgument(new Reference('.b.lazy'))])
    ->addTag('container.service_locator');
$full = (new Definition('Foo', ['x', new Reference('bar', ContainerInterface::IGNORE_ON_INVALID_REFERENCE)]))
    ->setPublic(true)
    ->setShared(false)
    ->setLazy(true)
    ->setAutowired(true)
    ->setAutoconfigured(true)
    ->setAbstract(true)
    ->setSynthetic(true)
    ->setFile('/f.php')
    ->setFactory(['Foo', 'create'])
    ->setConfigurator([new Reference('cfg'), 'configure'])
    ->setProperty('p', 1)
    ->addMethodCall('setX', [new TypedReference('x', 'X', ContainerInterface::NULL_ON_INVALID_REFERENCE, 'x')])
    ->addTag('t', ['a' => 1])
    ->setDecoratedService('inner', 'inner.new', 5)
    ->setDeprecated('p', '1.0', 'gone %service_id%')
    ->addError('broken');
$cases['full_definition'] = $full;
$child = new ChildDefinition('parent');
$child->setClass('Child')->replaceArgument(0, 'a');
$cases['child_definition'] = $child;
$cases['private_false_definition'] = (new Definition('Foo'))->setPublic(false)->setShared(true);
$cases['references'] = [
    new Reference('a'),
    new Reference('b', ContainerInterface::NULL_ON_INVALID_REFERENCE),
    new TypedReference('c', 'C'),
    new TypedReference('D', 'D', ContainerInterface::IGNORE_ON_INVALID_REFERENCE, 'name', ['x' => 1]),
];
$cases['arguments'] = [
    new ServiceClosureArgument(new Reference('a')),
    new IteratorArgument([new Reference('a'), 'k' => new Reference('b')]),
    new TaggedIteratorArgument('app.handler'),
    new TaggedIteratorArgument('app.handler', 'key', true, ['x'], false),
    new TaggedIteratorArgument('a.b.c', null, true),
    new ServiceLocatorArgument(['a' => new Reference('a')]),
    new ServiceLocatorArgument(new TaggedIteratorArgument('t', 'name', true)),
    new BoundArgument('v', false, BoundArgument::INSTANCEOF_BINDING, '/file.php'),
    new AbstractArgument('should be set.'),
];
$deprecated = new Alias('target', true);
$deprecated->setDeprecated('p', '2.0', 'alias %alias_id%');
$cases['aliases'] = [new Alias('a'), new Alias('b', true), $deprecated];
$cases['nested'] = ['a' => [1, 2.5, true, null, 'x'], 'd' => [new Definition('Inline', [new Reference('r')])]];
// The same object twice is a back-reference (r:N;) to its first slot.
$shared = new Reference('s');
$inline = new Definition('Inline', [$shared]);
$cases['shared_objects'] = [
    'a' => [$shared, 'x', [1, $shared]],
    'b' => new ServiceClosureArgument($shared),
    'c' => $inline,
    'd' => [$inline, $shared, new Reference('s')],
];

$out = [];
foreach ($cases as $name => $value) {
    $out[] = ['name' => $name, 'serialized' => serialize($value), 'hash' => ContainerBuilder::hash($value)];
}

echo json_encode($out, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_THROW_ON_ERROR), "\n";
