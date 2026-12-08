<?php
// FrameworkBundle's FrameworkExtension::load() on the demo's Composer install
// (scripts/record.sh framework-bundle-extension), in a container made as
// FrameworkExtensionTestCase::createContainer() makes it (ServicesBundle's
// extension loaded first).
//
// Records:
// - "classes": for each class FrameworkExtension names (its `use` list and
//   the extra names below, with the constraint validators validator.php
//   loads), its kind (class, interface, enum, trait) or null when PHP does
//   not find it, its file, whether it is abstract and the properties it
//   declares;
// - "files": the files the translator's directory discovery lists and the
//   constraint validators' files, to make them again where the replay runs;
// - "extensions": the loaded PHP extensions;
// - "parameters": the container's parameters before the load;
// - "base": the container after the first case's load: every definition,
//   alias, parameter, autoconfigured interface and attribute;
// - "cases": [name, debug, configs, outcome] where the outcome is what
//   differs from "base" (definitions, aliases, parameters, autoconfigured
//   interfaces changed or added, and the ids removed) or the exception's
//   class and message, with the deprecations triggered meanwhile.
//
// Paths are written from ROOT: the demo's vendor directory is ROOT/vendor,
// the fixture project ROOT/project and the fixture bundle ROOT/bundle.
//
// Output: crates/framework-bundle/tests/data/extension.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL);
require '/demo/vendor/autoload.php';
require __DIR__.'/lib/typed.php';

use Symfony\Bundle\FrameworkBundle\DependencyInjection\FrameworkExtension;
use Symfony\Component\DependencyInjection\Argument\AbstractArgument;
use Symfony\Component\DependencyInjection\Argument\IteratorArgument;
use Symfony\Component\DependencyInjection\Argument\ServiceClosureArgument;
use Symfony\Component\DependencyInjection\Argument\ServiceLocatorArgument;
use Symfony\Component\DependencyInjection\Argument\TaggedIteratorArgument;
use Symfony\Component\DependencyInjection\ChildDefinition;
use Symfony\Component\DependencyInjection\ContainerBuilder;
use Symfony\Component\DependencyInjection\Definition;
use Symfony\Component\DependencyInjection\Kernel\ServicesBundle;
use Symfony\Component\DependencyInjection\Parameter;
use Symfony\Component\DependencyInjection\ParameterBag\EnvPlaceholderParameterBag;
use Symfony\Component\DependencyInjection\Reference;
use Symfony\Component\ExpressionLanguage\Expression;

$root = '/tmp/fb';
$vendor = '/demo/vendor';

// The fixture project and bundle, with translation files.
foreach ([
    'project/translations/messages.fr.yaml',
    'project/translations/messages.en.xlf',
    'project/translations/README',
    'project/extra/validators.de.yaml',
    'bundle/Resources/translations/admin.en.xlf',
    'bundle/Resources/translations/admin.de.xlf',
    'bundle/Resources/config/validation.yaml',
    'bundle/Resources/config/validation/b.xml',
    'bundle/Resources/config/validation/a.yml',
    'bundle/Resources/config/validation/c.txt',
    'project/config/validator/x.yaml',
    'project/mapping/m.xml',
    'project/mapping/bad.txt',
    'project/mapping/dir/n.yaml',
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

// The classes FrameworkExtension names.
$source = file_get_contents((new ReflectionClass(FrameworkExtension::class))->getFileName());
preg_match_all('/^use ([^ ;]+)(?: as \w+)?;$/m', $source, $m);
$names = $m[1];
$names[] = 'Symfony\Bundle\FullStack';
// ServicesBundle's.
foreach ([
    'Symfony\Component\EventDispatcher\EventDispatcherInterface',
    'Symfony\Component\Clock\ClockInterface',
    'Symfony\Component\EventDispatcher\Attribute\AsEventListener',
    'Symfony\Component\EventDispatcher\DependencyInjection\RegisterListenersPass',
] as $name) {
    $names[] = $name;
}
// The Translation bridges' provider factories.
foreach (['Crowdin', 'Loco', 'Lokalise', 'Phrase'] as $bridge) {
    $names[] = "Symfony\\Component\\Translation\\Bridge\\$bridge\\{$bridge}ProviderFactory";
}
// The constraint validators validator.php's load() registers.
$validatorsDir = dirname((new ReflectionClass(Symfony\Component\Validator\Constraints\EmailValidator::class))->getFileName());
$validatorFiles = glob($validatorsDir.'/*Validator.php');
foreach ($validatorFiles as $file) {
    $names[] = 'Symfony\\Component\\Validator\\Constraints\\'.basename($file, '.php');
}
$names[] = 'Symfony\Component\Validator\Constraints\EmailValidator';
$classes = [];
foreach (array_unique($names) as $name) {
    $kind = match (true) {
        enum_exists($name) => 'enum',
        class_exists($name) => 'class',
        interface_exists($name) => 'interface',
        trait_exists($name) => 'trait',
        default => null,
    };
    $r = null === $kind ? null : new ReflectionClass($name);
    $file = $r?->getFileName();
    $properties = [];
    foreach ($r?->getProperties() ?? [] as $property) {
        if ($property->class === $name) {
            $properties[] = $property->name;
        }
    }
    $classes[] = [$name, $kind, null === $file || false === $file ? null : $file, $r?->isAbstract() ?? false, $properties];
}

// The translator's directories in the vendor directory.
$files = [];
foreach ([
    ['Symfony\Component\Validator\Validation', 1],
    ['Symfony\Component\Form\Form', 1],
    ['Symfony\Component\Security\Core\Exception\AuthenticationException', 2],
] as [$class, $levels]) {
    if (!class_exists($class)) {
        continue;
    }
    $dir = dirname((new ReflectionClass($class))->getFileName(), $levels).'/Resources/translations';
    foreach (is_dir($dir) ? scandir($dir) : [] as $name) {
        if (is_file("$dir/$name")) {
            $files[] = "$dir/$name";
        }
    }
}

foreach ($validatorFiles as $file) {
    $files[] = $file;
}

$parameters = [
    'kernel.bundles' => ['FrameworkBundle' => 'Symfony\Bundle\FrameworkBundle\FrameworkBundle'],
    'kernel.bundles_metadata' => ['FrameworkBundle' => ['namespace' => 'Symfony\Bundle\FrameworkBundle', 'path' => "$root/bundle"]],
    'kernel.cache_dir' => "$root/project/var/cache",
    'kernel.build_dir' => "$root/project/var/build",
    'kernel.share_dir' => "$root/project/var/share",
    'kernel.project_dir' => "$root/project",
    'kernel.debug' => false,
    'kernel.environment' => 'test',
    'kernel.runtime_mode.web' => true,
    'kernel.name' => 'kernel',
    'kernel.container_class' => 'testContainer',
    'container.build_hash' => 'Abc1234',
    'container.build_id' => hash('crc32', 'Abc123423456789'),
    'container.build_time' => 23456789,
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

$load = static function (bool $debug, array $configs) use ($parameters, &$deprecations): ContainerBuilder {
    $deprecations = [];
    $container = new ContainerBuilder(new EnvPlaceholderParameterBag(['kernel.debug' => $debug] + $parameters));
    new ServicesBundle()->getContainerExtension()->load([], $container);
    (new FrameworkExtension())->load($configs, $container);

    return $container;
};

// [key => value] maps as ordered [key, value] pairs.
$pairs = static function (array $map): array {
    $out = [];
    foreach ($map as $k => $v) {
        $out[] = [$k, $v];
    }

    return $out;
};

// What the sections not ported yet would need: they are off in every case.
$base = [
    'secret' => 's3cr3t',
    'asset_mapper' => false,
    'http_client' => false,
    'mailer' => false,
    'form' => false,
    'validation' => false,
    'html_sanitizer' => false,
];
$cases = [];
$baseDump = null;
$case = static function (string $name, bool $debug, array $config) use (&$cases, &$baseDump, &$deprecations, $base, $load, $dump, $pairs): void {
    $configs = [$base, $config];
    try {
        $container = $load($debug, $configs);
        $triggered = $deprecations;
    } catch (\Throwable $e) {
        $cases[] = [$name, $debug, typed_value($configs), ['throws', $e::class, $e->getMessage()], $deprecations];

        return;
    }
    $current = $dump($container);
    if (null === $baseDump) {
        $baseDump = $current;
        $cases[] = [$name, $debug, typed_value($configs), ['base'], $triggered];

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
    $cases[] = [$name, $debug, typed_value($configs), ['delta', $delta], $triggered];
};

$case('base', false, []);
$case('debug', true, []);
$case('session', false, ['session' => true]);
$case('session handler dsn', false, ['session' => ['handler_id' => 'redis://localhost', 'cookie_secure' => 'auto', 'name' => 'S']]);
$case('session handler id', false, ['session' => ['handler_id' => 'my.handler', 'save_path' => null, 'cookie_lifetime' => 60]]);
$case('session handler env', false, ['session' => ['handler_id' => '%env(SESSION_DSN)%']]);
$case('session save path', false, ['session' => ['save_path' => '/tmp/sessions']]);
$case('test', false, ['test' => true]);
$case('test with session', false, ['test' => true, 'session' => true]);
$case('csrf stateless', false, ['csrf_protection' => ['stateless_token_ids' => ['submit'], 'check_header' => true]]);
$case('csrf with session', false, ['session' => true, 'csrf_protection' => true]);
$case('csrf stateless with session', false, ['session' => true, 'csrf_protection' => ['stateless_token_ids' => ['a']]]);
$case('csrf without session', false, ['csrf_protection' => true]);
$case('assets', false, ['assets' => ['version' => 'v1', 'version_format' => '%%s?v=%%s', 'base_path' => '/b', 'packages' => [
    'images' => ['version' => 'v2'],
    'cdn' => ['base_urls' => ['https://cdn.example.com']],
    'manifest' => ['json_manifest_path' => '/m.json', 'strict_mode' => true],
    'strategy' => ['version_strategy' => 'my.strategy'],
    'plain' => [],
    'nover' => ['version' => null],
]]]);
$case('assets strategy', false, ['assets' => ['version_strategy' => 'my.strategy']]);
$case('assets manifest', false, ['assets' => ['json_manifest_path' => '/m.json']]);
$case('assets disabled', false, ['assets' => false]);
$case('assets urls and path', false, ['assets' => ['packages' => ['bad' => ['base_urls' => ['https://a'], 'base_path' => '/p']]]]);
$case('request formats', false, ['request' => ['formats' => ['csv' => ['text/csv', 'text/plain']]]]);
$case('esi ssi fragments', false, ['esi' => true, 'ssi' => true, 'fragments' => ['path' => '/_f', 'hinclude_default_template' => 't.html.twig']]);
$case('http cache', false, ['http_cache' => ['enabled' => true, 'private_headers' => ['X-A'], 'skip_response_headers' => ['X-B']], 'http_method_override' => true, 'allowed_http_method_override' => ['PUT']]);
$case('profiler', false, ['profiler' => ['collect' => false, 'only_exceptions' => true, 'collect_parameter' => 'p']]);
$case('profiler debug', true, ['profiler' => true]);
$case('profiler bad dsn', false, ['profiler' => ['dsn' => 'mysql:x']]);
$case('profiler without translator', false, ['profiler' => true, 'translator' => false]);
$case('router', false, ['router' => ['resource' => 'routes.yaml', 'type' => 'yaml', 'utf8' => true, 'default_uri' => 'https://example.com', 'strict_requirements' => null, 'http_port' => 8080], 'enabled_locales' => ['en', 'fr.CA']]);
$case('router env locales', false, ['enabled_locales' => ['en', '%env(LOCALE)%']]);
$case('router disabled', false, ['router' => false]);
$case('translator disabled', false, ['translator' => false]);
$case('translator', false, ['default_locale' => 'fr', 'translator' => [
    'fallbacks' => ['en', 'de'],
    'paths' => ['/tmp/fb/project/extra'],
    'logging' => true,
    'globals' => ['v' => '3.14', 'm' => ['message' => 'hi', 'parameters' => ['%a%' => 'b'], 'domain' => 'd']],
    'pseudo_localization' => ['enabled' => true, 'accents' => false],
    'providers' => ['loco' => ['dsn' => 'loco://x', 'locales' => ['de', 'en'], 'domains' => ['messages']]],
], 'enabled_locales' => ['en', 'fr']]);
$case('translator missing path', false, ['translator' => ['paths' => ['/tmp/fb/nowhere']]]);
$case('translator default path', false, ['translator' => ['default_path' => '/tmp/fb/project/missing', 'cache_dir' => null]]);
$case('php errors', false, ['php_errors' => ['log' => false, 'throw' => false]]);
$case('php errors level', true, ['php_errors' => ['log' => 8]]);
$case('secrets', false, ['secret' => '%env(APP_SECRET)%', 'secrets' => ['decryption_env_var' => 'base64:default::SYMFONY_DECRYPTION_SECRET', 'local_dotenv_file' => false, 'vault_directory' => '/v']]);
$case('secrets bad env var', false, ['secrets' => ['decryption_env_var' => 'a b']]);
$case('secrets disabled', false, ['secrets' => false]);
$case('cache', false, ['cache' => [
    'prefix_seed' => 'seed',
    'app' => 'cache.adapter.redis_tag_aware',
    'default_redis_provider' => 'redis://localhost',
    'default_pdo_provider' => 'my.pdo',
    'pools' => [
        'p1' => ['adapter' => 'cache.adapter.array', 'tags' => true, 'public' => true],
        'p2' => ['adapters' => ['cache.adapter.array', 'cache.adapter.filesystem'], 'default_lifetime' => 60],
        'p3' => ['adapter' => 'p1', 'tags' => 'p1'],
        'p4' => ['provider' => 'redis://x', 'adapter' => 'cache.adapter.redis'],
        'p5' => [],
    ],
]]);
$case('cache debug', true, ['cache' => ['pools' => ['p' => ['adapters' => ['a' => 'cache.adapter.redis']]]]]);
$case('property access', false, ['property_access' => ['magic_call' => true, 'magic_get' => false, 'throw_exception_on_invalid_index' => true]]);
$case('property access disabled', false, ['property_access' => false]);
$case('property info', true, ['property_info' => ['with_constructor_extractor' => true]]);
$case('property info disabled', false, ['property_info' => false]);
$case('type info', false, ['type_info' => ['aliases' => ['Foo' => 'int']]]);
$case('type info disabled', false, ['type_info' => false]);
$case('trusted', false, ['trusted_hosts' => ['^example\.com$'], 'trusted_proxies' => '127.0.0.1', 'trusted_headers' => ['x-forwarded-for']]);
$case('trusted lists', false, ['trusted_hosts' => ['a', 'b'], 'trusted_proxies' => ['1.1.1.1', '2.2.2.2'], 'trusted_headers' => ['x-forwarded-for', 'x-forwarded-host']]);
$case('exceptions', false, ['exceptions' => ['App\E' => ['log_level' => 'info', 'log_channel' => 'c'], 'App\F' => ['status_code' => 422]]]);
$case('search engine index', false, ['disallow_search_engine_index' => false]);
$case('misc', false, ['set_locale_from_accept_language' => true, 'set_content_language_from_locale' => true, 'handle_all_throwables' => false, 'ide' => 'vscode', 'error_controller' => 'my.controller']);
$case('no secret', false, ['secret' => null]);
$case('uid not installed', false, ['uid' => true]);
$case('web link not installed', false, ['web_link' => true]);
$case('workflows not installed', false, ['workflows' => true]);
$case('validation', false, ['validation' => true]);
$case('validation debug', true, ['validation' => true]);
$case('validation options', false, ['validation' => [
    'enabled' => true,
    'enable_attributes' => true,
    'static_method' => ['loadA', 'loadB'],
    'disable_translation' => true,
    'property_metadata_existence_check' => true,
    'translation_domain' => 'v',
    'email_validation_mode' => 'strict',
    'not_compromised_password' => ['enabled' => false, 'endpoint' => 'https://example.com/range/%s'],
    'auto_mapping' => ['App\\Entity\\' => [], 'App\\Other\\' => ['validator.property_info_loader']],
    'mapping' => ['paths' => ["$root/project/mapping/m.xml", "$root/project/mapping/dir"]],
]]);
$case('validation attributes debug', true, ['validation' => ['enabled' => true, 'enable_attributes' => true]]);
$case('validation bad mapping', false, ['validation' => ['enabled' => true, 'mapping' => ['paths' => ["$root/project/mapping/bad.txt"]]]]);
$case('validation missing mapping', false, ['validation' => ['enabled' => true, 'mapping' => ['paths' => ["$root/project/mapping/missing.xml"]]]]);
$case('validation without property info', false, ['validation' => true, 'property_info' => false]);
$case('validation profiler', true, ['validation' => true, 'profiler' => true]);
$case('form', false, ['form' => true]);
$case('form debug', true, ['form' => true]);
$case('form csrf', false, ['form' => true, 'session' => true, 'csrf_protection' => true]);
$case('form csrf options', false, ['session' => true, 'csrf_protection' => true, 'form' => ['enabled' => true, 'csrf_protection' => ['field_name' => '_t', 'field_attr' => ['data-x' => '1'], 'token_id' => 'tid']]]);
$case('form csrf without csrf', false, ['form' => ['enabled' => true, 'csrf_protection' => true]]);
$case('form csrf disabled', false, ['session' => true, 'csrf_protection' => true, 'form' => ['enabled' => true, 'csrf_protection' => false]]);
$case('form translator disabled', false, ['form' => true, 'translator' => false]);
$case('form profiler', true, ['form' => true, 'profiler' => true]);

$json = json_encode([
    'classes' => $classes,
    'files' => $files,
    'extensions' => get_loaded_extensions(),
    'parameters' => typed_value($parameters),
    'base' => array_map($pairs, $baseDump),
    'cases' => $cases,
], \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_THROW_ON_ERROR);
echo str_replace([$vendor.'/', $root], ['ROOT/vendor/', 'ROOT'], $json), "\n";
