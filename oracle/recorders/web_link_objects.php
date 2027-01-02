<?php

/*
 * Records the methods of `Link` and `GenericLinkProvider`, called as PHP code calls them.
 *
 * Each row of `steps` is [name of the result, object, method, arguments, what
 * the call gave]; the method `new` makes an object of the class. An argument
 * is a scalar, {"ref": name} or {"array": [argument, …]}.
 *
 * Usage: php web_link_objects.php > crates/web-link/tests/data/objects.json
 */

require '/demo/vendor/autoload.php';

use Symfony\Component\WebLink\GenericLinkProvider;
use Symfony\Component\WebLink\Link;

$ref = static fn (string $name) => ['ref' => $name];
$array = static fn (mixed ...$values) => ['array' => $values];
$read = static fn (string $name) => array_map(static fn ($method) => [null, $name, $method, []], ['getHref', 'isTemplated', 'getRels', 'getAttributes']);

$program = [
    ['empty', Link::class, 'new', []],
    ...$read('empty'),
    ['link', Link::class, 'new', ['preload', '/a/{id}']],
    ...$read('link'),
    ['link2', 'link', 'withHref', ['/b']],
    ['link2', 'link2', 'withRel', ['next']],
    ['link2', 'link2', 'withRel', ['next']],
    ['link2', 'link2', 'withAttribute', ['as', 'fetch']],
    ['link2', 'link2', 'withAttribute', ['nopush', true]],
    ['link2', 'link2', 'withAttribute', ['hreflang', $array('en', 'de')]],
    ...$read('link2'),
    ['link3', 'link2', 'withoutRel', ['preload']],
    ['link3', 'link3', 'withoutAttribute', ['as']],
    ['link3', 'link3', 'withoutAttribute', ['none']],
    ...$read('link3'),
    // the links do not change
    ...$read('link'),
    ['none', GenericLinkProvider::class, 'new', []],
    [null, 'none', 'getLinks', []],
    ['one', GenericLinkProvider::class, 'new', [$array($ref('link'))]],
    ['two', 'one', 'withLink', [$ref('link2')]],
    ['two', 'two', 'withLink', [$ref('link2')]],
    [null, 'one', 'getLinks', []],
    [null, 'two', 'getLinks', []],
    [null, 'two', 'getLinksByRel', ['next']],
    [null, 'two', 'getLinksByRel', ['none']],
    ['less', 'two', 'withoutLink', [$ref('link')]],
    ['less', 'less', 'withoutLink', [$ref('link3')]],
    [null, 'less', 'getLinks', []],
    [null, 'less', 'withLink', ['text']],
];

$names = static fn (object $value) => $value instanceof Link ? $value->getHref() : count($value->getLinks());

$objects = [];
$build = static function (mixed $part) use (&$build, &$objects): mixed {
    if (!\is_array($part)) {
        return $part;
    }

    return isset($part['ref']) ? $objects[$part['ref']] : array_map($build, $part['array']);
};
$shown = static function (mixed $value) use (&$shown, $names): mixed {
    if ($value instanceof ArrayIterator) {
        $value = $value->getArrayCopy();
    }
    if (\is_array($value)) {
        return ['entries' => array_map(static fn ($key, $value) => [$key, $shown($value)], array_keys($value), $value)];
    }

    return \is_object($value) ? [$value::class => $names($value)] : $value;
};

$steps = [];
foreach ($program as [$name, $object, $method, $arguments]) {
    $given = array_map($build, $arguments);
    try {
        $result = 'new' === $method ? new $object(...$given) : $objects[$object]->$method(...$given);
        $row = ['gives' => $shown($result)];
    } catch (Throwable $e) {
        // what follows the first ", called in" is the place in PHP
        $row = ['throws' => [$e::class, explode(', called in', $e->getMessage())[0]]];
        $result = null;
    }
    if (null !== $name) {
        $objects[$name] = $result;
    }
    $steps[] = [$name, $object, $method, $arguments, $row];
}

echo json_encode(['steps' => $steps], \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_THROW_ON_ERROR), "\n";
