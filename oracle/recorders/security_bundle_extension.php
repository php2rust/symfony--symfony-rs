<?php
// SecurityBundle's MainConfiguration and SecurityExtension::load() on the
// pinned checkouts (lib/upstream_install.php; scripts/record.sh
// security-bundle-extension), with the factories the Rust port has: no
// authenticator factory, and the in-memory user provider factory.
//
// Records:
// - "version": symfony/security-bundle's version (the tree's docUrl());
// - "classes": for each class SecurityExtension and MainConfiguration name
//   (their `use` lists) and the password hasher keys of the cases, its kind
//   (class, interface, enum, trait) or null when PHP does not find it, and
//   the interfaces it implements;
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
// Output: crates/security-bundle/tests/data/extension.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require __DIR__.'/lib/upstream_install.php';
require __DIR__.'/lib/typed.php';
upstream_install('symfony/security-bundle');

use Composer\InstalledVersions;
use Symfony\Bundle\SecurityBundle\DependencyInjection\MainConfiguration;
use Symfony\Bundle\SecurityBundle\DependencyInjection\Security\UserProvider\InMemoryFactory;
use Symfony\Bundle\SecurityBundle\DependencyInjection\SecurityExtension;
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
use Symfony\Component\Security\Core\User\InMemoryUser;
use Symfony\Component\Security\Core\User\PasswordAuthenticatedUserInterface;

$deprecations = [];
set_error_handler(static function (int $type, string $message) use (&$deprecations): bool {
    if (\E_USER_DEPRECATED === $type || \E_DEPRECATED === $type) {
        $deprecations[] = $message;

        return true;
    }

    return false;
});

// The classes SecurityExtension and MainConfiguration name, and the hasher keys.
$names = [InMemoryUser::class, PasswordAuthenticatedUserInterface::class, 'App\\Missing\\User'];
foreach ([SecurityExtension::class, MainConfiguration::class] as $class) {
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

// The extension as the Rust port builds it.
$extension = static function (): SecurityExtension {
    $extension = new SecurityExtension();
    $extension->addUserProviderFactory(new InMemoryFactory());

    return $extension;
};
$configuration = static fn (): MainConfiguration => new MainConfiguration([], [new InMemoryFactory()]);

// The tree.
$configurationCases = [];
$configure = static function (string $name, array $configs) use (&$configurationCases, &$deprecations, $configuration): void {
    $deprecations = [];
    $outcome = typed_call(static fn () => (new Processor())->processConfiguration($configuration(), $configs));
    $configurationCases[] = [$name, typed_value($configs), $outcome, $deprecations];
};

$ux = [
    'password_hashers' => [InMemoryUser::class => 'plaintext'],
    'providers' => ['users' => ['memory' => ['users' => ['kevin' => ['password' => 'pass', 'roles' => ['ROLE_USER']]]]]],
    'firewalls' => ['main' => ['lazy' => true]],
];
$configure('ux kernel', [$ux]);
$configure('empty', [[]]);
$configure('access control', [['firewalls' => ['main' => null], 'access_control' => [
    ['path' => '^/admin', 'roles' => 'ROLE_ADMIN'],
    ['path' => '^/api', 'roles' => ['ROLE_API', 'ROLE_USER'], 'methods' => 'GET, POST', 'ips' => ['127.0.0.1', '::1'], 'port' => 8080, 'host' => 'example\\.com'],
    ['path' => '^/secure', 'requires_channel' => 'https', 'allow_if' => 'is_granted("ROLE_X")'],
]]]);
$configure('role hierarchy', [['firewalls' => ['main' => null], 'role_hierarchy' => ['ROLE_ADMIN' => 'ROLE_USER', 'ROLE_SUPER' => ['ROLE_ADMIN', 'ROLE_ALLOWED_TO_SWITCH']]]]);
$configure('hashers', [['firewalls' => ['main' => null], 'password_hashers' => [
    InMemoryUser::class => ['algorithm' => 'auto', 'cost' => 13],
    'App\\Missing\\User' => 'bcrypt',
    PasswordAuthenticatedUserInterface::class => ['algorithm' => 'pbkdf2', 'hash_algorithm' => 'sha1'],
    'app_hasher' => ['id' => 'my.hasher'],
    'migrating' => ['algorithm' => 'sodium', 'migrate_from' => ['bcrypt']],
    'native' => ['algorithm' => 'native', 'memory_cost' => 64, 'time_cost' => 3],
]]]);
$configure('unknown key', [['unknown' => true]]);
$configure('firewall unknown key', [['firewalls' => ['main' => ['form_login' => true]]]]);

// The extension.
$parameters = [
    'kernel.debug' => false,
    'kernel.charset' => 'UTF-8',
    'kernel.project_dir' => '/tmp/sb',
    'kernel.cache_dir' => '/tmp/sb/var/cache',
    'kernel.build_dir' => '/tmp/sb/var/cache',
    'kernel.bundles_metadata' => [],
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
$case = static function (string $name, array $override, array $configs) use (&$cases, &$baseDump, &$deprecations, $parameters, $dump, $pairs, $extension): void {
    $deprecations = [];
    try {
        $container = new ContainerBuilder(new ParameterBag($override + $parameters));
        $extension()->load($configs, $container);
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

$case('ux kernel', [], [$ux]);
$case('ux kernel debug', ['kernel.debug' => true], [$ux]);
$case('not configured', [], []);
$case('no firewalls', [], [['providers' => ['users' => ['memory' => ['users' => ['a' => ['password' => 'b']]]]]]]);
$case('firewall options', [], [[
    'providers' => [
        'first' => ['memory' => ['users' => ['a' => ['password' => 'b', 'roles' => 'ROLE_A']]]],
        'second' => ['memory' => null],
        'chained' => ['chain' => ['providers' => ['first', 'second']]],
        'custom' => ['id' => 'my.user_provider'],
    ],
    'firewalls' => [
        'dev' => ['pattern' => '^/(_(profiler|wdt)|css|images|js)/', 'security' => false],
        'api' => ['pattern' => '^/api', 'stateless' => true, 'provider' => 'custom', 'methods' => ['GET', 'POST'], 'host' => 'api\\.example\\.com'],
        'admin' => ['request_matcher' => 'my.request_matcher', 'provider' => 'first', 'context' => 'shared', 'user_checker' => 'my.user_checker', 'access_denied_url' => '/denied', 'logout' => ['path' => '/logout', 'target' => '/bye', 'clear_site_data' => ['cookies']]],
        'main' => ['lazy' => true, 'provider' => 'chained', 'context' => 'shared', 'entry_point' => 'my.entry_point', 'access_denied_handler' => 'my.denied_handler', 'switch_user' => true, 'required_badges' => ['CsrfTokenBadge']],
    ],
]]);
$case('two providers without provider', [], [[
    'providers' => ['a' => ['memory' => null], 'b' => ['memory' => null]],
    'firewalls' => ['main' => null],
]]);
$case('unknown provider', [], [[
    'providers' => ['a' => ['memory' => null]],
    'firewalls' => ['main' => ['provider' => 'nope']],
]]);
$case('access control', [], [[
    'providers' => ['a' => ['memory' => null]],
    'firewalls' => ['main' => null],
    'access_control' => [
        ['path' => '^/admin', 'roles' => 'ROLE_ADMIN'],
        ['path' => '^/api', 'roles' => ['ROLE_API', 'ROLE_USER'], 'methods' => 'GET, POST', 'ips' => ['127.0.0.1', '::1'], 'port' => 8080, 'host' => 'example\\.com'],
        ['path' => '^/secure', 'requires_channel' => 'https', 'allow_if' => 'is_granted("ROLE_X")'],
        ['request_matcher' => 'my.matcher', 'roles' => 'ROLE_Y'],
        ['attributes' => ['_route' => 'foo'], 'roles' => 'PUBLIC_ACCESS'],
        ['route' => 'bar', 'roles' => 'PUBLIC_ACCESS'],
    ],
]]);
$case('access control route twice', [], [[
    'providers' => ['a' => ['memory' => null]],
    'firewalls' => ['main' => null],
    'access_control' => [['attributes' => ['_route' => 'foo'], 'route' => 'bar']],
]]);
$case('role hierarchy', [], [[
    'providers' => ['a' => ['memory' => null]],
    'firewalls' => ['main' => null],
    'role_hierarchy' => ['ROLE_ADMIN' => 'ROLE_USER', 'ROLE_SUPER' => ['ROLE_ADMIN', 'ROLE_ALLOWED_TO_SWITCH']],
]]);
$case('hashers', [], [[
    'providers' => ['a' => ['memory' => null]],
    'firewalls' => ['main' => null],
    'password_hashers' => [
        InMemoryUser::class => ['algorithm' => 'auto', 'cost' => 13],
        'App\\Missing\\User' => 'bcrypt',
        PasswordAuthenticatedUserInterface::class => ['algorithm' => 'pbkdf2', 'hash_algorithm' => 'sha1'],
        'app_hasher' => ['id' => 'my.hasher'],
        'migrating' => ['algorithm' => 'sodium', 'migrate_from' => ['bcrypt']],
        'native' => ['algorithm' => 'native', 'memory_cost' => 64, 'time_cost' => 3],
        'argon' => ['algorithm' => 'argon2id'],
        'argon_i' => ['algorithm' => 'argon2i'],
    ],
]]);
$case('decision manager strategy', [], [[
    'providers' => ['a' => ['memory' => null]],
    'firewalls' => ['main' => null],
    'access_decision_manager' => ['strategy' => 'unanimous', 'allow_if_all_abstain' => true],
]]);
$case('decision manager service', [], [[
    'providers' => ['a' => ['memory' => null]],
    'firewalls' => ['main' => null],
    'access_decision_manager' => ['service' => 'my.manager'],
]]);
$case('decision manager strategy service', [], [[
    'providers' => ['a' => ['memory' => null]],
    'firewalls' => ['main' => null],
    'access_decision_manager' => ['strategy_service' => 'my.strategy'],
]]);
$case('session fixation and errors', [], [[
    'providers' => ['a' => ['memory' => null]],
    'firewalls' => ['main' => null],
    'session_fixation_strategy' => 'none',
    'expose_security_errors' => 'all',
    'access_denied_url' => '/denied',
]]);

$json = json_encode([
    'version' => InstalledVersions::getVersion('symfony/security-bundle'),
    'classes' => $classes,
    'dump' => (new YamlReferenceDumper())->dump($configuration()),
    'configuration' => $configurationCases,
    'parameters' => typed_value($parameters),
    'base' => array_map($pairs, $baseDump),
    'cases' => $cases,
], \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_THROW_ON_ERROR);
echo $json, "\n";
