<?php
// Serialized strings are base64.
//
// Records serialize() of symfony/validator's metadata and constraints, for
// crates/validator's mapping::serialization: the cases of ConstraintTest,
// MemberMetadataTest and ClassMetadataTest (a GetterMetadata stands in for
// MemberMetadataTest's TestMemberMetadata, as in the Rust tests), then the
// ClassMetadata that AttributeLoader builds for each fixture class with
// attributes (the classes validator_fixtures.php records). "error" is the
// class and message of what serialize() threw.
//
//   php oracle/recorders/validator_serialize.php > crates/validator/tests/data/serialize.json

use Symfony\Component\Validator\Constraints\Valid;
use Symfony\Component\Validator\Mapping\ClassMetadata;
use Symfony\Component\Validator\Mapping\GetterMetadata;
use Symfony\Component\Validator\Mapping\Loader\AttributeLoader;
use Symfony\Component\Validator\Tests\Fixtures\ConstraintA;
use Symfony\Component\Validator\Tests\Fixtures\ConstraintB;
use Symfony\Component\Validator\Tests\Fixtures\NestedAttribute\Entity;

// the components the constraints check for (class_exists())
$root = dirname(__DIR__, 2).'/upstream/symfony';
spl_autoload_register(static function (string $class) use ($root): void {
    foreach ([
        'Symfony\\Component\\ExpressionLanguage\\' => 'expression-language',
        'Symfony\\Component\\Intl\\' => 'intl',
        'Symfony\\Component\\PropertyAccess\\' => 'property-access',
        'Symfony\\Component\\Process\\' => 'process',
    ] as $prefix => $dir) {
        if (str_starts_with($class, $prefix)) {
            $file = $root.'/'.$dir.'/'.str_replace('\\', '/', substr($class, strlen($prefix))).'.php';
            if (is_file($file)) {
                require_once $file;
            }
        }
    }
});

// validator_fixtures.php declares the fixture classes and lists them
ob_start();
require __DIR__.'/validator_fixtures.php';
$fixtures = json_decode(ob_get_clean(), true, flags: JSON_THROW_ON_ERROR);

function record(callable $build): array
{
    try {
        return ['serialized' => base64_encode(serialize($build()))];
    } catch (Throwable $e) {
        return ['error' => [$e::class, $e->getMessage()]];
    }
}

$cases = [];
$cases['ConstraintA(foo, bar)'] = record(static fn () => new ConstraintA('foo', 'bar'));
$cases['ConstraintA(foo, bar, [MyGroup])'] = record(static fn () => new ConstraintA('foo', 'bar', ['MyGroup']));
$cases['ConstraintA(foo, bar, [Default])'] = record(static fn () => new ConstraintA('foo', 'bar', ['Default']));
$member = static fn () => new GetterMetadata(Entity::class, 'lastName', 'getLastName');
$cases['member'] = record(static function () use ($member) {
    $metadata = $member();
    $metadata->addConstraint(new ConstraintA('A'));
    $metadata->addConstraint(new ConstraintB(null, ['TestGroup']));

    return $metadata;
});
foreach ([true, false] as $traverse) {
    $cases['member Valid(traverse: '.var_export($traverse, true).')'] = record(static function () use ($member, $traverse) {
        $metadata = $member();
        $metadata->addConstraint(new Valid(traverse: $traverse));

        return $metadata;
    });
}
$cases['class'] = record(static function () {
    $metadata = new ClassMetadata(Entity::class);
    $metadata->addConstraint(new ConstraintA('A'));
    $metadata->addConstraint(new ConstraintB(null, ['TestGroup']));
    $metadata->addPropertyConstraint('firstName', new ConstraintA());
    $metadata->addGetterConstraint('lastName', new ConstraintB());

    return $metadata;
});

$attributes = [];
foreach ($fixtures as $class) {
    if (!$class['attributes'] || 'class' !== $class['kind'] || $class['abstract']) {
        continue;
    }
    $attributes[$class['name']] = record(static function () use ($class) {
        $metadata = new ClassMetadata($class['name']);
        (new AttributeLoader())->loadClassMetadata($metadata);

        return $metadata;
    });
}

echo json_encode(['php' => PHP_VERSION, 'cases' => $cases, 'attributes' => $attributes], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
