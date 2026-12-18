<?php
// symfony/framework-bundle Resources/config/routing/*.php vectors
// (scripts/record.sh framework-bundle-routing-files) for
// crates/framework-bundle/tests/data/routing_files.json: per file, the
// routes symfony/routing's PhpFileLoader loads from it, as
// [name, serialize($route) in base64].

require __DIR__.'/lib/upstream_install.php';
upstream_install('symfony/routing', ['symfony/config']);

use Symfony\Component\Config\FileLocator;
use Symfony\Component\Routing\Loader\PhpFileLoader;

$dir = '/work/upstream/symfony/framework-bundle/Resources/config/routing';
$loader = new PhpFileLoader(new FileLocator($dir));

$out = [];
foreach (['errors.php', 'webhook.php'] as $file) {
    $routes = [];
    foreach ($loader->load($file)->all() as $name => $route) {
        $routes[] = [$name, base64_encode(serialize($route))];
    }
    $out[$file] = $routes;
}

echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES), "\n";
