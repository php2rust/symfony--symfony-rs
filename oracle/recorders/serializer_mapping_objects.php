<?php

/*
 * Records the methods of `AttributeMetadata`, `ClassMetadata` and
 * `ClassDiscriminatorMapping`, and an `ObjectNormalizer` that uses an
 * application's own mapping loader, metadata factory and discriminator
 * resolver.
 *
 * Each row of `steps` is [the object, the method, the arguments, what the
 * call gave]; the method `new` makes the object. An argument is a scalar,
 * {"ref": object}, {"path": property path} or {"array": [[key, argument], …]}.
 *
 * Usage: php serializer_mapping_objects.php > crates/serializer/tests/data/mapping_objects.json
 */

require '/demo/vendor/autoload.php';

use Symfony\Component\PropertyAccess\PropertyPath;
use Symfony\Component\Serializer\Encoder\JsonEncoder;
use Symfony\Component\Serializer\Mapping\AttributeMetadata;
use Symfony\Component\Serializer\Mapping\ClassDiscriminatorMapping;
use Symfony\Component\Serializer\Mapping\ClassDiscriminatorResolverInterface;
use Symfony\Component\Serializer\Mapping\ClassMetadata;
use Symfony\Component\Serializer\Mapping\ClassMetadataInterface;
use Symfony\Component\Serializer\Mapping\Factory\ClassMetadataFactory;
use Symfony\Component\Serializer\Mapping\Factory\ClassMetadataFactoryInterface;
use Symfony\Component\Serializer\Mapping\Loader\LoaderChain;
use Symfony\Component\Serializer\Mapping\Loader\LoaderInterface;
use Symfony\Component\Serializer\Normalizer\ObjectNormalizer;
use Symfony\Component\Serializer\Serializer;

/** Gives the class the attributes `shown`, `renamed`, `hidden` and `extra`. */
final class AppLoader implements LoaderInterface
{
    public function loadClassMetadata(ClassMetadataInterface $classMetadata): bool
    {
        foreach (['shown', 'renamed', 'hidden', 'extra'] as $name) {
            $attribute = new AttributeMetadata($name);
            $attribute->addGroup('hidden' === $name ? 'admin' : 'app');
            $classMetadata->addAttributeMetadata($attribute);
        }

        return true;
    }
}

/** Adds a group to the attribute `extra` of the metadata it gets. */
final class AppFactory implements ClassMetadataFactoryInterface
{
    public function __construct(private ClassMetadataFactoryInterface $inner)
    {
    }

    public function getMetadataFor(string|object $value): ClassMetadataInterface
    {
        $metadata = $this->inner->getMetadataFor($value);
        $metadata->getAttributesMetadata()['extra']->addGroup('factory');

        return $metadata;
    }

    public function hasMetadataFor(mixed $value): bool
    {
        return $this->inner->hasMetadataFor($value);
    }
}

/** Gives each `stdClass` the type `app`. */
final class AppResolver implements ClassDiscriminatorResolverInterface
{
    public function getMappingForClass(string $class): ?ClassDiscriminatorMapping
    {
        return \stdClass::class === $class ? new ClassDiscriminatorMapping('kind', ['app' => \stdClass::class]) : null;
    }

    public function getMappingForMappedObject(object|string $object): ?ClassDiscriminatorMapping
    {
        return $this->getMappingForClass(\is_object($object) ? $object::class : $object);
    }

    public function getTypeForMappedObject(object|string $object): ?string
    {
        return $this->getMappingForMappedObject($object)?->getMappedObjectType($object);
    }
}

$objects = [];

$build = function (mixed $part) use (&$build, &$objects): mixed {
    if (!\is_array($part)) {
        return $part;
    }
    if (isset($part['ref'])) {
        return $objects[$part['ref']];
    }
    if (isset($part['path'])) {
        return new PropertyPath($part['path']);
    }
    $array = [];
    foreach ($part['array'] as [$key, $value]) {
        $array[$key] = $build($value);
    }

    return $array;
};

$shown = function (mixed $value) use (&$shown): mixed {
    if (\is_array($value)) {
        return ['array' => array_map(static fn ($key, $value) => [$key, $shown($value)], array_keys($value), $value)];
    }
    if ($value instanceof ClassDiscriminatorMapping) {
        return ['mapping' => $value->getTypeProperty()];
    }

    return match (true) {
        $value instanceof PropertyPath => ['path' => (string) $value],
        \is_object($value) => [$value::class => $value->getName()],
        default => $value,
    };
};

$list = static fn (string ...$values) => ['array' => array_map(null, array_keys($values), $values)];
$ref = static fn (string $name) => ['ref' => $name];

$attribute = AttributeMetadata::class;
$class = ClassMetadata::class;
$mapping = ClassDiscriminatorMapping::class;
$reads = [
    ['getName', []], ['getGroups', []], ['getMaxDepth', []], ['getSerializedName', []],
    ['getSerializedName', [$list('a')]], ['getSerializedName', [$list('zz')]], ['getSerializedNames', []],
    ['getSerializedPath', []], ['getSerializedPath', [$list('a')]], ['getSerializedPaths', []], ['isIgnored', []],
    ['getNormalizationContexts', []], ['getNormalizationContextForGroups', [$list('a', 'b')]],
    ['getNormalizationContextForGroups', [$list('zz')]],
    ['getDenormalizationContexts', []], ['getDenormalizationContextForGroups', [$list('a')]],
];
$classReads = [['getName', []], ['getAttributesMetadata', []], ['getClassDiscriminatorMapping', []]];

$program = [
    ['first', 'new', [$attribute, 'first']],
    ...array_map(static fn ($read) => ['first', ...$read], $reads),
    ['first', 'addGroup', ['a']],
    ['first', 'addGroup', ['a']],
    ['first', 'addGroup', ['b']],
    ['first', 'setMaxDepth', [3]],
    ['first', 'setSerializedName', ['plain']],
    ['first', 'setSerializedName', ['for-a', $list('a')]],
    ['first', 'setSerializedPath', [['path' => '[one][two]']]],
    ['first', 'setSerializedPath', [['path' => '[three]'], $list('a')]],
    ['first', 'setIgnore', [true]],
    ['first', 'setNormalizationContextForGroups', [['array' => [['all', 1], ['x', 1]]]]],
    ['first', 'setNormalizationContextForGroups', [['array' => [['x', 2], ['y', 2]]], $list('a')]],
    ['first', 'setDenormalizationContextForGroups', [['array' => [['in', 'a']]], $list('a', 'b')]],
    ...array_map(static fn ($read) => ['first', ...$read], $reads),
    ['second', 'new', [$attribute, 'first']],
    ['second', 'addGroup', ['c']],
    ['second', 'setMaxDepth', [9]],
    ['second', 'merge', [$ref('first')]],
    ...array_map(static fn ($read) => ['second', ...$read], $reads),
    ['first', 'setMaxDepth', [null]],
    ['first', 'setSerializedName', [null]],
    ['first', 'setSerializedPath', [null]],
    ['first', 'setIgnore', [false]],
    ...array_map(static fn ($read) => ['first', ...$read], $reads),
    ['mapping', 'new', [$mapping, 'kind', ['array' => [['date', 'DateTime'], ['other', 'stdClass']]], 'other']],
    ['mapping', 'getTypeProperty', []],
    ['mapping', 'getTypesMapping', []],
    ['mapping', 'getDefaultType', []],
    ['mapping', 'getClassForType', ['date']],
    ['mapping', 'getClassForType', ['none']],
    ['mapping', 'getMappedObjectType', ['DateTime']],
    ['mapping', 'getMappedObjectType', ['ArrayObject']],
    ['plain', 'new', [$mapping, 'type', ['array' => [['o', 'stdClass']]]]],
    ['plain', 'getDefaultType', []],
    ['class', 'new', [$class, 'stdClass']],
    ...array_map(static fn ($read) => ['class', ...$read], $classReads),
    ['class', 'addAttributeMetadata', [$ref('first')]],
    ['class', 'setClassDiscriminatorMapping', [$ref('mapping')]],
    ...array_map(static fn ($read) => ['class', ...$read], $classReads),
    ['late', 'new', [$attribute, 'late']],
    ['replaced', 'new', [$attribute, 'first']],
    ['replaced', 'addGroup', ['replaced']],
    ['other', 'new', [$class, 'stdClass', $ref('plain')]],
    ['other', 'addAttributeMetadata', [$ref('replaced')]],
    ['other', 'addAttributeMetadata', [$ref('late')]],
    ['class', 'merge', [$ref('other')]],
    ...array_map(static fn ($read) => ['class', ...$read], $classReads),
    // the class holds the objects, not copies
    ['first', 'getGroups', []],
    ['empty', 'new', [$class, 'stdClass']],
    ['empty', 'setClassDiscriminatorMapping', [null]],
    ['empty', 'merge', [$ref('other')]],
    ...array_map(static fn ($read) => ['empty', ...$read], $classReads),
];

$steps = [];
foreach ($program as [$name, $method, $arguments]) {
    if ('new' === $method) {
        $objects[$name] = new $arguments[0](...array_map($build, \array_slice($arguments, 1)));
        $steps[] = [$name, $method, $arguments, null];
        continue;
    }
    $given = $objects[$name]->$method(...array_map($build, $arguments));
    // a method that gives the object back shows as nothing
    $steps[] = [$name, $method, $arguments, $shown($given)];
}

$factory = new AppFactory(new ClassMetadataFactory(new LoaderChain([new AppLoader()])));
$serialized = [];
foreach (['none' => null, 'resolver' => new AppResolver()] as $name => $resolver) {
    $normalizer = new ObjectNormalizer($factory, classDiscriminatorResolver: $resolver);
    $serializer = new Serializer([$normalizer], [new JsonEncoder()]);
    $object = (object) ['shown' => 1, 'renamed' => 2, 'hidden' => 3, 'extra' => 4, 'unknown' => 5];
    foreach ([[], ['groups' => ['app']], ['groups' => ['factory']], ['groups' => ['admin', 'factory']]] as $context) {
        $serialized[] = [$name, $context, $serializer->serialize($object, 'json', $context)];
    }
}

echo json_encode(['steps' => $steps, 'serialized' => $serialized], \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_THROW_ON_ERROR), "\n";
