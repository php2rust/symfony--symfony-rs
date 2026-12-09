<?php
// Records how PHP reflects symfony/validator's test fixtures
// (Tests/Fixtures), for crates/validator/tests/common: classes, parents,
// interfaces, methods, properties (types, defaults in lib/typed.php's
// format, hooks).
//
//   php oracle/recorders/validator_fixtures.php > crates/validator/tests/data/fixtures.json

require __DIR__.'/lib/typed.php';

$root = dirname(__DIR__, 2).'/upstream/symfony';
spl_autoload_register(static function (string $class) use ($root): void {
    foreach ([
        'Symfony\\Component\\Validator\\' => 'validator',
        'Symfony\\Contracts\\Translation\\' => 'translation-contracts',
    ] as $prefix => $dir) {
        if (str_starts_with($class, $prefix)) {
            $file = $root.'/'.$dir.'/'.str_replace('\\', '/', substr($class, strlen($prefix))).'.php';
            if (is_file($file)) {
                require_once $file;
            }
        }
    }
});

$fixtures = $root.'/validator/Tests/Fixtures';
$files = new RecursiveIteratorIterator(new RecursiveDirectoryIterator($fixtures, FilesystemIterator::SKIP_DOTS));
$paths = [];
foreach ($files as $file) {
    if ('php' === $file->getExtension()) {
        $paths[] = $file->getPathname();
    }
}
sort($paths);
foreach ($paths as $path) {
    require_once $path;
}

$prefix = 'Symfony\\Component\\Validator\\Tests\\Fixtures\\';
$names = array_merge(get_declared_classes(), get_declared_interfaces(), get_declared_traits());
$names = array_values(array_filter($names, static fn ($n) => str_starts_with($n, $prefix)));
sort($names);

function visibility(ReflectionMethod|ReflectionProperty $r): string
{
    return $r->isPrivate() ? 'private' : ($r->isProtected() ? 'protected' : 'public');
}

function type(?ReflectionType $t): ?string
{
    return null === $t ? null : (string) $t;
}

function parameter(ReflectionParameter $p): array
{
    $out = [
        'name' => $p->name,
        'type' => type($p->getType()),
        'optional' => $p->isOptional(),
        'variadic' => $p->isVariadic(),
    ];
    if ($p->isDefaultValueAvailable()) {
        try {
            $out['default'] = typed_value($p->getDefaultValue());
        } catch (Throwable) {
        }
    }

    return $out;
}

$out = [];
foreach ($names as $name) {
    $c = new ReflectionClass($name);
    $class = [
        'name' => $c->name,
        'kind' => $c->isEnum() ? 'enum' : ($c->isInterface() ? 'interface' : ($c->isTrait() ? 'trait' : 'class')),
        'abstract' => $c->isAbstract() && !$c->isInterface(),
        'file' => substr($c->getFileName(), strlen($fixtures) + 1),
        'parent' => $c->getParentClass() ? $c->getParentClass()->name : null,
        'interfaces' => $c->getInterfaceNames(),
        'backing' => $c->isEnum() ? type((new ReflectionEnum($name))->getBackingType()) : null,
        'methods' => [],
        'properties' => [],
    ];
    foreach ($c->getMethods() as $m) {
        $class['methods'][] = [
            'name' => $m->name,
            'class' => $m->class,
            'visibility' => visibility($m),
            'static' => $m->isStatic(),
            'abstract' => $m->isAbstract(),
            'return' => type($m->getReturnType()),
            'parameters' => array_map('parameter', $m->getParameters()),
        ];
    }
    $defaults = $c->getDefaultProperties();
    foreach ($c->getProperties() as $p) {
        $class['properties'][] = [
            'name' => $p->name,
            'class' => $p->class,
            'visibility' => visibility($p),
            'static' => $p->isStatic(),
            'readonly' => $p->isReadOnly(),
            'virtual' => $p->isVirtual(),
            'get_hook' => $p->hasHook(PropertyHookType::Get),
            'set_hook' => $p->hasHook(PropertyHookType::Set),
            'type' => type($p->getType()),
            'default' => $p->hasDefaultValue() || array_key_exists($p->name, $defaults) && $p->isStatic() ? typed_value($p->isStatic() ? $defaults[$p->name] : $p->getDefaultValue()) : null,
        ];
    }
    $out[] = $class;
}

echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_PRESERVE_ZERO_FRACTION | JSON_THROW_ON_ERROR), "\n";
