<?php
// The factory methods of `Type` and the methods of each type class, called by
// name (scripts/record.sh type-info-by-name).
// crates/type-info/tests/by_name_recorded.rs reads the same expressions.
//
//   php type_info_by_name.php

require '/demo/vendor/autoload.php';

use Symfony\Component\TypeInfo\Type;
use Symfony\Component\TypeInfo\TypeIdentifier;

// {"call": [method, ...arguments]} is a call of `Type`, {"case": name} a case of
// `TypeIdentifier`, and {"array": [[key, value], ...]} an array.
$call = static fn (string $method, mixed ...$arguments) => ['call' => [$method, ...$arguments]];
$case = static fn (string $name) => ['case' => $name];
$array = static fn (array $array) => ['array' => array_map(null, array_keys($array), array_values($array))];

function build(mixed $part): mixed
{
    if (!is_array($part)) {
        return $part;
    }
    if (isset($part['case'])) {
        return constant(TypeIdentifier::class.'::'.$part['case']);
    }
    if (isset($part['array'])) {
        return array_combine(array_column($part['array'], 0), array_map(build(...), array_column($part['array'], 1)));
    }
    [$method] = $part['call'];

    return Type::$method(...array_map(build(...), array_slice($part['call'], 1)));
}

function shown(mixed $value): mixed
{
    return match (true) {
        $value instanceof Type => [$value::class, (string) $value],
        $value instanceof UnitEnum => $value->name,
        is_iterable($value) => array_map(shown(...), is_array($value) ? $value : iterator_to_array($value, false)),
        default => $value,
    };
}

function result(callable $run): array
{
    try {
        return ['gives' => shown($run())];
    } catch (Throwable $e) {
        return ['throws' => $e::class, 'message' => $e instanceof TypeError ? null : $e->getMessage()];
    }
}

$int = $call('int');
$string = $call('string');
$date = $call('object', 'DateTimeImmutable');
$types = [
    'int' => $int, 'float' => $call('float'), 'string' => $string, 'bool' => $call('bool'), 'true' => $call('true'),
    'false' => $call('false'), 'null' => $call('null'), 'mixed' => $call('mixed'), 'void' => $call('void'), 'never' => $call('never'),
    'callable' => $call('callable'), 'resource' => $call('resource'),
    'builtin_case' => $call('builtin', $case('ARRAY')), 'builtin_text' => $call('builtin', 'int'), 'builtin_wrong' => $call('builtin', 'integer'),
    'object' => $call('object'), 'object_of' => $date,
    'collection' => $call('collection', $call('object', 'ArrayObject'), $int), 'array' => $call('array'),
    'array_of' => $call('array', $int, $string), 'array_list' => $call('array', $int, $int, true), 'array_wrong_key' => $call('array', $int, $call('float')),
    'iterable' => $call('iterable', $date), 'list' => $call('list', $date), 'dict' => $call('dict', $string),
    'array_shape' => $call('arrayShape', $array(['a' => $int, 'b' => $array(['type' => $string, 'optional' => true])])),
    'open_shape' => $call('arrayShape', $array(['a' => $int]), false),
    'extra_shape' => $call('arrayShape', $array([0 => $int]), true, $int, $string),
    'array_key' => $call('arrayKey'), 'object_shape' => $call('objectShape', $array(['a' => $int])),
    'generic' => $call('generic', $call('object', 'ArrayObject'), $string, $date), 'template' => $call('template', 'T'), 'bound_template' => $call('template', 'T', $date),
    'union' => $call('union', $int, $date), 'nullable_union' => $call('union', $int, $string, $call('null')), 'union_of_one' => $call('union', $int, $call('null')),
    'wrong_union' => $call('union', $int, $call('mixed')), 'nullable' => $call('nullable', $date), 'nullable_mixed' => $call('nullable', $call('mixed')),
    'intersection' => $call('intersection', $date, $call('object', 'Countable')), 'from_text' => $call('fromValue', 'a'), 'from_list' => $call('fromValue', $array([1, 'a'])),
    'backed_enum' => $call('enum', TypeIdentifier::class), 'nullable_list' => $call('nullable', $call('list', $int)),
];
$classes = ['Type', ...array_map(static fn (string $file) => 'Type\\'.basename($file, '.php'), glob('/demo/vendor/symfony/type-info/Type/*.php'))];
$values = [null, true, 1, 1.5, 'a', $array([1, 2]), $array(['a' => 1])];
$rows = [];
foreach ($types as $name => $expression) {
    $row = ['name' => $name, 'type' => $expression, 'made' => result(static fn () => build($expression))];
    if (isset($row['made']['gives'])) {
        $type = build($expression);
        $row['instance_of'] = array_values(array_filter($classes, static fn (string $class) => is_a($type, 'Symfony\\Component\\TypeInfo\\'.$class)));
        foreach (['isNullable', 'traverse', 'getTypeIdentifier', 'getClassName', 'getTypes', 'getWrappedType', 'isList', 'getCollectionKeyType', 'getCollectionValueType', 'getBackingType', 'getVariableTypes', 'getName', 'getBound', 'getShape', 'isSealed', 'getExtraKeyType', 'getExtraValueType'] as $method) {
            if (method_exists($type, $method)) {
                $row['methods'][$method] = result(static fn () => $type->$method());
            }
        }
        $row['methods']['traverse_wrapped'] = result(static fn () => $type->traverse(false));
        $row['methods']['traverse_composite'] = result(static fn () => $type->traverse(true, false));
        $row['identified'] = array_map($type->isIdentifiedBy(...), [TypeIdentifier::INT, TypeIdentifier::OBJECT, TypeIdentifier::NULL, 'string', 'DateTimeInterface']);
        $row['satisfied'] = $type->isSatisfiedBy(static fn (Type $t) => 'int' === (string) $t);
        $row['mapped'] = result(static fn () => $type->map(static fn (Type $t) => 'int' === (string) $t ? Type::float() : $t));
        $row['accepts'] = array_map(static fn (mixed $value) => $type->accepts(build($value)), $values);
    }
    $rows[] = $row;
}

echo json_encode(['classes' => $classes, 'values' => $values, 'types' => $rows, 'identifiers' => TypeIdentifier::values(), 'cases' => shown(TypeIdentifier::cases())], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_PRESERVE_ZERO_FRACTION), "\n";
