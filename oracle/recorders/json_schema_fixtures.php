<?php
// Records how PHP reflects symfony/json-schema's test fixtures
// (Tests/Fixtures), for crates/json-schema/tests/common: classes, methods,
// parameters, properties, defaults (lib/typed.php's format), doc comments,
// constants, enum cases, the imports of the class's file (`uses`), and the
// attributes of classes, methods and properties (lib/attributes.php's
// format). The attributes of a parameter are [name, arguments] pairs. A
// default that is an object, or that cannot be created, is recorded as
// ["object", class].
//
// The fixtures that implement the component's own interfaces are Rust
// code in the tests, so they are not recorded.
//
//   scripts/record.sh json-schema-fixtures

require __DIR__.'/lib/traits.php';
require __DIR__.'/lib/typed.php';
require __DIR__.'/lib/attributes.php';
require __DIR__.'/lib/upstream_install.php';

upstream_install('symfony/json-schema');
$root = dirname(__DIR__, 2).'/upstream/symfony';

$fixtures = $root.'/json-schema/Tests/Fixtures';
$skip = '/^(Constant|Failing|Fallback|Fixed(Property|Schema)|IdentifierDefinition|IriReference|ListOf|Marking|Recording|JsonSchemaBundle)/';
$files = new RecursiveIteratorIterator(new RecursiveDirectoryIterator($fixtures, FilesystemIterator::SKIP_DOTS));
$paths = [];
foreach ($files as $file) {
    if ('php' === $file->getExtension() && !preg_match($skip, $file->getFilename())) {
        $paths[] = $file->getPathname();
    }
}
sort($paths);
foreach ($paths as $path) {
    require_once $path;
}

$recorded = [];
foreach ($paths as $path) {
    // Attribute arguments are evaluated outside the class.
    $recorded += record_file_attributes(str_replace('self::class', basename($path, '.php').'::class', file_get_contents($path)));
}

// The classes that JsonSchemaBundleTest describes; the test class itself
// needs only the name of its parent.
eval('namespace PHPUnit\Framework; abstract class TestCase {}');
$bundleTest = $root.'/json-schema/Tests/JsonSchemaBundleTest.php';
require_once $bundleTest;
$bundleTestClasses = array_map(static fn ($n) => 'Symfony\Component\JsonSchema\Tests\JsonSchemaBundleTest'.$n, ['Article', 'Coupon', 'Event']);
$bundleTestSource = file_get_contents($bundleTest);
$recorded += record_file_attributes(substr($bundleTestSource, 0, strpos($bundleTestSource, "\nclass JsonSchemaBundleTest ")).substr($bundleTestSource, strpos($bundleTestSource, "\nfinal class JsonSchemaBundleTestEvent")));

$names = array_merge(get_declared_classes(), get_declared_interfaces(), get_declared_traits());
$names = array_values(array_filter($names, static fn ($n) => str_starts_with((string) (new ReflectionClass($n))->getFileName(), $fixtures.'/')));
$names = array_merge($names, $bundleTestClasses);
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
        'promoted' => $p->isPromoted(),
    ];
    if ($p->isDefaultValueAvailable()) {
        $out['default'] = default_value($p);
    }
    if (!$p->isPromoted() && $attributes = $p->getAttributes()) {
        $out['attributes'] = array_map(static fn (ReflectionAttribute $a) => [$a->getName(), typed_value($a->getArguments())], $attributes);
    }

    return $out;
}

/** The typed default, an object's class in place of the object. */
function default_value(ReflectionParameter $p): array
{
    try {
        $value = $p->getDefaultValue();
    } catch (LogicException) {
        // UninstantiableService: its constructor throws.
        return ['object', ltrim((string) $p->getType(), '?')];
    }
    if (is_array($value) && $value && array_filter($value, static fn ($v) => is_object($v) && !$v instanceof UnitEnum)) {
        return ['array', array_map(static fn ($k, $v) => [typed_value($k), ['object', $v::class]], array_keys($value), $value)];
    }

    return typed_value($value);
}

$out = [];
foreach ($names as $name) {
    $c = new ReflectionClass($name);
    $file = $c->getFileName();
    $class = [
        'name' => $c->name,
        'kind' => $c->isEnum() ? 'enum' : ($c->isInterface() ? 'interface' : ($c->isTrait() ? 'trait' : 'class')),
        'abstract' => $c->isAbstract() && !$c->isInterface(),
        'file' => $file === $bundleTest ? basename($file) : substr($file, strlen($fixtures) + 1),
        'parent' => $c->getParentClass() ? $c->getParentClass()->name : null,
        'interfaces' => $c->getInterfaceNames(),
        'traits' => $c->getTraitNames(),
        'method_traits' => method_traits($c),
        'trait_use_docs' => trait_use_docs($c),
        'doc' => $c->getDocComment() ?: null,
        'uses' => (new ReflectionMethod(Symfony\Component\TypeInfo\TypeContext\TypeContextFactory::class, 'collectUses'))->invoke(new Symfony\Component\TypeInfo\TypeContext\TypeContextFactory(), $c),
        'attributes' => class_attributes($c, $recorded),
        'backing' => $c->isEnum() ? type((new ReflectionEnum($name))->getBackingType()) : null,
        'cases' => [],
        'methods' => [],
        'properties' => [],
        'constants' => [],
    ];
    if ($c->isEnum()) {
        foreach ((new ReflectionEnum($name))->getCases() as $case) {
            $class['cases'][] = [$case->name, $case instanceof ReflectionEnumBackedCase ? typed_value($case->getBackingValue()) : null];
        }
    }
    foreach ($c->getMethods() as $m) {
        $class['methods'][] = [
            'name' => $m->name,
            'class' => $m->class,
            'visibility' => visibility($m),
            'static' => $m->isStatic(),
            'abstract' => $m->isAbstract(),
            'by_ref' => $m->returnsReference(),
            'return' => type($m->getReturnType()),
            'doc' => $m->getDocComment() ?: null,
            'parameters' => array_map('parameter', $m->getParameters()),
        ];
    }
    $defaults = $c->getDefaultProperties();
    foreach ($c->getProperties() as $p) {
        $setHook = $p->getHook(PropertyHookType::Set);
        $class['properties'][] = [
            'name' => $p->name,
            'class' => $p->class,
            'visibility' => visibility($p),
            'set_visibility' => $p->isPrivateSet() ? 'private' : ($p->isProtectedSet() ? 'protected' : ($p->isReadOnly() && $p->isPublic() ? 'public' : null)),
            'static' => $p->isStatic(),
            'readonly' => $p->isReadOnly(),
            'virtual' => $p->isVirtual(),
            'get_hook' => $p->hasHook(PropertyHookType::Get),
            'set_hook' => null === $setHook ? null : array_map('parameter', $setHook->getParameters()),
            'promoted' => $p->isPromoted(),
            'type' => type($p->getType()),
            'default' => $p->hasDefaultValue() || array_key_exists($p->name, $defaults) && $p->isStatic() ? typed_value($p->isStatic() ? $defaults[$p->name] : $p->getDefaultValue()) : null,
            'doc' => $p->getDocComment() ?: null,
        ];
    }
    // getReflectionConstants(), for `self::TYPE_*` types; enum cases are
    // objects, so an enum's constants are left out.
    if (!$c->isEnum()) {
        foreach ($c->getReflectionConstants() as $const) {
            $class['constants'][] = [$const->getName(), typed_value($const->getValue())];
        }
    }
    $out[] = $class;
}

echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_PRESERVE_ZERO_FRACTION | JSON_THROW_ON_ERROR), "\n";
