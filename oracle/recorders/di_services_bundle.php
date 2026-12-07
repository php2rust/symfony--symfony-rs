<?php
// Kernel\ServicesBundle vectors (scripts/record.sh di-services-bundle).
//
// For kernel.debug true and false: a ContainerBuilder after
// `$bundle->build($container)` and `$bundle->getContainerExtension()
// ->load([], $container)`, recorded as
// - "passes": the compiler passes of each type, by class, in order;
// - "definitions": each definition's class, public / synthetic /
//   abstract flags, tags and arguments (references as ["ref", id,
//   invalid behavior], tagged iterators as ["tagged", tag], service
//   locators as ["locator", count]);
// - "aliases": each alias's target and public flag;
// - "instanceof": each autoconfigured interface's tags and method calls;
// - "attributes": the attribute classes with an autoconfigurator.
// Then "as_event_listener": the tags #[AsEventListener] on a class and on
// methods gives, and the exception for a method attribute that declares
// a method.
//
// Output: crates/dependency-injection/tests/data/services_bundle.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL & ~E_DEPRECATED & ~E_USER_DEPRECATED);
require __DIR__.'/lib/di_autoload.php';

use Symfony\Component\DependencyInjection\Argument\ServiceLocatorArgument;
use Symfony\Component\DependencyInjection\Argument\TaggedIteratorArgument;
use Symfony\Component\DependencyInjection\Compiler\AttributeAutoconfigurationPass;
use Symfony\Component\DependencyInjection\Compiler\ResolveInstanceofConditionalsPass;
use Symfony\Component\DependencyInjection\ContainerBuilder;
use Symfony\Component\DependencyInjection\Kernel\ServicesBundle;
use Symfony\Component\DependencyInjection\ParameterBag\ParameterBag;
use Symfony\Component\DependencyInjection\Reference;
use Symfony\Component\EventDispatcher\Attribute\AsEventListener;

#[AsEventListener(event: 'on_class', priority: 3)]
final class ListenerWithAttributes
{
    #[AsEventListener(event: 'on_method', dispatcher: 'other')]
    public function onMethod(): void
    {
    }
}

final class ListenerWithMethodInAttribute
{
    #[AsEventListener(event: 'e', method: 'other')]
    public function onE(): void
    {
    }
}

$value = static function (mixed $v) use (&$value): mixed {
    if ($v instanceof Reference) {
        return ['ref', (string) $v, $v->getInvalidBehavior()];
    }
    if ($v instanceof TaggedIteratorArgument) {
        return ['tagged', $v->getTag()];
    }
    if ($v instanceof ServiceLocatorArgument) {
        return ['locator', \count($v->getValues())];
    }
    if (\is_array($v)) {
        $out = [];
        foreach ($v as $k => $x) {
            $out[] = [$k, $value($x)];
        }

        return ['array', $out];
    }

    return $v;
};

$out = [];
foreach ([true, false] as $debug) {
    $c = new ContainerBuilder(new ParameterBag(['kernel.debug' => $debug]));
    $bundle = new ServicesBundle();
    $bundle->build($c);
    $bundle->getContainerExtension()->load([], $c);

    $config = $c->getCompilerPassConfig();
    $passes = [];
    foreach ([
        'beforeOptimization' => $config->getBeforeOptimizationPasses(),
        'optimization' => $config->getOptimizationPasses(),
        'beforeRemoving' => $config->getBeforeRemovingPasses(),
        'removing' => $config->getRemovingPasses(),
        'afterRemoving' => $config->getAfterRemovingPasses(),
    ] as $type => $list) {
        $passes[$type] = array_map(static fn ($p) => $p::class, $list);
    }

    $definitions = [];
    foreach ($c->getDefinitions() as $id => $d) {
        $definitions[] = [
            'id' => $id,
            'class' => $d->getClass(),
            'public' => $d->isPublic(),
            'synthetic' => $d->isSynthetic(),
            'abstract' => $d->isAbstract(),
            'tags' => $value($d->getTags()),
            'arguments' => $value($d->getArguments()),
        ];
    }
    $aliases = [];
    foreach ($c->getAliases() as $id => $a) {
        $aliases[] = [$id, (string) $a, $a->isPublic()];
    }
    $instanceof = [];
    foreach ($c->getAutoconfiguredInstanceof() as $interface => $d) {
        $instanceof[] = [$interface, $value($d->getTags()), $value($d->getMethodCalls())];
    }

    $out['debug_'.var_export($debug, true)] = [
        'passes' => $passes,
        'definitions' => $definitions,
        'aliases' => $aliases,
        'instanceof' => $instanceof,
        'attributes' => array_keys($c->getAttributeAutoconfigurators()),
    ];
}

$listeners = [];
foreach ([ListenerWithAttributes::class, ListenerWithMethodInAttribute::class] as $class) {
    $c = new ContainerBuilder(new ParameterBag(['kernel.debug' => true]));
    (new ServicesBundle())->getContainerExtension()->load([], $c);
    $c->register('foo', $class)->setAutoconfigured(true);
    try {
        (new AttributeAutoconfigurationPass())->process($c);
        (new ResolveInstanceofConditionalsPass())->process($c);
        $listeners[] = ['class' => $class, 'tags' => $value($c->getDefinition('foo')->getTags())];
    } catch (\Throwable $e) {
        $listeners[] = ['class' => $class, 'error' => $e::class.': '.$e->getMessage()];
    }
}
$out['as_event_listener'] = $listeners;

echo json_encode($out, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_THROW_ON_ERROR), "\n";
