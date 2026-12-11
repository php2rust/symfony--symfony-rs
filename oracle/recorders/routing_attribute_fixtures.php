<?php
// How PHP reflects symfony/routing's attribute test fixtures, for
// crates/routing/tests/attribute_*: every class of Tests/Fixtures/
// {AttributeFixtures,AttributedClasses,Attributes,AttributesFixtures,
// OtherAnnotatedClasses,Psr4Controllers,Enum}, the Route and
// DeprecatedAlias attributes and the classes PHP defines, in lib/declared_classes.php's format
// (symfony-dependency-injection's recorded_classes reads it), with
// files under ROOT, upstream/symfony/routing.
//
//   scripts/record.sh routing-attribute-fixtures

error_reporting(E_ALL);

require __DIR__.'/lib/upstream_install.php';
require __DIR__.'/lib/declared_classes.php';
upstream_install('symfony/routing');

$root = '/work/upstream/symfony/routing';
$paths = [];
foreach (['AttributeFixtures', 'AttributedClasses', 'Attributes', 'AttributesFixtures', 'OtherAnnotatedClasses', 'Psr4Controllers', 'Enum'] as $dir) {
    $files = new RecursiveIteratorIterator(new RecursiveDirectoryIterator($root.'/Tests/Fixtures/'.$dir, FilesystemIterator::SKIP_DOTS));
    foreach ($files as $file) {
        // NoStartTagClass.php has no "<?php": requiring it prints it.
        if ('php' === $file->getExtension() && str_starts_with(file_get_contents($file->getPathname()), '<?php')) {
            $paths[] = $file->getPathname();
        }
    }
}
sort($paths);
foreach ($paths as $path) {
    require_once $path;
}
class_exists(Symfony\Component\Routing\Attribute\Route::class);
class_exists(Symfony\Component\Routing\Attribute\DeprecatedAlias::class);

$classes = array_values(array_filter(
    declared_classes(static fn (string $file): string => str_starts_with($file, $root.'/') ? 'ROOT/'.substr($file, strlen($root) + 1) : $file),
    static fn (array $class): bool => $class['internal']
        || str_starts_with($class['name'], 'Symfony\\Component\\Routing\\Tests\\Fixtures\\')
        || str_starts_with($class['name'], 'Symfony\\Component\\Routing\\Attribute\\'),
));

echo json_encode($classes, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
