<?php

/*
 * Records the exceptions of the Serializer that PHP code makes with `new`, and
 * those that an application's denormalizer throws or adds to the errors that
 * the Serializer collects.
 *
 * An argument is a scalar, {"array": [argument, …]}, {"object": class} (an
 * object of PHP), or {"new": [class, arguments]} (an exception).
 *
 * Usage: php serializer_exception_objects.php > crates/serializer/tests/data/exception_objects.json
 */

require '/demo/vendor/autoload.php';

use Symfony\Component\Serializer\Exception as E;
use Symfony\Component\Serializer\Normalizer\DenormalizerInterface;
use Symfony\Component\Serializer\Serializer;

$build = static function (mixed $part) use (&$build): mixed {
    if (!\is_array($part)) {
        return $part;
    }
    if (isset($part['array'])) {
        return array_map($build, $part['array']);
    }
    if (isset($part['object'])) {
        return new $part['object']();
    }
    [$class, $arguments] = $part['new'];
    $arguments = array_map($build, $arguments);

    return 'unexpected' === $class ? E\NotNormalizableValueException::createForUnexpectedDataType(...$arguments) : new $class(...$arguments);
};

$methods = ['getExtraAttributes', 'getMissingConstructorArguments', 'getClass', 'getCurrentType', 'getExpectedTypes', 'getPath', 'canUseMessageForUser', 'getData', 'getNotNormalizableValueErrors', 'getExtraAttributesError'];
$parents = [
    E\ExceptionInterface::class, E\RuntimeException::class, E\UnexpectedValueException::class, E\InvalidArgumentException::class,
    E\NotEncodableValueException::class, 'Exception', 'Throwable', 'RuntimeException', 'LogicException', 'InvalidArgumentException', 'UnexpectedValueException',
];

$shown = static function (mixed $value) use (&$shown, $methods, $parents): mixed {
    if (\is_array($value)) {
        return array_map($shown, $value);
    }
    if (!$value instanceof Throwable) {
        return $value;
    }
    $row = ['class' => $value::class, 'message' => $value->getMessage(), 'code' => $value->getCode(), 'previous' => $shown($value->getPrevious())];
    foreach ($methods as $method) {
        if (method_exists($value, $method)) {
            $row[$method] = $shown($value->$method());
        }
    }
    if (isset($value->property)) {
        $row['property'] = $value->property;
    }
    $row['instance_of'] = array_values(array_filter($parents, static fn ($parent) => $value instanceof $parent));

    return $row;
};

$new = static fn (string $class, mixed ...$arguments) => ['new' => [$class, $arguments]];
$array = static fn (mixed ...$values) => ['array' => $values];
$inner = $new('DomainException', 'inner', 4);
$made = [
    ['new' => ['unexpected', ['of an int', 5, $array('string', 'null')]]],
    ['new' => ['unexpected', ['of an object', ['object' => 'ArrayObject'], $array('int'), 'a.b', true, 9, $inner]]],
    ['new' => ['unexpected', ['of null', null, $array()]]],
    $new(E\NotNormalizableValueException::class),
    $new(E\NotNormalizableValueException::class, 'plain', 3, $inner),
    $new(E\NotNormalizableValueException::class, 'all', 3, null, 'int', $array('float'), 'path', true),
    $new(E\ExtraAttributesException::class, $array('one')),
    $new(E\ExtraAttributesException::class, $array('one', 'two'), $inner),
    $new(E\MissingConstructorArgumentsException::class, 'missing'),
    $new(E\MissingConstructorArgumentsException::class, 'missing', 2, $inner, $array('a', 'b'), 'stdClass'),
    $new(E\UnexpectedPropertyException::class, 'name', $inner),
    $new(E\PartialDenormalizationException::class, 'data', $array($new(E\NotNormalizableValueException::class, 'first'))),
    $new(
        E\PartialDenormalizationException::class,
        null,
        $array(),
        $array($new(E\ExtraAttributesException::class, $array('x')), $new(E\ExtraAttributesException::class, $array('y', 'z'))),
    ),
];
foreach (['BadMethodCall', 'CircularReference', 'InvalidArgument', 'Logic', 'Mapping', 'NotEncodableValue', 'Runtime', 'UnexpectedValue', 'Unsupported', 'UnsupportedFormat'] as $name) {
    $made[] = $new(E::class.'\\'.$name.'Exception', $name, 7, $inner);
}

/** Throws the exception of the data, or adds it to the collected errors. */
final class AppDenormalizer implements DenormalizerInterface
{
    public function __construct(private Closure $build)
    {
    }

    public function getSupportedTypes(?string $format): array
    {
        return ['stdClass' => true];
    }

    public function supportsDenormalization(mixed $data, string $type, ?string $format = null, array $context = []): bool
    {
        return true;
    }

    public function denormalize(mixed $data, string $type, ?string $format = null, array $context = []): mixed
    {
        foreach ($data as [$key, $error]) {
            $error = ($this->build)($error);
            if (!isset($context[$key])) {
                throw $error;
            }
            $context[$key][] = $error;
        }

        return count($context['not_normalizable_value_exceptions'] ?? []).'/'.count($context['extra_attributes_exceptions'] ?? []);
    }
}

$unexpected = static fn (string $message, ?string $path) => ['not_normalizable_value_exceptions', ['new' => ['unexpected', [$message, 1, $array('string'), $path, true]]]];
$extra = static fn (string ...$names) => ['extra_attributes_exceptions', $new(E\ExtraAttributesException::class, $array(...$names))];
$all = ['collect_denormalization_errors' => true, 'collect_extra_attributes_errors' => true];
$runs = [
    [[], []],
    [[], $all],
    [[$unexpected('thrown', 'a')], []],
    [[$unexpected('one', 'a'), $unexpected('the same path', 'a'), $unexpected('no path', null), $unexpected('two', 'b')], $all],
    [[$unexpected('one', 'a'), $extra('x')], ['collect_denormalization_errors' => true]],
    [[$unexpected('one', 'a'), $extra('x'), $extra('y')], $all],
    [[$extra('x')], []],
    [[['other', $inner]], $all],
    [[['other', $new(E\MissingConstructorArgumentsException::class, 'missing', 2, $inner, $array('a'), 'stdClass')]], $all],
];

$collected = [];
foreach ($runs as [$data, $context]) {
    $serializer = new Serializer([new AppDenormalizer($build)]);
    try {
        $result = ['gives' => $serializer->denormalize($data, 'stdClass', null, $context)];
    } catch (Throwable $e) {
        $result = ['throws' => $shown($e)];
    }
    $collected[] = [$data, $context, $result];
}

echo json_encode(
    ['made' => array_map(static fn ($part) => [$part, $shown($build($part))], $made), 'collected' => $collected],
    \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_THROW_ON_ERROR,
), "\n";
