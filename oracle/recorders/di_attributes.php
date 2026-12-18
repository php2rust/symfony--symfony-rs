<?php
// The objects the DependencyInjection attribute classes build
// (scripts/record.sh di-attributes): for each case, the attribute's
// arguments as an attribute gives them to newInstance() (positional and
// named), and serialize() of the new object. The Rust tests build the
// same objects with crate::attribute::new_instance().
//
// Output: crates/dependency-injection/tests/data/attributes.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL & ~E_DEPRECATED & ~E_USER_DEPRECATED);
require __DIR__.'/lib/di_autoload.php';

$ns = 'Symfony\\Component\\DependencyInjection\\Attribute\\';

$cases = [
    'as_alias_default' => ['AsAlias', []],
    'as_alias_id' => ['AsAlias', ['app.mailer']],
    'as_alias_all_named' => ['AsAlias', ['id' => 'app.mailer', 'public' => true, 'when' => ['dev', 'test'], 'target' => 'mailer']],
    'as_alias_when_string' => ['AsAlias', ['when' => 'prod']],
    'as_alias_positional' => ['AsAlias', ['Foo', false, ['dev'], 'bar']],
    'as_decorator' => ['AsDecorator', ['mailer']],
    'as_decorator_named' => ['AsDecorator', ['decorates' => 'mailer', 'priority' => 5, 'onInvalid' => 3]],
    'as_tag_decorator' => ['AsTagDecorator', ['kernel.event_subscriber']],
    'as_tag_decorator_named' => ['AsTagDecorator', ['tag' => 'app.handler', 'priority' => -2, 'onInvalid' => 0]],
    'as_tagged_item_default' => ['AsTaggedItem', []],
    'as_tagged_item' => ['AsTaggedItem', ['foo', 10]],
    'as_tagged_item_named' => ['AsTaggedItem', ['priority' => 3]],
    'autoconfigure_default' => ['Autoconfigure', []],
    'autoconfigure_named' => ['Autoconfigure', ['tags' => ['app.tag', ['other' => ['a' => 1]]], 'lazy' => true, 'public' => false, 'constructor' => 'create']],
    'autoconfigure_positional' => ['Autoconfigure', [null, [['setFoo' => ['x']]], ['$bar' => 'baz'], 'Some\\Iface', true, false, true, ['p' => 1], ['@factory', 'configure'], null, [['res' => []]]]],
    'autoconfigure_tag_default' => ['AutoconfigureTag', []],
    'autoconfigure_tag' => ['AutoconfigureTag', ['app.handler', ['priority' => 4]]],
    'autoconfigure_tag_named' => ['AutoconfigureTag', ['attributes' => ['x' => 'y']]],
    'autoconfigure_resource_tag_default' => ['AutoconfigureResourceTag', []],
    'autoconfigure_resource_tag' => ['AutoconfigureResourceTag', ['app.resource', ['a' => true]]],
    'exclude' => ['Exclude', []],
    'when' => ['When', ['dev']],
    'when_named' => ['When', ['env' => 'test']],
    'when_not' => ['WhenNot', ['prod']],
    'when_not_named' => ['WhenNot', ['env' => 'dev']],
];

$out = [];
foreach ($cases as $name => [$short, $arguments]) {
    $class = $ns.$short;
    $out[] = [
        'name' => $name,
        'class' => $class,
        'arguments' => serialize($arguments),
        'instance' => serialize(new $class(...$arguments)),
    ];
}

echo json_encode($out, \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_THROW_ON_ERROR), "\n";
