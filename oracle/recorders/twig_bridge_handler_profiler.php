<?php
// symfony/twig-bridge's UndefinedCallableHandler and ProfilerExtension on
// the demo's Composer install (scripts/record.sh twig-bridge-handler).
//
// Records:
// - "installed": the symfony/* packages Composer installed
//   (InstalledVersions::isInstalled() answers true for these);
// - "filter_components", "function_components", "full_stack_enable": the
//   handler's tables, read by reflection;
// - "handler": for each filter and function name of the tables, and names
//   of neither, the outcome of onUndefinedFilter()/onUndefinedFunction():
//   false, ["callable", class, name] or ["throws", class, raw message];
//   first as installed ("composer"), then with a Symfony\Bundle\FullStack
//   class declared ("full_stack");
// - "profiler": enter()/leave() calls on the bridge's ProfilerExtension
//   with and without a Stopwatch: the profile tree under the root and the
//   stopwatch's events (name, category, periods, started).
//
// Output: crates/twig-bridge/tests/data/handler_profiler.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require '/demo/vendor/autoload.php';

use Composer\InstalledVersions;
use Symfony\Bridge\Twig\Extension\ProfilerExtension;
use Symfony\Bridge\Twig\UndefinedCallableHandler;
use Symfony\Component\Stopwatch\Stopwatch;
use Twig\Profiler\Profile;

$constant = fn (string $name) => (new ReflectionClassConstant(UndefinedCallableHandler::class, $name))->getValue();
$filters = $constant('FILTER_COMPONENTS');
$functions = $constant('FUNCTION_COMPONENTS');

$installed = array_values(array_filter(
    InstalledVersions::getInstalledPackages(),
    fn ($p) => str_starts_with($p, 'symfony/') && InstalledVersions::isInstalled($p),
));
sort($installed);

$outcome = function (callable $call) {
    try {
        $result = $call();
    } catch (Throwable $e) {
        return ['throws', get_class($e), method_exists($e, 'getRawMessage') ? $e->getRawMessage() : $e->getMessage()];
    }
    if (false === $result) {
        return false;
    }

    return ['callable', get_class($result), $result->getName(), ($result->getCallable())()];
};

$names = [
    'filter' => array_merge(array_keys($filters), array_keys($functions), ['unknown', 'Trans']),
    'function' => array_merge(array_keys($functions), array_keys($filters), ['unknown', 'Dump']),
];

$run = function () use ($names, $outcome) {
    $out = [];
    foreach ($names['filter'] as $name) {
        $out['filter'][] = [$name, $outcome(fn () => UndefinedCallableHandler::onUndefinedFilter($name))];
    }
    foreach ($names['function'] as $name) {
        $out['function'][] = [$name, $outcome(fn () => UndefinedCallableHandler::onUndefinedFunction($name))];
    }

    return $out;
};

$handler = ['composer' => $run()];
eval('namespace Symfony\Bundle; class FullStack {}');
$handler['full_stack'] = $run();

function tree(Profile $profile): array
{
    $out = [];
    foreach ($profile as $p) {
        $out[] = [$p->getTemplate(), $p->getType(), $p->getName(), tree($p)];
    }

    return $out;
}

$profiler = [];
foreach (['stopwatch' => true, 'no_stopwatch' => false] as $case => $withStopwatch) {
    $stopwatch = $withStopwatch ? new Stopwatch() : null;
    $root = new Profile();
    $extension = new ProfilerExtension($root, $stopwatch);

    $index = new Profile('index.html.twig', Profile::TEMPLATE, 'index.html.twig');
    $extension->enter($index);
    $block = new Profile('index.html.twig', Profile::BLOCK, 'body');
    $extension->enter($block);
    $included = new Profile('_post.html.twig', Profile::TEMPLATE, '_post.html.twig');
    $extension->enter($included);
    $extension->leave($included);
    $macro = new Profile('_post.html.twig', Profile::MACRO, 'label');
    $extension->enter($macro);
    $extension->leave($macro);
    $extension->leave($block);
    $again = new Profile('_post.html.twig', Profile::TEMPLATE, '_post.html.twig');
    $extension->enter($again);
    $extension->leave($again);
    $extension->leave($index);

    $events = [];
    if ($stopwatch) {
        foreach ($stopwatch->getSectionEvents('__root__') as $name => $event) {
            $events[] = [$name, $event->getCategory(), count($event->getPeriods()), $event->isStarted()];
        }
    }
    $profiler[$case] = [
        'tree' => tree($root),
        'root_left' => $root->getEndTime() > 0,
        'events' => $events,
    ];
}

echo json_encode([
    'installed' => $installed,
    'filter_components' => $filters,
    'function_components' => $functions,
    'full_stack_enable' => $constant('FULL_STACK_ENABLE'),
    'handler' => $handler,
    'profiler' => $profiler,
], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES), "\n";
