<?php
// The order of ReflectionClass::getInterfaceNames()
// (scripts/record.sh di-interface-order): classes and interfaces that are
// declared here, and classes of PHP.
//
// Output: crates/dependency-injection/tests/data/interface_order.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);

// Name => [kind, parent, declared interfaces].
$declared = [
    'IA' => ['interface', null, []],
    'IB' => ['interface', null, []],
    'IC' => ['interface', null, []],
    'IAChild' => ['interface', null, ['IA']],
    'IBoth' => ['interface', null, ['IB', 'IA']],
    'IDeep' => ['interface', null, ['IBoth', 'IC']],
    'Direct' => ['class', null, ['IC', 'IA', 'IB']],
    'Nested' => ['class', null, ['IDeep', 'IAChild']],
    'Inherits' => ['class', 'Direct', []],
    'InheritsTwice' => ['class', 'Inherits', []],
    'Adds' => ['class', 'Direct', ['IAChild']],
    'AddsToInherited' => ['class', 'Inherits', ['IDeep']],
    'RepeatsOne' => ['class', 'Direct', ['IB']],
    'InheritsRepeated' => ['class', 'RepeatsOne', []],
    'InheritsNested' => ['class', 'Nested', []],
];

$classes = [];
foreach ($declared as $name => [$kind, $parent, $interfaces]) {
    $list = implode(', ', $interfaces);
    $code = "$kind $name";
    $code .= null === $parent ? '' : " extends $parent";
    $code .= '' === $list ? '' : ('interface' === $kind ? ' extends ' : ' implements ').$list;
    eval("$code {}");
    $classes[] = ['name' => $name, 'kind' => $kind, 'parent' => $parent, 'interfaces' => $interfaces, 'names' => (new ReflectionClass($name))->getInterfaceNames()];
}

$add = function (string $name) use (&$add, &$classes): void {
    if (in_array($name, array_column($classes, 'name'), true)) {
        return;
    }
    $r = new ReflectionClass($name);
    $parent = $r->getParentClass() ?: null;
    $names = $r->getInterfaceNames();
    $interfaces = array_values(array_diff($names, $parent?->getInterfaceNames() ?? []));
    array_map($add, [...$names, ...($parent ? [$parent->name] : [])]);
    $classes[] = ['name' => $name, 'kind' => $r->isInterface() ? 'interface' : 'class', 'internal' => true, 'parent' => $parent?->name, 'interfaces' => $interfaces, 'names' => $names];
};
array_map($add, ['ArrayObject', 'RecursiveArrayIterator', 'CachingIterator', 'RecursiveDirectoryIterator', 'SplTempFileObject', 'ErrorException', 'DateTimeImmutable']);

echo json_encode(['php' => PHP_VERSION, 'classes' => $classes], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES), "\n";
