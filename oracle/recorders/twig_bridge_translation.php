<?php
// symfony/twig-bridge's TranslationExtension without a translator (the
// TranslatorTrait one getTranslator() makes): trans() and
// createTranslatable() on messages, parameters, counts, translatable
// messages and the arguments upstream refuses
// (scripts/record.sh twig-bridge-translation; mounts twig/twig from
// php2rust's twig checkout).
//
// Records, for each case: ["returns", value] or ["throws", class, message];
// a TranslatableMessage is returned as its message, parameters and domain.
//
// Output: crates/twig-bridge/tests/data/translation.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require __DIR__.'/lib/upstream_install.php';
upstream_install('symfony/twig-bridge');

use Symfony\Bridge\Twig\Extension\TranslationExtension;
use Symfony\Component\Translation\TranslatableMessage;

$stringable = new class {
    public function __toString(): string
    {
        return 'Hello %name%';
    }
};

$extension = new TranslationExtension();
$outcome = static function (callable $f): array {
    try {
        $result = $f();
        if ($result instanceof TranslatableMessage) {
            $result = ['message' => $result->getMessage(), 'parameters' => $result->getParameters(), 'domain' => $result->getDomain()];
        }

        return ['returns', $result];
    } catch (\Throwable $e) {
        return ['throws', $e::class, $e->getMessage()];
    }
};

$plural = '{0} no apples|{1} one apple|]1,Inf[ %count% apples';
$cases = [
    'message' => fn () => $extension->trans('Hello'),
    'parameters' => fn () => $extension->trans('Hello %name%', ['%name%' => 'Fabien']),
    'domain_and_locale' => fn () => $extension->trans('Hello %name%', ['%name%' => 'Fabien'], 'messages', 'fr'),
    'count_0' => fn () => $extension->trans($plural, [], null, null, 0),
    'count_1' => fn () => $extension->trans($plural, [], null, null, 1),
    'count_5' => fn () => $extension->trans($plural, [], null, null, 5),
    'count_parameter_wins' => fn () => $extension->trans($plural, ['%count%' => 3], null, null, 7),
    'plural_without_count' => fn () => $extension->trans($plural, ['%count%' => 2]),
    'russian_plural' => fn () => $extension->trans('%count% яблоко|%count% яблока|%count% яблок', [], null, 'ru', 22),
    'empty' => fn () => $extension->trans(''),
    'null' => fn () => $extension->trans(null),
    'stringable' => fn () => $extension->trans($stringable, ['%name%' => 'Rust']),
    'string_arguments' => fn () => $extension->trans('Hello', 'fr'),
    'translatable' => fn () => $extension->trans(new TranslatableMessage('Hello %name%', ['%name%' => 'Fabien'])),
    'translatable_locale' => fn () => $extension->trans(new TranslatableMessage('Hello %name%', ['%name%' => 'Fabien']), 'fr'),
    'translatable_nested' => fn () => $extension->trans(new TranslatableMessage('Hello %name%', ['%name%' => new TranslatableMessage('dear %who%', ['%who%' => 'Fabien'])])),
    'translatable_empty' => fn () => $extension->trans(new TranslatableMessage('')),
    'translatable_array_arguments' => fn () => $extension->trans(new TranslatableMessage('Hello'), ['%name%' => 'Fabien']),
    'translatable_empty_arguments' => fn () => $extension->trans(new TranslatableMessage('Hello'), []),
    'create_translatable' => fn () => $extension->createTranslatable('Hello %name%', ['%name%' => 'Fabien'], 'admin'),
    'create_translatable_defaults' => fn () => $extension->createTranslatable('Hello'),
];

$out = [];
foreach ($cases as $name => $case) {
    $out[$name] = $outcome($case);
}

echo json_encode($out, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_THROW_ON_ERROR)."\n";
