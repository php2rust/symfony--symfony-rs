<?php
// The data providers of symfony/asset-mapper's test classes, as typed JSON
// (scripts/record.sh asset_mapper): for each test method, the rows of every
// #[DataProvider] it names, so the Rust ports run on exactly upstream's
// data (many rows are heredocs). Objects are encoded with their public
// properties; closures and mocks are not replayed.
//
//   php asset_mapper_providers.php

require '/demo/vendor/autoload.php';
require __DIR__ . '/lib/typed.php';

$tests = '/work/upstream/symfony/asset-mapper/Tests';
spl_autoload_register(static function (string $name) use ($tests): void {
    $prefix = 'Symfony\\Component\\AssetMapper\\Tests\\';
    if (str_starts_with($name, $prefix) && is_file($file = $tests . '/' . str_replace('\\', '/', substr($name, \strlen($prefix))) . '.php')) {
        require_once $file;
    }
});

$out = [];
$files = new RecursiveIteratorIterator(new RecursiveDirectoryIterator($tests, FilesystemIterator::SKIP_DOTS));
$paths = [];
foreach ($files as $file) {
    if (str_ends_with($file->getFilename(), 'Test.php') && !str_contains($file->getPathname(), '/Fixtures/')) {
        $paths[] = substr($file->getPathname(), \strlen($tests) + 1, -4);
    }
}
sort($paths);
foreach ($paths as $path) {
    $class = 'Symfony\\Component\\AssetMapper\\Tests\\' . str_replace('/', '\\', $path);
    $reflection = new ReflectionClass($class);
    $methods = [];
    foreach ($reflection->getMethods() as $method) {
        $rows = [];
        $providers = [];
        foreach ($method->getAttributes(PHPUnit\Framework\Attributes\DataProvider::class) as $attribute) {
            $provider = $attribute->getArguments()[0];
            $providers[] = $provider;
            foreach ($reflection->getMethod($provider)->invoke(null) as $name => $arguments) {
                $rows[] = [(string) $name, array_map('typed_value', array_values($arguments))];
            }
        }
        if ($providers) {
            $methods[$method->getName()] = ['providers' => $providers, 'rows' => $rows];
        }
    }
    if ($methods) {
        ksort($methods);
        $out[basename($path)] = $methods;
    }
}

echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
