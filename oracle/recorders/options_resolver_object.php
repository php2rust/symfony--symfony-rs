<?php
// The resolver as PHP code uses it, as typed JSON (scripts/record.sh
// options-resolver). crates/options-resolver/tests/object.rs builds
// the same cases by name with the PHP object of the port.
//
//   php options_resolver_object.php

require '/demo/vendor/autoload.php';
require __DIR__ . '/lib/typed.php';

use Symfony\Component\OptionsResolver\Options;
use Symfony\Component\OptionsResolver\OptionsResolver;

$cases = [
    'the_setters_give_the_same_object' => static function () {
        $r = new OptionsResolver();

        return $r === $r->setDefault('a', 1)->setRequired('b')->setDefined(['c', 'd'])
            ->setAllowedTypes('a', ['null', 'int'])->setInfo('a', 'text');
    },
    'a_lazy_default_reads_another_option' => static fn () => (new OptionsResolver())
        ->setDefaults(['a' => 2, 'b' => static fn (Options $o) => $o['a'] * 10])
        ->resolve(['a' => 4]),
    'a_lazy_default_gets_the_previous_value' => static fn () => (new OptionsResolver())
        ->setDefault('a', 'x')
        ->setDefault('a', static fn (Options $o, $previous) => $previous . 'y')
        ->resolve(),
    'a_declared_closure_is_lazy' => static fn () => (new OptionsResolver())
        ->setDefaults(['a' => 2, 'b' => static function (Options $o) { return $o['a'] * 10; }])
        ->resolve(['a' => 4]),
    'a_declared_closure_with_a_nullable_type_is_lazy' => static fn () => (new OptionsResolver())
        ->setDefaults(['a' => 2, 'b' => static function (?Options $o) { return $o['a'] * 10; }])
        ->resolve(),
    'a_declared_closure_gets_the_previous_value' => static fn () => (new OptionsResolver())
        ->setDefault('a', 'x')
        ->setDefault('a', static function (Options $o, $previous) { return $previous . 'y'; })
        ->resolve(),
    'a_declared_closure_of_a_union_is_a_value' => static fn () => (new OptionsResolver())
        ->setDefault('a', static function (Options|array $o) { return 1; })
        ->resolve()['a'] instanceof Closure,
    'a_declared_closure_without_a_type_is_a_value' => static fn () => (new OptionsResolver())
        ->setDefault('a', static function ($o) { return 1; })
        ->resolve()['a'] instanceof Closure,
    'a_closure_checks_the_value' => static fn () => (new OptionsResolver())
        ->setDefault('a', 2)
        ->setAllowedValues('a', static fn ($value) => $value > 1)
        ->resolve(['a' => 1]),
    'values_and_closures_are_allowed' => static fn () => (new OptionsResolver())
        ->setDefined('a')
        ->setAllowedValues('a', ['x', static fn ($value) => 3 === $value])
        ->resolve(['a' => 3]),
    'a_normalizer_gets_options_and_value' => static fn () => (new OptionsResolver())
        ->setDefaults(['a' => 1, 'b' => 5])
        ->setNormalizer('a', static fn (Options $o, $value) => $value + $o['b'] + count($o))
        ->resolve(),
    'the_exception_of_a_closure_is_kept' => static fn () => (new OptionsResolver())
        ->setDefault('a', 1)
        ->setNormalizer('a', static fn () => throw new DomainException('from the closure', 7))
        ->resolve(),
    'nested_options' => static fn () => (new OptionsResolver())
        ->setDefault('p', 'parent')
        ->setOptions('n', static function (OptionsResolver $n, Options $parent) {
            $n->setDefault('q', $parent['p'] . '/child');
        })
        ->resolve(),
    'the_configurator' => static function () {
        $r = new OptionsResolver();
        $r->define('a')->default('5')->allowedTypes('string', 'int')->allowedValues('5', 6)
            ->normalize(static fn (Options $o, $value) => (int) $value)->info('text')
            ->define('b')->required()->default(true);

        return [$r->resolve(), $r->getInfo('a'), $r->isRequired('b')];
    },
    'the_lists_of_names' => static function () {
        $r = (new OptionsResolver())->setRequired(['a', 'b'])->setDefault('b', 1)->setDefined('c');

        return [$r->getRequiredOptions(), $r->getMissingOptions(), $r->getDefinedOptions(),
            $r->hasDefault('b'), $r->isRequired('c'), $r->isDefined('c'), $r->getInfo('a')];
    },
    'a_missing_option' => static fn () => (new OptionsResolver())->setRequired('a')->resolve([]),
    'an_undefined_option' => static fn () => (new OptionsResolver())->setDefault('a', 1)->resolve(['b' => 1]),
    'access_outside_of_resolve' => static fn () => (new OptionsResolver())->setDefault('a', 1)['a'],
];

$recorded = [];
foreach ($cases as $name => $case) {
    $recorded[] = ['name' => $name, 'outcome' => typed_call($case)];
}
echo json_encode($recorded, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES), "\n";
