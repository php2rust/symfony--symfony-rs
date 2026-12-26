<?php
// Records how PHP reflects symfony/property-info's test fixtures
// (Tests/Fixtures), for crates/property-info/tests/common: classes,
// methods, parameters, properties, defaults (lib/typed.php's format),
// doc comments, hooks, constants, and the attributes of classes,
// methods and properties that have some (`attributes`: [name, arguments]
// pairs, the arguments in lib/typed.php's format).
//
//   php oracle/recorders/property_info_fixtures.php > crates/property-info/tests/data/fixtures.json

require __DIR__.'/lib/traits.php';
require __DIR__.'/lib/typed.php';

$root = dirname(__DIR__, 2).'/upstream/symfony';
spl_autoload_register(static function (string $class) use ($root): void {
    foreach ([
        'Symfony\\Component\\PropertyInfo\\' => 'property-info',
        'Symfony\\Component\\TypeInfo\\' => 'type-info',
    ] as $prefix => $dir) {
        if (str_starts_with($class, $prefix)) {
            $file = $root.'/'.$dir.'/'.str_replace('\\', '/', substr($class, strlen($prefix))).'.php';
            if (is_file($file)) {
                require_once $file;
            }
        }
    }
});

$fixtures = $root.'/property-info/Tests/Fixtures';
$skip = ['DummyExtractor.php', 'NullExtractor.php'];
$files = new RecursiveIteratorIterator(new RecursiveDirectoryIterator($fixtures, FilesystemIterator::SKIP_DOTS));
$paths = [];
foreach ($files as $file) {
    if ('php' === $file->getExtension() && !in_array($file->getFilename(), $skip, true)) {
        $paths[] = $file->getPathname();
    }
}
sort($paths);
foreach ($paths as $path) {
    require_once $path;
}

$prefix = 'Symfony\\Component\\PropertyInfo\\Tests\\Fixtures\\';
$names = array_merge(get_declared_classes(), get_declared_interfaces(), get_declared_traits());
// The fixture namespace, and the other classes the fixture files declare
// (Extractor/DummyNamespace.php declares A\ and B\ classes).
$names = array_values(array_filter($names, static fn ($n) => str_starts_with($n, $prefix) || str_starts_with((string) (new ReflectionClass($n))->getFileName(), $fixtures.'/')));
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
        try {
            $out['default'] = typed_value($p->getDefaultValue());
        } catch (Throwable) {
        }
    }

    return $out;
}

/** [name, arguments] of each attribute. */
function attributes(array $attributes): array
{
    return array_map(static fn (ReflectionAttribute $a) => [$a->getName(), typed_value($a->getArguments())], $attributes);
}

/** $record with `attributes` when the reflector has some. */
function with_attributes(array $record, ReflectionClass|ReflectionMethod|ReflectionProperty $r): array
{
    if ($attributes = $r->getAttributes()) {
        $record['attributes'] = attributes($attributes);
    }

    return $record;
}

/** The doc comments in front of the "use" statements for traits of a class. */
function trait_use_docs(ReflectionClass $class): array
{
    if (!$class->getTraitNames()) {
        return [];
    }
    $docs = [];
    $doc = null;
    $depth = 0;
    foreach (PhpToken::tokenize(file_get_contents($class->getFileName())) as $token) {
        if ($token->line < $class->getStartLine() || $token->line > $class->getEndLine() || $token->is([T_WHITESPACE, T_COMMENT])) {
            continue;
        }
        if (1 === $depth && null !== $doc && $token->is(T_USE)) {
            $docs[] = $doc;
        }
        $doc = 1 === $depth && $token->is(T_DOC_COMMENT) ? $token->text : null;
        $depth += match (true) {
            $token->is(['{', T_CURLY_OPEN, T_DOLLAR_OPEN_CURLY_BRACES]) => 1,
            $token->is('}') => -1,
            default => 0,
        };
    }

    return $docs;
}

$out = [];
foreach ($names as $name) {
    $c = new ReflectionClass($name);
    $file = $c->getFileName();
    $class = [
        'name' => $c->name,
        'kind' => $c->isEnum() ? 'enum' : ($c->isInterface() ? 'interface' : ($c->isTrait() ? 'trait' : 'class')),
        'abstract' => $c->isAbstract() && !$c->isInterface(),
        'file' => substr($file, strlen($fixtures) + 1),
        'parent' => $c->getParentClass() ? $c->getParentClass()->name : null,
        'interfaces' => $c->getInterfaceNames(),
        'traits' => $c->getTraitNames(),
        'method_traits' => method_traits($c),
        'trait_use_docs' => trait_use_docs($c),
        'doc' => $c->getDocComment() ?: null,
        'backing' => $c->isEnum() ? type((new ReflectionEnum($name))->getBackingType()) : null,
        'methods' => [],
        'properties' => [],
        'constants' => [],
    ];
    $class = with_attributes($class, $c);
    foreach ($c->getMethods() as $m) {
        $class['methods'][] = with_attributes([
            'name' => $m->name,
            'class' => $m->class,
            'visibility' => visibility($m),
            'static' => $m->isStatic(),
            'abstract' => $m->isAbstract(),
            'by_ref' => $m->returnsReference(),
            'return' => type($m->getReturnType()),
            'doc' => $m->getDocComment() ?: null,
            'parameters' => array_map('parameter', $m->getParameters()),
        ], $m);
    }
    $defaults = $c->getDefaultProperties();
    foreach ($c->getProperties() as $p) {
        $setHook = $p->getHook(PropertyHookType::Set);
        $class['properties'][] = with_attributes([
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
        ], $p);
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
