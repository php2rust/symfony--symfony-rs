<?php
// AttributeFileLoader::findClass() of every PHP file under upstream/
// (php-src is not fetched), for crates/routing/tests/find_class_recorded.rs:
// a TSV of the path relative to upstream/, then the class found, "false",
// or "throws" and the exception class. The routing port reads the files
// with its own token_get_all() subset.
//
//   scripts/record.sh routing-find-class

error_reporting(E_ALL);

require __DIR__.'/lib/upstream_install.php';
upstream_install('symfony/routing');

use Symfony\Component\Config\FileLocator;
use Symfony\Component\Routing\Loader\AttributeClassLoader;
use Symfony\Component\Routing\Loader\AttributeFileLoader;
use Symfony\Component\Routing\Route;

$classLoader = new class extends AttributeClassLoader {
    protected function configureRoute(Route $route, \ReflectionClass $class, \ReflectionMethod $method, object $attr): void
    {
    }
};
$loader = new AttributeFileLoader(new FileLocator(), $classLoader);
$findClass = new ReflectionMethod($loader, 'findClass');

$root = '/work/upstream';
$paths = [];
$files = new RecursiveIteratorIterator(new RecursiveDirectoryIterator($root, FilesystemIterator::SKIP_DOTS));
foreach ($files as $file) {
    if ('php' === $file->getExtension() && $file->isFile()) {
        $paths[] = substr($file->getPathname(), strlen($root) + 1);
    }
}
sort($paths, SORT_STRING);
foreach ($paths as $path) {
    try {
        $class = $findClass->invoke($loader, $root.'/'.$path);
        $result = false === $class ? 'false' : $class;
    } catch (\Throwable $e) {
        $result = 'throws '.$e::class;
    }
    echo $path, "\t", $result, "\n";
}
