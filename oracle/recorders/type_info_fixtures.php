<?php
// Records how PHP reflects symfony/type-info's test fixtures
// (Tests/Fixtures), for crates/type-info/tests/common: kind, parents,
// interfaces, doc comments (those of "use" statements for traits too),
// constants (lib/typed.php's format) and the
// use statements TypeContextFactory reads from the files.
//
//   php oracle/recorders/type_info_fixtures.php > crates/type-info/tests/data/fixtures.json

require __DIR__.'/lib/traits.php';
require __DIR__.'/lib/typed.php';

$root = dirname(__DIR__, 2).'/upstream/symfony';
spl_autoload_register(static function (string $class) use ($root): void {
    if (str_starts_with($class, 'Symfony\\Component\\TypeInfo\\')) {
        $file = $root.'/type-info/'.str_replace('\\', '/', substr($class, strlen('Symfony\\Component\\TypeInfo\\'))).'.php';
        if (is_file($file)) {
            require_once $file;
        }
    }
});

$fixtures = $root.'/type-info/Tests/Fixtures';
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

$prefix = 'Symfony\\Component\\TypeInfo\\Tests\\Fixtures\\';
$names = array_merge(get_declared_classes(), get_declared_interfaces(), get_declared_traits());
$names = array_values(array_filter($names, static fn ($n) => str_starts_with($n, $prefix)));
sort($names);

$factory = new Symfony\Component\TypeInfo\TypeContext\TypeContextFactory();
$collectUses = new ReflectionMethod($factory, 'collectUses');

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
    $class = [
        'name' => $c->name,
        'kind' => $c->isEnum() ? 'enum' : ($c->isInterface() ? 'interface' : ($c->isTrait() ? 'trait' : 'class')),
        'file' => substr($c->getFileName(), strlen($fixtures) + 1),
        'parent' => $c->getParentClass() ? $c->getParentClass()->name : null,
        'interfaces' => $c->getInterfaceNames(),
        'traits' => $c->getTraitNames(),
        'method_traits' => method_traits($c),
        'trait_use_docs' => trait_use_docs($c),
        'backing' => $c->isEnum() ? ((string) (new ReflectionEnum($name))->getBackingType() ?: null) : null,
        'doc' => $c->getDocComment() ?: null,
        'uses' => array_map(null, array_keys($u = $collectUses->invoke($factory, $c)), array_values($u)),
        'methods' => [],
        'properties' => [],
        'constants' => [],
    ];
    foreach ($c->getMethods() as $m) {
        $class['methods'][] = [
            'name' => $m->name,
            'class' => $m->class,
            'private' => $m->isPrivate(),
            'abstract' => $m->isAbstract(),
            'return' => null === $m->getReturnType() ? null : (string) $m->getReturnType(),
            'doc' => $m->getDocComment() ?: null,
            'parameters' => array_map(static fn (ReflectionParameter $p) => [
                'name' => $p->name,
                'type' => null === $p->getType() ? null : (string) $p->getType(),
            ], $m->getParameters()),
        ];
    }
    foreach ($c->getProperties() as $p) {
        $class['properties'][] = [
            'name' => $p->name,
            'class' => $p->class,
            'private' => $p->isPrivate(),
            'type' => null === $p->getType() ? null : (string) $p->getType(),
            'promoted' => $p->isPromoted(),
            'doc' => $p->getDocComment() ?: null,
        ];
    }
    if (!$c->isEnum()) {
        foreach ($c->getReflectionConstants() as $const) {
            $class['constants'][] = [$const->getName(), typed_value($const->getValue())];
        }
    }
    $out[] = $class;
}

echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_PRESERVE_ZERO_FRACTION | JSON_THROW_ON_ERROR), "\n";
