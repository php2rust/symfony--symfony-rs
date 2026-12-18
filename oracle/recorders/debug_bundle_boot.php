<?php
// symfony/debug-bundle DebugBundle vectors
// (scripts/record.sh debug-bundle-boot) for
// crates/debug-bundle/tests/data/boot.json: what DebugBundle::boot()
// does to VarDumper's handler on a container that the bundle built
// (DebugExtension with a configuration, then build() with its compiler
// pass), with kernel.debug on and off.
//
// For each case: whether boot() set a handler, the compiler passes build()
// added, and, after two dump() calls (the second with a label), the dumps
// that the dump data collector holds (label and HTML from its <pre> on, with HtmlDumper's
// random "sf-dump-<id>" replaced by "sf-dump-ID").

require __DIR__.'/lib/upstream_install.php';
upstream_install('symfony/debug-bundle', ['symfony/http-kernel', 'symfony/var-dumper', 'symfony/dependency-injection', 'symfony/http-foundation']);

use Symfony\Bundle\DebugBundle\DebugBundle;
use Symfony\Bundle\DebugBundle\DependencyInjection\DebugExtension;
use Symfony\Component\DependencyInjection\ContainerBuilder;
use Symfony\Component\HttpFoundation\RequestStack;
use Symfony\Component\VarDumper\VarDumper;

$cases = [
    'debug' => [true, []],
    'debug_max_string' => [true, ['max_string_length' => 3, 'max_items' => 1]],
    'no_debug' => [false, []],
];

$out = [];
// The collector writes the dumps it did not give to a profile to the
// output when it goes; that output is not recorded.
ob_start();
foreach ($cases as $name => [$debug, $config]) {
    VarDumper::setHandler(null);
    $container = new ContainerBuilder();
    $container->getParameterBag()->add([
        'kernel.cache_dir' => '/tmp',
        'kernel.build_dir' => '/tmp',
        'kernel.charset' => 'UTF-8',
        'kernel.debug' => $debug,
        'kernel.project_dir' => '/tmp',
        'kernel.bundles' => ['DebugBundle' => DebugBundle::class],
    ]);
    $container->register('request_stack', RequestStack::class);
    (new DebugExtension())->load([$config], $container);
    $bundle = new DebugBundle();
    $classes = static fn () => array_map(
        static fn ($pass) => get_class($pass),
        $container->getCompilerPassConfig()->getPasses(),
    );
    $passesBefore = $classes();
    $bundle->build($container);
    $passes = array_values(array_diff($classes(), $passesBefore));
    $container->getDefinition('data_collector.dump')->setPublic(true);
    $container->compile();
    $bundle->setContainer($container);
    $bundle->boot();

    $handler = VarDumper::setHandler(null);
    $entry = ['handler_set' => null !== $handler, 'passes' => $passes];
    if (null !== $handler) {
        VarDumper::setHandler($handler);
        VarDumper::dump(['abcdef', 'x' => 2]);
        VarDumper::dump('label me', 'my label');
        $dumps = $container->get('data_collector.dump')->getDumps('html');
        $entry['dumps_count'] = $container->get('data_collector.dump')->getDumpsCount();
        $entry['dumps'] = array_map(static fn (array $dump) => [
            'label' => $dump['label'],
            'data' => preg_replace('/sf-dump-\d+/', 'sf-dump-ID', substr($dump['data'], strpos($dump['data'], '<pre class=sf-dump'))),
        ], $dumps);
    }
    $out[$name] = $entry;
    $bundle = $container = $handler = null;
}
VarDumper::setHandler(null);
ob_end_clean();

echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES), "\n";
