<?php
// Records what symfony/validator does with deeply nested objects, for
// crates/validator/tests/validator/depth_test.rs. PHP's call stack is not
// the thread's stack, so the validator follows `Valid` through a chain of
// objects as long as the 511 objects that the Serializer reads from JSON.
// Arrays that the application made have no limit: 3,000 of them, one in
// the other. Prints JSON.
//
// The validator is RecursiveValidatorTest's (FakeMetadataFactory, Entity).
// `reference` has `Valid` and `NotNull`, so the one violation is at the
// end of the chain: its property path shows that the validator went there.
//
//   objects: `levels` + 1 entities, each in the `reference` of the one
//            before.
//   arrays:  two entities, the second in `levels` arrays in the
//            `reference` of the first.
//
//   scripts/record.sh validator-depth

require __DIR__.'/lib/upstream_install.php';

upstream_install('symfony/validator');

use Symfony\Component\Translation\IdentityTranslator;
use Symfony\Component\Validator\Constraints\NotNull;
use Symfony\Component\Validator\Constraints\Valid;
use Symfony\Component\Validator\ConstraintValidatorFactory;
use Symfony\Component\Validator\Context\ExecutionContextFactory;
use Symfony\Component\Validator\Mapping\ClassMetadata;
use Symfony\Component\Validator\Tests\Fixtures\FakeMetadataFactory;
use Symfony\Component\Validator\Tests\Fixtures\NestedAttribute\Entity;
use Symfony\Component\Validator\Validator\RecursiveValidator;

$metadata = new ClassMetadata(Entity::class);
$metadata->addPropertyConstraint('reference', new Valid());
$metadata->addPropertyConstraint('reference', new NotNull());
$metadataFactory = new FakeMetadataFactory();
$metadataFactory->addMetadata($metadata);

$translator = new IdentityTranslator();
$translator->setLocale('en');
$validator = new RecursiveValidator(new ExecutionContextFactory($translator), $metadataFactory, new ConstraintValidatorFactory());

$shapes = [
    'objects' => [1, 50, 200, 510],
    'arrays' => [1, 50, 200, 510, 3000],
];

$cases = [];
foreach ($shapes as $shape => $allLevels) {
    foreach ($allLevels as $levels) {
        $root = new Entity();
        if ('objects' === $shape) {
            $current = $root;
            for ($i = 0; $i < $levels; ++$i) {
                $current->reference = new Entity();
                $current = $current->reference;
            }
        } else {
            $value = new Entity();
            for ($i = 0; $i < $levels; ++$i) {
                $value = [$value];
            }
            $root->reference = $value;
        }
        $violations = [];
        foreach ($validator->validate($root) as $violation) {
            $violations[] = [
                'message' => $violation->getMessage(),
                'path' => $violation->getPropertyPath(),
            ];
        }
        $cases[] = ['shape' => $shape, 'levels' => $levels, 'violations' => $violations];
    }
}

echo json_encode(['php' => \PHP_VERSION, 'cases' => $cases], \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_THROW_ON_ERROR), "\n";
