<?php

/*
 * Records the methods of `ConstraintViolation` and `ConstraintViolationList`, called as PHP code calls them.
 *
 * Each row of `steps` is [name of the result, object, method, arguments, what
 * the call gave]; the method `new` makes an object of the class. An argument
 * is a scalar, {"ref": name} or {"array": [argument, …]}.
 *
 * Usage: php validator_violation_objects.php > crates/validator/tests/data/violation_objects.json
 */

require '/demo/vendor/autoload.php';

use Symfony\Component\Validator\ConstraintViolation;
use Symfony\Component\Validator\ConstraintViolationList;

$ref = static fn (string $name) => ['ref' => $name];
$array = static fn (mixed ...$values) => ['array' => $values];
$read = static fn (string $name) => array_map(static fn ($method) => [null, $name, $method, []], ['getMessage', 'getMessageTemplate', 'getParameters', 'getPlural', 'getRoot', 'getPropertyPath', 'getInvalidValue', 'getCause', 'getCode', 'getConstraint', '__toString']);
$list = static fn (string $name) => [[null, $name, 'count', []], [null, $name, 'getIterator', []], [null, $name, '__toString', []]];

$program = [
    ['first', ConstraintViolation::class, 'new', ['first', null, $array(), null, null, null]],
    ...$read('first'),
    ['second', ConstraintViolation::class, 'new', ['second', 'the {{ template }}', $array('x', 'y'), 'root', 'a.b', 5, 3, 'code-2', null, 'the cause']],
    ...$read('second'),
    ['third', ConstraintViolation::class, 'new', ['third', null, $array(), null, 'c', null, null, 'code-3']],
    ['none', ConstraintViolationList::class, 'new', []],
    ...$list('none'),
    ['list', ConstraintViolationList::class, 'new', [$array($ref('first'))]],
    [null, 'list', 'add', [$ref('second')]],
    [null, 'list', 'offsetSet', [null, $ref('third')]],
    ...$list('list'),
    [null, 'list', 'has', [1]],
    [null, 'list', 'has', [9]],
    [null, 'list', 'offsetExists', [2]],
    [null, 'list', 'get', [1]],
    [null, 'list', 'offsetGet', [0]],
    [null, 'list', 'get', [9]],
    [null, 'list', 'remove', [0]],
    ...$list('list'),
    [null, 'list', 'set', [1, $ref('first')]],
    [null, 'list', 'offsetSet', [7, $ref('second')]],
    ...$list('list'),
    ['other', ConstraintViolationList::class, 'new', [$array($ref('third'), $ref('third'))]],
    [null, 'list', 'addAll', [$ref('other')]],
    ...$list('list'),
    [null, 'list', 'offsetUnset', [7]],
    ['found', 'list', 'findByCodes', ['code-3']],
    ...$list('found'),
    ['found', 'list', 'findByCodes', [$array('code-2', 'code-3')]],
    ...$list('found'),
    ['found', 'list', 'findByCodes', [$array()]],
    ...$list('found'),
    [null, 'list', 'add', ['text']],
    [null, 'list', 'addAll', [5]],
];

$names = static fn (object $value) => $value instanceof ConstraintViolation ? (string) $value->getMessage() : count($value);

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
