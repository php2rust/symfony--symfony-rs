<?php
// TwigBundle's Configuration tree and TwigExtension::load() on the demo's
// Composer install (scripts/record.sh twig-bundle-extension), in a container
// made as TwigExtensionTest::createContainer() makes it.
//
// Records:
// - "version": symfony/twig-bundle's installed version (the tree's docUrl());
// - "classes": for each class TwigExtension and its Configuration name (their
//   `use` lists), its kind (class, interface, enum, trait) or null when PHP
//   does not find it, and the interfaces it implements;
// - "dump": YamlReferenceDumper's output for the tree;
// - "configuration": [name, configs, outcome, deprecations] where the outcome
//   is the processed configuration (lib/typed.php) or ["throws", class,
//   message];
// - "parameters": the container's parameters before the load;
// - "base": the container after the first case's load: every definition,
//   alias, parameter, autoconfigured interface and attribute;
// - "cases": [name, parameters, configs, outcome, deprecations] where the
//   parameters are those that differ from "parameters" and the outcome is
//   what differs from "base" (definitions, aliases, parameters,
//   autoconfigured interfaces changed or added, and the ids removed) or the
//   exception's class and message.
//
// Paths are written from ROOT: the fixture project is ROOT/project and the
// fixture bundles ROOT/<name>.
//
// Output: crates/twig-bundle/tests/data/extension.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require '/demo/vendor/autoload.php';
require __DIR__.'/lib/typed.php';

use Composer\InstalledVersions;
use Symfony\Bundle\TwigBundle\DependencyInjection\Configuration;
use Symfony\Bundle\TwigBundle\DependencyInjection\TwigExtension;
use Symfony\Component\Config\Definition\Dumper\YamlReferenceDumper;
use Symfony\Component\Config\Definition\Processor;
use Symfony\Component\DependencyInjection\Argument\AbstractArgument;
use Symfony\Component\DependencyInjection\Argument\BoundArgument;
use Symfony\Component\DependencyInjection\Argument\IteratorArgument;
use Symfony\Component\DependencyInjection\Argument\ServiceClosureArgument;
use Symfony\Component\DependencyInjection\Argument\ServiceLocatorArgument;
use Symfony\Component\DependencyInjection\Argument\TaggedIteratorArgument;
use Symfony\Component\DependencyInjection\ChildDefinition;
use Symfony\Component\DependencyInjection\ContainerBuilder;
use Symfony\Component\DependencyInjection\Definition;
use Symfony\Component\DependencyInjection\Parameter;
use Symfony\Component\DependencyInjection\ParameterBag\ParameterBag;
use Symfony\Component\DependencyInjection\Reference;
use Symfony\Component\ExpressionLanguage\Expression;

$root = '/tmp/tb';

// The fixture project and bundles: AcmeBundle with Resources/views and an
// override in the project, OtherBundle with templates/, Foo (no Bundle
// suffix) with both, NoViewsBundle with neither; a project directory with
// percent signs.
foreach ([
    'project/templates/layout.html.twig',
    'project/templates/bundles/AcmeBundle/layout.html.twig',
    'project/templates/bundles/NoViewsBundle/layout.html.twig',
    'project/other/layout.html.twig',
    'AcmeBundle/Resources/views/layout.html.twig',
    'OtherBundle/templates/layout.html.twig',
    'Foo/Resources/views/layout.html.twig',
    'Foo/templates/layout.html.twig',
    'my%2Fother%2Fbranch/templates/layout.html.twig',
] as $file) {
    @mkdir(dirname("$root/$file"), 0777, true);
    touch("$root/$file");
}

$deprecations = [];
set_error_handler(static function (int $type, string $message) use (&$deprecations): bool {
    if (\E_USER_DEPRECATED === $type || \E_DEPRECATED === $type) {
        $deprecations[] = $message;

        return true;
    }

    return false;
});

// The classes TwigExtension and its Configuration name.
$names = [];
foreach ([TwigExtension::class, Configuration::class] as $class) {
    $source = file_get_contents((new ReflectionClass($class))->getFileName());
    preg_match_all('/^use ([^ ;]+)(?: as \w+)?;$/m', $source, $m);
    array_push($names, ...$m[1]);
}
$classes = [];
foreach (array_unique($names) as $name) {
    $kind = match (true) {
        enum_exists($name) => 'enum',
        class_exists($name) => 'class',
        interface_exists($name) => 'interface',
        trait_exists($name) => 'trait',
        default => null,
    };
    $classes[] = [$name, $kind, null === $kind ? [] : (new ReflectionClass($name))->getInterfaceNames()];
}

// The tree.
$configurationCases = [];
$configure = static function (string $name, array $configs) use (&$configurationCases, &$deprecations): void {
    $deprecations = [];
    $outcome = typed_call(static fn () => (new Processor())->processConfiguration(new Configuration(), $configs));
    $configurationCases[] = [$name, typed_value($configs), $outcome, $deprecations];
};
// ConfigurationTest's inputs
$configure('default', [[]]);
$configure('no duplicate default form resources', [['form_themes' => ['form_div_layout.html.twig']]]);
$configure('globals are not normalized', [['globals' => ['some-global' => true]]]);
$configure('array keys in globals are not normalized', [['globals' => ['global' => ['some-key' => 'some-value']]]]);
$configure('null paths', [['paths' => null]]);
// form_themes
$configure('form themes appended', [['form_themes' => ['a.html.twig', 'b.html.twig']]]);
$configure('form themes keyed', [['form_themes' => ['x' => 'a.html.twig', 'b.html.twig']]]);
$configure('form themes default later', [['form_themes' => ['a.html.twig', 'form_div_layout.html.twig']]]);
$configure('form themes merged', [['form_themes' => ['a.html.twig']], ['form_themes' => ['b.html.twig']]]);
$configure('form theme singular', [['form_theme' => ['a.html.twig']]]);
$configure('form themes string', [['form_themes' => 'a.html.twig']]);
// globals
$configure('globals', [['globals' => [
    'service' => '@my.service',
    'escaped' => '@@not.a.service',
    'plain' => 'text',
    'int' => 3,
    'float' => 2.5,
    'null' => null,
    'list' => [1, 2],
    'value' => ['value' => 'v'],
    'id type' => ['id' => 'svc', 'type' => 'service'],
    'type id' => ['type' => 'service', 'id' => 'svc'],
    'id only' => ['id' => 'svc'],
    'key' => ['key' => 'x'],
    'empty' => [],
]]]);
$configure('globals bad type', [['globals' => ['g' => ['id' => 'svc', 'type' => 'other']]]]);
$configure('globals xml', [['global' => [['key' => 'a', 'value' => 'b'], ['key' => 'c', 'id' => 'svc', 'type' => 'service']]]]);
$configure('globals merged', [['globals' => ['a' => 1]], ['globals' => ['b' => 2, 'a' => 3]]]);
// options
$configure('options', [[
    'autoescape_service' => 'my.guesser',
    'autoescape_service_method' => 'guess',
    'cache' => false,
    'charset' => 'ISO-8859-1',
    'debug' => true,
    'strict_variables' => false,
    'auto_reload' => true,
    'optimizations' => 0,
    'default_path' => '/some/path',
]]);
$configure('optimizations too small', [['optimizations' => -2]]);
$configure('optimizations string', [['optimizations' => 'all']]);
$configure('debug string', [['debug' => 'yes']]);
$configure('file name pattern string', [['file_name_pattern' => '*.twig']]);
$configure('file name pattern list', [['file_name_pattern' => ['*.twig', '*.html']]]);
$configure('file name pattern int', [['file_name_pattern' => 5]]);
// paths
$configure('paths', [['paths' => ['path1', 'path2', 'namespaced_path1' => 'namespace1', '12' => 'ns', '0x' => null]]]);
$configure('paths xml', [['path' => [['value' => 'a', 'namespace' => 'n'], ['value' => 'b'], ['namespace' => 'c'], ['value' => '7', 'namespace' => 'x']]]]);
$configure('paths xml bool', [['paths' => [['value' => true, 'namespace' => 'n']]]]);
$configure('paths xml array', [['paths' => [['value' => ['x'], 'namespace' => 'n']]]]);
$configure('paths merged', [['paths' => ['a' => 'x']], ['paths' => ['b' => 'y', 'a' => 'z']]]);
$configure('paths string', [['paths' => 'p']]);
// date, number_format, mailer
$configure('formats', [['date' => ['format' => 'Y-m-d', 'interval_format' => '%d', 'timezone' => 'Europe/Berlin'], 'number_format' => ['decimals' => 2, 'decimal_point' => ',', 'thousands_separator' => '.']]]);
$configure('decimals string', [['number_format' => ['decimals' => '2']]]);
$configure('date unknown', [['date' => ['other' => 1]]]);
$configure('mailer', [['mailer' => ['html_to_text_converter' => 'my_converter']]]);
$configure('mailer empty', [['mailer' => []]]);
$configure('unknown option', [['unknown' => true]]);

// The extension.
$parameters = [
    'kernel.cache_dir' => "$root/project/var",
    'kernel.build_dir' => "$root/project/var",
    'kernel.project_dir' => "$root/project",
    'kernel.charset' => 'UTF-8',
    'kernel.debug' => false,
    'kernel.bundles' => [
        'AcmeBundle' => 'Acme\AcmeBundle',
        'OtherBundle' => 'Other\OtherBundle',
        'Foo' => 'Foo\Foo',
        'NoViewsBundle' => 'NoViews\NoViewsBundle',
    ],
    'kernel.bundles_metadata' => [
        'AcmeBundle' => ['namespace' => 'Acme', 'path' => "$root/AcmeBundle"],
        'OtherBundle' => ['namespace' => 'Other', 'path' => "$root/OtherBundle"],
        'Foo' => ['namespace' => 'Foo', 'path' => "$root/Foo"],
        'NoViewsBundle' => ['namespace' => 'NoViews', 'path' => "$root/NoViewsBundle"],
    ],
];

$definition = null;
$value = static function (mixed $v) use (&$value, &$definition): mixed {
    if ($v instanceof Reference) {
        return ['ref', (string) $v, $v->getInvalidBehavior()];
    }
    if ($v instanceof Definition) {
        return ['def', $definition($v, null)];
    }
    if ($v instanceof Parameter) {
        return ['param', (string) $v];
    }
    if ($v instanceof BoundArgument) {
        // Its identifier counts every BoundArgument made: left out.
        [$bound, , $used, $type, $file] = $v->getValues();

        return ['bound', $value($bound), $used, $type, $file];
    }
    if ($v instanceof AbstractArgument) {
        return ['abstract', $v->getText()];
    }
    if ($v instanceof ServiceClosureArgument) {
        return ['closure', $value($v->getValues())];
    }
    if ($v instanceof TaggedIteratorArgument) {
        return ['tagged', $v->getTag(), $v->getIndexAttribute(), $v->getDefaultIndexMethod(), $v->needsIndexes(), $v->getDefaultPriorityMethod(), $v->getExclude(), $v->excludeSelf()];
    }
    if ($v instanceof ServiceLocatorArgument) {
        $tagged = $v->getTaggedIteratorArgument();

        return ['locator', null === $tagged ? $value($v->getValues()) : $value($tagged)];
    }
    if ($v instanceof IteratorArgument) {
        return ['iterator', $value($v->getValues())];
    }
    if ($v instanceof Expression) {
        return ['expr', (string) $v];
    }
    if (\is_array($v)) {
        $out = [];
        foreach ($v as $k => $x) {
            $out[] = [$k, $value($x)];
        }

        return ['array', $out];
    }
    if (\is_object($v)) {
        return ['object', $v::class];
    }

    return $v;
};

$definition = static function (Definition $d, ?string $id) use ($value): array {
    $deprecation = $d->isDeprecated() ? array_values($d->getDeprecation($id ?? 'inline')) : null;

    return [
        'class' => $d->getClass(),
        'parent' => $d instanceof ChildDefinition ? $d->getParent() : null,
        'public' => $d->isPublic(),
        'shared' => $d->isShared(),
        'synthetic' => $d->isSynthetic(),
        'abstract' => $d->isAbstract(),
        'lazy' => $d->isLazy(),
        'autowired' => $d->isAutowired(),
        'autoconfigured' => $d->isAutoconfigured(),
        'deprecation' => $deprecation,
        'factory' => $value($d->getFactory()),
        'configurator' => $value($d->getConfigurator()),
        'file' => $d->getFile(),
        'arguments' => $value($d->getArguments()),
        'calls' => $value($d->getMethodCalls()),
        'properties' => $value($d->getProperties()),
        'tags' => $value($d->getTags()),
        'decorated' => $d->getDecoratedService(),
        'errors' => $d->getErrors(),
        'changes' => $value($d->getChanges()),
        'bindings' => $value($d->getBindings()),
    ];
};

// The container, as maps from id (or name) to its dump.
$dump = static function (ContainerBuilder $c) use ($definition, $value): array {
    $definitions = [];
    foreach ($c->getDefinitions() as $id => $d) {
        $definitions[$id] = $definition($d, $id);
    }
    $aliases = [];
    foreach ($c->getAliases() as $id => $a) {
        $aliases[$id] = [(string) $a, $a->isPublic(), $a->isDeprecated() ? array_values($a->getDeprecation($id)) : null];
    }
    $parameters = [];
    foreach ($c->getParameterBag()->all() as $name => $v) {
        $parameters[$name] = $value($v);
    }
    $instanceof = [];
    foreach ($c->getAutoconfiguredInstanceof() as $class => $d) {
        $instanceof[$class] = $definition($d, null);
    }
    $attributes = [];
    foreach ($c->getAttributeAutoconfigurators() as $class => $configurators) {
        $attributes[$class] = \count($configurators);
    }

    return compact('definitions', 'aliases', 'parameters', 'instanceof', 'attributes');
};

// [key => value] maps as ordered [key, value] pairs.
$pairs = static function (array $map): array {
    $out = [];
    foreach ($map as $k => $v) {
        $out[] = [$k, $v];
    }

    return $out;
};

$cases = [];
$baseDump = null;
$case = static function (string $name, array $override, array $configs) use (&$cases, &$baseDump, &$deprecations, $parameters, $dump, $pairs): void {
    $deprecations = [];
    try {
        $container = new ContainerBuilder(new ParameterBag($override + $parameters));
        (new TwigExtension())->load($configs, $container);
        $triggered = $deprecations;
    } catch (\Throwable $e) {
        $cases[] = [$name, typed_value($override), typed_value($configs), ['throws', $e::class, $e->getMessage()], $deprecations];

        return;
    }
    $current = $dump($container);
    if (null === $baseDump) {
        $baseDump = $current;
        $cases[] = [$name, typed_value($override), typed_value($configs), ['base'], $triggered];

        return;
    }
    $delta = [];
    foreach ($current as $section => $map) {
        $changed = [];
        foreach ($map as $id => $v) {
            if (!\array_key_exists($id, $baseDump[$section]) || $baseDump[$section][$id] !== $v) {
                $changed[] = [$id, $v];
            }
        }
        $removed = array_values(array_map('strval', array_keys(array_diff_key($baseDump[$section], $map))));
        $delta[$section] = ['changed' => $changed, 'removed' => $removed];
    }
    $cases[] = [$name, typed_value($override), typed_value($configs), ['delta', $delta], $triggered];
};

$build = ['kernel.build_dir' => "$root/project/build"];

// TwigExtensionTest's inputs (its fixtures, with the project's templates)
$case('empty', [], [[]]);
$full = [
    'form_themes' => ['MyBundle::form.html.twig'],
    'globals' => ['foo' => '@bar', 'baz' => '@@qux', 'pi' => 3.14, 'bad' => ['key' => 'foo']],
    'auto_reload' => false,
    'charset' => 'ISO-8859-1',
    'debug' => true,
    'strict_variables' => true,
    'default_path' => '%kernel.project_dir%/templates',
    'paths' => ['path1', 'path2', 'namespaced_path1' => 'namespace1', 'namespaced_path2' => 'namespace2'],
];
$case('full', [], [$full]);
$case('full build dir', $build, [$full]);
$case('full extra', [], [$full, ['paths' => ['namespaced_path3' => 'namespace3']]]);
$case('no cache', [], [['cache' => false]]);
$case('no cache build dir', $build, [['cache' => false]]);
$case('path cache', [], [['cache' => 'random-path']]);
$case('prod cache', [], [['cache' => true, 'auto_reload' => false]]);
$case('prod cache build dir', $build, [['cache' => true, 'auto_reload' => false]]);
$case('custom escaping guesser', [], [['autoescape_service' => 'my_project.some_bundle.template_escaping_guesser', 'autoescape_service_method' => 'guess']]);
$case('escaping guesser invoke', [], [['autoescape_service' => 'my.guesser']]);
$case('formats', [], [['date' => ['format' => 'Y-m-d', 'interval_format' => '%d', 'timezone' => 'Europe/Berlin'], 'number_format' => ['decimals' => 2, 'decimal_point' => ',', 'thousands_separator' => '.']]]);
$case('globals types', [], [['globals' => ['array' => [], 'false' => false, 'float' => 2.0, 'integer' => 3, 'null' => null, 'string' => 'foo', 'true' => true]]]);
$case('mailer converter', [], [['mailer' => ['html_to_text_converter' => 'my_converter']]]);
$case('mailer converter empty', [], [['mailer' => ['html_to_text_converter' => '']]]);
$case('default path with percent signs', ['kernel.project_dir' => str_replace('%', '%%', "$root/my%2Fother%2Fbranch")], [['default_path' => '%kernel.project_dir%/templates']]);
// The rest of load()
$case('debug', ['kernel.debug' => true], [[]]);
$case('debug build dir', ['kernel.debug' => true] + $build, [[]]);
$case('auto reload build dir', $build, [['auto_reload' => true]]);
$case('auto reload parameter build dir', ['kernel.debug' => true] + $build, [['auto_reload' => '%kernel.debug%']]);
$case('build dir', $build, [[]]);
$case('cache string true', $build, [['cache' => 'true']]);
$case('other default path', [], [['default_path' => '%kernel.project_dir%/other']]);
$case('missing default path', [], [['default_path' => "$root/missing"]]);
$case('file name pattern', [], [['file_name_pattern' => '*.html.twig']]);
$case('optimizations', [], [['optimizations' => 0]]);
$case('globals service', [], [['globals' => ['s' => ['id' => 'svc', 'type' => 'service'], 'v' => ['value' => 'x']]]]);
$case('no bundles', ['kernel.bundles_metadata' => []], [[]]);
$case('bundles metadata missing', ['kernel.bundles_metadata' => null], [[]]);
$case('bad option', [], [['optimizations' => -3]]);

$json = json_encode([
    'version' => InstalledVersions::getVersion('symfony/twig-bundle'),
    'classes' => $classes,
    'dump' => (new YamlReferenceDumper())->dump(new Configuration()),
    'configuration' => $configurationCases,
    'parameters' => typed_value($parameters),
    'base' => array_map($pairs, $baseDump),
    'cases' => $cases,
], \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_THROW_ON_ERROR);
echo str_replace($root, 'ROOT', $json), "\n";
