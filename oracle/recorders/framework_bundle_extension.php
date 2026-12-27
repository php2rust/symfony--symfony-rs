<?php
// FrameworkBundle's FrameworkExtension::load() on the demo's Composer install
// (scripts/record.sh framework-bundle-extension), in a container made as
// FrameworkExtensionTestCase::createContainer() makes it (ServicesBundle's
// extension loaded first).
//
// Records:
// - "classes": for each class FrameworkExtension and its Configuration name (their `use` lists and
//   the extra names below, with the constraint validators validator.php
//   loads), its kind (class, interface, enum, trait) or null when PHP does
//   not find it, its file, whether it is abstract, the properties it
//   declares, and for the classes in $detailed their methods (with the
//   inherited ones) and constants, then all the interfaces it implements
//   (its parent classes are not listed: most are not in the list);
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
require __DIR__.'/lib/extra_packages.php';

use Symfony\Bundle\FrameworkBundle\DependencyInjection\FrameworkExtension;
use Symfony\Component\DependencyInjection\Argument\AbstractArgument;
use Symfony\Component\DependencyInjection\Argument\BoundArgument;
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
    'bundle/Resources/public/app.css',
    'bundle/Resources/config/serialization.xml',
    'bundle/Resources/config/serialization.yml',
    'bundle/Resources/config/serialization/s.yaml',
    'bundle/Resources/config/serialization/t.xml',
    'project/config/serializer/p.yml',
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
// And the classes its Configuration names.
$source = file_get_contents((new ReflectionClass(Symfony\Bundle\FrameworkBundle\DependencyInjection\Configuration::class))->getFileName());
preg_match_all('/^use ([^ ;]+)(?: as \w+)?;$/m', $source, $m);
array_push($names, ...$m[1]);
$names[] = 'Symfony\Bundle\FullStack';
// ServicesBundle's.
foreach ([
    'Symfony\Component\ExpressionLanguage\ConstantFunctionProvider',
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
// The classes registerHttpClientConfiguration() and registerMailerConfiguration() name.
$names[] = 'GuzzleHttp\UriTemplate\UriTemplate';
$names[] = 'Rize\UriTemplate';
$names[] = 'Symfony\Component\Mime\Header\Headers';
// And registerWorkflowConfiguration() and registerMessengerConfiguration(),
// with the message class the routing cases name.
foreach ([
    'Symfony\Component\Workflow\Workflow',
    'Symfony\Component\Messenger\Bridge\Amqp\Transport\AmqpTransportFactory',
    'Symfony\Component\Messenger\Bridge\Redis\Transport\RedisTransportFactory',
    'Symfony\Component\Messenger\Bridge\AmazonSqs\Transport\AmazonSqsTransportFactory',
    'Symfony\Component\Messenger\Bridge\Beanstalkd\Transport\BeanstalkdTransportFactory',
    'Symfony\Component\Messenger\Envelope',
    'Symfony\Component\Workflow\Validator\WorkflowValidator',
] as $name) {
    $names[] = $name;
}
foreach ([
    'Symfony\\Component\\Mailer\\Bridge\\AhaSend\\Transport\\AhaSendTransportFactory',
    'Symfony\\Component\\Mailer\\Bridge\\AhaSend\\Webhook\\AhaSendRequestParser',
    'Symfony\\Component\\Mailer\\Bridge\\Amazon\\Transport\\SesTransportFactory',
    'Symfony\\Component\\Mailer\\Bridge\\Azure\\Transport\\AzureTransportFactory',
    'Symfony\\Component\\Mailer\\Bridge\\Brevo\\Transport\\BrevoTransportFactory',
    'Symfony\\Component\\Mailer\\Bridge\\Brevo\\Webhook\\BrevoRequestParser',
    'Symfony\\Component\\Mailer\\Bridge\\Google\\Transport\\GmailTransportFactory',
    'Symfony\\Component\\Mailer\\Bridge\\Infobip\\Transport\\InfobipTransportFactory',
    'Symfony\\Component\\Mailer\\Bridge\\MailPace\\Transport\\MailPaceTransportFactory',
    'Symfony\\Component\\Mailer\\Bridge\\Mailchimp\\Transport\\MandrillTransportFactory',
    'Symfony\\Component\\Mailer\\Bridge\\Mailchimp\\Webhook\\MailchimpRequestParser',
    'Symfony\\Component\\Mailer\\Bridge\\MailerSend\\Transport\\MailerSendTransportFactory',
    'Symfony\\Component\\Mailer\\Bridge\\MailerSend\\Webhook\\MailerSendRequestParser',
    'Symfony\\Component\\Mailer\\Bridge\\Mailgun\\Transport\\MailgunTransportFactory',
    'Symfony\\Component\\Mailer\\Bridge\\Mailgun\\Webhook\\MailgunRequestParser',
    'Symfony\\Component\\Mailer\\Bridge\\Mailjet\\Transport\\MailjetTransportFactory',
    'Symfony\\Component\\Mailer\\Bridge\\Mailjet\\Webhook\\MailjetRequestParser',
    'Symfony\\Component\\Mailer\\Bridge\\Mailomat\\Transport\\MailomatTransportFactory',
    'Symfony\\Component\\Mailer\\Bridge\\Mailomat\\Webhook\\MailomatRequestParser',
    'Symfony\\Component\\Mailer\\Bridge\\Mailtrap\\Transport\\MailtrapTransportFactory',
    'Symfony\\Component\\Mailer\\Bridge\\Mailtrap\\Webhook\\MailtrapRequestParser',
    'Symfony\\Component\\Mailer\\Bridge\\MicrosoftGraph\\Transport\\MicrosoftGraphTransportFactory',
    'Symfony\\Component\\Mailer\\Bridge\\Postal\\Transport\\PostalTransportFactory',
    'Symfony\\Component\\Mailer\\Bridge\\Postmark\\Transport\\PostmarkTransportFactory',
    'Symfony\\Component\\Mailer\\Bridge\\Postmark\\Webhook\\PostmarkRequestParser',
    'Symfony\\Component\\Mailer\\Bridge\\Resend\\Transport\\ResendTransportFactory',
    'Symfony\\Component\\Mailer\\Bridge\\Resend\\Webhook\\ResendRequestParser',
    'Symfony\\Component\\Mailer\\Bridge\\Scaleway\\Transport\\ScalewayTransportFactory',
    'Symfony\\Component\\Mailer\\Bridge\\Sendgrid\\Transport\\SendgridTransportFactory',
    'Symfony\\Component\\Mailer\\Bridge\\Sendgrid\\Webhook\\SendgridRequestParser',
    'Symfony\\Component\\Mailer\\Bridge\\Sweego\\Transport\\SweegoTransportFactory',
    'Symfony\\Component\\Mailer\\Bridge\\Sweego\\Webhook\\SweegoRequestParser',
] as $name) {
    $names[] = $name;
}
// The notifier bridges registerNotifierConfiguration() names.
preg_match_all('/NotifierBridge\\\\([\w\\\\]+)::class/', file_get_contents((new ReflectionClass(FrameworkExtension::class))->getFileName()), $m);
foreach ($m[1] as $name) {
    $names[] = 'Symfony\\Component\\Notifier\\Bridge\\'.$name;
}
// The classes whose methods (method_exists()) and constants are asked.
$detailed = [
    'Symfony\Component\HttpClient\CachingHttpClient',
    'Symfony\Component\HttpClient\Retry\GenericRetryStrategy',
    'Symfony\Component\AssetMapper\Compressor\CompressorInterface',
    'Symfony\Component\Workflow\WorkflowEvents',
];
foreach ($names as $name) {
    if (str_ends_with($name, 'RequestParser')) {
        $detailed[] = $name;
    }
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
    $r = null === $kind ? null : new ReflectionClass($name);
    $file = $r?->getFileName();
    $properties = [];
    foreach ($r?->getProperties() ?? [] as $property) {
        if ($property->class === $name) {
            $properties[] = $property->name;
        }
    }
    $methods = [];
    $constants = [];
    if (null !== $r && \in_array($name, $detailed, true)) {
        foreach ($r->getMethods() as $method) {
            $methods[] = $method->name;
        }
        foreach ($r->getConstants() as $constant => $v) {
            $constants[] = [$constant, typed_value($v)];
        }
    }
    $classes[] = [$name, $kind, null === $file || false === $file ? null : $file, $r?->isAbstract() ?? false, $properties, $methods, $constants, $r?->getInterfaceNames() ?? []];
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
    'serializer' => false,
    'json_streamer' => false,
    'lock' => false,
    'semaphore' => false,
    'rate_limiter' => false,
    'messenger' => false,
    'scheduler' => false,
    'workflows' => false,
    'notifier' => false,
    'webhook' => false,
    'remote_event' => false,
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
$case('http client', false, ['http_client' => true]);
$case('http client options', false, ['http_client' => [
    'enabled' => true,
    'max_host_connections' => 4,
    'default_options' => [
        'headers' => ['X-A' => '1'],
        'vars' => ['a' => 'b'],
        'retry_failed' => ['enabled' => true, 'max_retries' => 2, 'http_codes' => [429, 500 => ['GET'], 503 => true]],
        'caching' => ['enabled' => true, 'cache_pool' => 'my.pool'],
    ],
    'mock_response_factory' => 'my.factory',
    'scoped_clients' => [
        'api.client' => ['base_uri' => 'https://api.example.com', 'retry_failed' => true, 'mock_response_factory' => false],
        'scoped' => ['scope' => 'https://s\.example\.com', 'headers' => ['Y' => '2'], 'mock_response_factory' => 'other.factory'],
        'plain' => ['base_uri' => 'https://p.example.com', 'caching' => ['enabled' => true, 'cache_pool' => 'p.pool']],
    ],
]]);
$case('http client mock', true, ['http_client' => ['enabled' => true, 'mock_response_factory' => true, 'scoped_clients' => ['c' => ['base_uri' => 'https://c.example.com'], 'd' => ['base_uri' => 'https://d.example.com', 'mock_response_factory' => 'd.factory']]]]);
$case('http client retry strategy', false, ['http_client' => ['enabled' => true, 'default_options' => ['retry_failed' => ['enabled' => true, 'retry_strategy' => 'my.strategy', 'delay' => 10]]]]);
$case('http client retry strategy only', false, ['http_client' => ['enabled' => true, 'default_options' => ['retry_failed' => ['enabled' => true, 'retry_strategy' => 'my.strategy']]]]);
$case('http client reserved scope', false, ['http_client' => ['enabled' => true, 'scoped_clients' => ['http_client' => ['base_uri' => 'https://x.example.com']]]]);
$case('http client rate limiter', false, ['http_client' => ['enabled' => true, 'default_options' => ['rate_limiter' => 'x']]]);
$case('mailer', false, ['mailer' => true]);
$case('mailer debug', true, ['mailer' => true]);
$case('mailer options', false, ['mailer' => [
    'enabled' => true,
    'transports' => ['a' => 'smtp://a.example.com', 'b' => 'null://null'],
    'message_bus' => false,
    'envelope' => ['sender' => 's@example.com', 'recipients' => ['r@example.com'], 'allowed_recipients' => ['.*@example\.com']],
    'headers' => ['From' => 'f@example.com', 'X-Custom' => 'v', 'Bcc' => ['a@example.com', 'b@example.com']],
    'dkim_signer' => ['enabled' => true, 'key' => 'k', 'domain' => 'example.com', 'select' => 's'],
    'smime_signer' => ['enabled' => true, 'certificate' => 'c', 'key' => 'k'],
    'smime_encrypter' => ['enabled' => true, 'repository' => 'my.repository'],
]]);
$case('mailer dsn bus', false, ['mailer' => ['enabled' => true, 'dsn' => 'smtp://localhost', 'message_bus' => 'my.bus']]);
$case('html sanitizer', false, ['html_sanitizer' => [
    'enabled' => true,
    'sanitizers' => [
        'default' => ['allow_safe_elements' => true],
        'app.strict' => [
            'default_action' => 'block',
            'allow_static_elements' => true,
            'allow_elements' => ['div' => '*', 'a' => ['href', 'title']],
            'block_elements' => ['span'],
            'drop_elements' => ['script'],
            'allow_attributes' => ['class' => '*'],
            'drop_attributes' => ['style' => ['div']],
            'force_attributes' => ['a' => ['rel' => 'noopener', 'target' => '_blank']],
            'force_https_urls' => true,
            'allowed_link_schemes' => ['https'],
            'allowed_link_hosts' => ['example.com'],
            'allow_relative_links' => true,
            'allowed_media_schemes' => ['https'],
            'allowed_media_hosts' => ['media.example.com'],
            'allow_relative_medias' => true,
            'with_attribute_sanitizers' => ['my.sanitizer'],
            'without_attribute_sanitizers' => ['other.sanitizer'],
            'max_input_length' => 100,
        ],
    ],
]]);
$case('form with html sanitizer', false, ['form' => true, 'html_sanitizer' => true]);
$case('asset mapper', false, ['asset_mapper' => true]);
$case('asset mapper options', true, ['http_client' => true, 'assets' => false, 'asset_mapper' => [
    'enabled' => true,
    'paths' => ['assets/' => '', 'vendor/x/' => 'x'],
    'excluded_patterns' => ['*/tests/*', '*.md'],
    'server' => false,
    'public_prefix' => '/static/',
    'missing_import_mode' => 'strict',
    'precompress' => ['enabled' => true, 'formats' => ['gzip']],
    'importmap_polyfill' => false,
]]);
$case('asset mapper server', true, ['asset_mapper' => ['enabled' => true, 'server' => true, 'extensions' => ['.wasm' => 'application/wasm']]]);

$case('serializer', false, ['serializer' => true]);
$case('serializer debug with attributes', true, ['serializer' => ['enabled' => true, 'enable_attributes' => true]]);
$case('serializer debug without attributes', true, ['serializer' => ['enabled' => true, 'enable_attributes' => false]]);
$case('serializer options', false, ['serializer' => [
    'enabled' => true,
    'name_converter' => 'my.name_converter',
    'circular_reference_handler' => 'my.circular',
    'max_depth_handler' => 'my.max_depth',
    'default_context' => ['enable_max_depth' => true],
    'named_serializers' => ['api' => ['name_converter' => 'other', 'default_context' => ['a' => 1]]],
    'mapping' => ['paths' => ["$root/project/mapping/m.xml", "$root/project/mapping/dir"]],
]]);
$case('serializer bad mapping', false, ['serializer' => ['enabled' => true, 'mapping' => ['paths' => ["$root/project/mapping/bad.txt"]]]]);
$case('serializer without property access and translator', false, ['serializer' => true, 'property_access' => false, 'translator' => false]);
$case('json streamer', false, ['json_streamer' => true]);
$case('json streamer without type info', false, ['json_streamer' => true, 'type_info' => false]);
$case('lock', false, ['lock' => true]);
$case('lock resources', false, ['lock' => ['enabled' => true, 'resources' => [
    'default' => ['flock', 'semaphore'],
    'redis' => ['redis://localhost', '%env(LOCK_DSN)%'],
    'service' => ['my.store'],
    'memory' => ['in-memory'],
]]]);
$case('semaphore', false, ['lock' => true, 'semaphore' => ['enabled' => true, 'resources' => [
    'default' => 'redis://localhost',
    'service' => 'my.store',
    'locked' => 'lock://',
    'named' => 'lock://other',
    'env' => '%env(SEMAPHORE_DSN)%',
    'after' => 'my.other.store',
]]]);
$case('semaphore dsn', false, ['lock' => ['enabled' => true, 'resources' => ['default' => 'flock', 'other' => 'semaphore']], 'semaphore' => ['enabled' => true, 'resources' => 'redis://localhost']]);
$case('rate limiter', false, ['lock' => true, 'rate_limiter' => ['enabled' => true, 'limiters' => [
    'api' => ['policy' => 'fixed_window', 'limit' => 10, 'interval' => '1 minute'],
    'nolock' => ['policy' => 'sliding_window', 'limit' => 5, 'interval' => '1 hour', 'lock_factory' => null, 'storage_service' => 'my.storage'],
    'auto' => ['policy' => 'token_bucket', 'limit' => 5, 'rate' => ['interval' => '1 second', 'amount' => 2], 'lock_factory' => 'auto', 'cache_pool' => 'my.pool'],
    'both' => ['policy' => 'compound', 'limiters' => ['api', 'nolock']],
]]]);
$case('rate limiter auto without lock', false, ['rate_limiter' => ['enabled' => true, 'limiters' => [
    'auto' => ['policy' => 'no_limit', 'lock_factory' => 'auto'],
]]]);
$case('rate limiter without lock', false, ['rate_limiter' => ['enabled' => true, 'limiters' => ['a' => ['policy' => 'no_limit']]]]);
$case('rate limiter compound unknown', false, ['rate_limiter' => ['enabled' => true, 'limiters' => [
    'a' => ['policy' => 'no_limit', 'lock_factory' => null],
    'c' => ['policy' => 'compound', 'limiters' => ['a', 'b']],
]]]);
$case('rate limiter compound empty', false, ['rate_limiter' => ['enabled' => true, 'limiters' => [
    'c' => ['policy' => 'compound'],
]]]);
$case('http client rate limiter', false, ['lock' => true, 'rate_limiter' => ['enabled' => true, 'limiters' => [
    'api' => ['policy' => 'fixed_window', 'limit' => 10, 'interval' => '1 minute'],
]], 'http_client' => ['enabled' => true, 'default_options' => ['rate_limiter' => 'api'], 'scoped_clients' => ['s' => ['base_uri' => 'https://s.example.com', 'rate_limiter' => 'api']]]]);

$case('workflow', false, ['workflows' => ['enabled' => true, 'workflows' => ['article' => [
    'type' => 'workflow',
    'audit_trail' => true,
    'marking_store' => ['type' => 'method', 'property' => 'state'],
    'supports' => ['Symfony\Component\Messenger\Envelope', 'Symfony\Component\Workflow\Workflow'],
    'initial_marking' => ['draft'],
    'metadata' => ['title' => 'Article'],
    'places' => ['draft', ['name' => 'review', 'metadata' => ['color' => 'blue']], 'published'],
    'transitions' => [
        'to_review' => ['from' => 'draft', 'to' => 'review', 'guard' => 'is_granted("ROLE_WRITER")', 'metadata' => ['x' => 1]],
        'publish' => ['from' => ['review'], 'to' => [['place' => 'published', 'weight' => 2]], 'guard' => 'is_fully_authenticated()'],
        ['name' => 'publish', 'from' => 'draft', 'to' => 'published', 'guard' => 'true'],
    ],
]]]]);
$case('state machine', true, ['workflows' => ['enabled' => true, 'workflows' => [
    'order' => [
        'type' => 'state_machine',
        'marking_store' => ['service' => 'my.marking_store'],
        'support_strategy' => 'my.strategy',
        'events_to_dispatch' => ['workflow.leave'],
        'definition_validators' => ['Symfony\Component\Workflow\Validator\WorkflowValidator'],
        'places' => ['new', 'paid', 'sent', 'done'],
        'transitions' => [
            'pay' => ['from' => 'new', 'to' => 'paid', 'metadata' => ['m' => true]],
            'ship' => ['from' => ['new', 'paid'], 'to' => ['sent', 'done'], 'guard' => 'subject.ok'],
        ],
    ],
    'plain' => [
        'supports' => 'Symfony\Component\Messenger\Envelope',
        'places' => ['a', 'b'],
        'transitions' => ['go' => ['from' => 'a', 'to' => 'b']],
    ],
]]]);
$case('scheduler', false, ['messenger' => true, 'scheduler' => true]);
$case('scheduler without messenger', false, ['scheduler' => true]);
$case('messenger', false, ['messenger' => true]);
$case('messenger full', true, [
    'validation' => true,
    'lock' => true,
    'rate_limiter' => ['enabled' => true, 'limiters' => ['api' => ['policy' => 'no_limit', 'lock_factory' => null]]],
    'messenger' => [
        'enabled' => true,
        'stop_worker_on_signals' => [15, 2],
        'failure_transport' => 'failed',
        'default_bus' => 'command.bus',
        'serializer' => ['default_serializer' => 'my.default_serializer', 'symfony_serializer' => ['format' => 'xml', 'context' => ['a' => 1]]],
        'transports' => [
            'async' => 'amqp://localhost',
            'sync' => 'sync://',
            'failed' => ['dsn' => 'doctrine://default', 'retry_strategy' => ['service' => 'my.retry']],
            'limited' => [
                'dsn' => 'in-memory://',
                'rate_limiter' => 'api',
                'serializer' => 'my.serializer',
                'failure_transport' => 'failed',
                'options' => ['a' => 1],
                'retry_strategy' => ['max_retries' => 5, 'delay' => 100, 'multiplier' => 3, 'max_delay' => 1000, 'jitter' => 0.5],
            ],
        ],
        'routing' => [
            'Symfony\Component\Messenger\Envelope' => 'async',
            'App\Message\*' => ['async', 'limited'],
            '*' => 'messenger.transport.sync',
        ],
        'buses' => [
            'command.bus' => ['middleware' => ['validation', ['id' => 'doctrine_open_transaction_logger', 'arguments' => ['em']], 'my.middleware']],
            'query.bus' => ['default_middleware' => false, 'middleware' => ['add_bus_name_stamp_middleware']],
            'event.bus' => ['default_middleware' => ['enabled' => true, 'allow_no_handlers' => true, 'allow_no_senders' => false]],
        ],
    ],
]);
$case('messenger single bus', false, ['messenger' => ['enabled' => true, 'buses' => ['my.bus' => []], 'transports' => ['t' => 'in-memory://']]]);
$case('messenger validation middleware without validation', false, ['messenger' => ['enabled' => true, 'buses' => ['b' => ['middleware' => ['validation']]]]]);
$case('messenger routing unknown class', false, ['messenger' => ['enabled' => true, 'transports' => ['t' => 'in-memory://'], 'routing' => ['App\Missing' => 't']]]);
$case('messenger routing bad wildcard', false, ['messenger' => ['enabled' => true, 'transports' => ['t' => 'in-memory://'], 'routing' => ['App\*\Message' => 't']]]);
$case('messenger routing unknown sender', false, ['messenger' => ['enabled' => true, 'transports' => ['t' => 'in-memory://'], 'routing' => ['*' => 'other']]]);
$case('messenger unknown failure transport', false, ['messenger' => ['enabled' => true, 'failure_transport' => 'nope', 'transports' => ['t' => 'in-memory://']]]);
$case('messenger unknown transport failure transport', false, ['messenger' => ['enabled' => true, 'transports' => ['t' => ['dsn' => 'in-memory://', 'failure_transport' => 'nope']]]]);

$case('notifier', false, ['notifier' => true]);
$case('notifier full', false, [
    'messenger' => true,
    'mailer' => ['enabled' => true, 'dsn' => 'null://null', 'envelope' => ['sender' => 'app@example.com']],
    'webhook' => true,
    'http_client' => true,
    'notifier' => [
        'enabled' => true,
        'chatter_transports' => ['slack' => 'slack://TOKEN@default?channel=x'],
        'texter_transports' => ['twilio' => 'twilio://SID:TOKEN@default?from=1'],
        'channel_policy' => ['urgent' => ['email', 'chat/slack'], 'low' => 'sms'],
        'admin_recipients' => [['email' => 'admin@example.com', 'phone' => '+15550100'], ['email' => 'ops@example.com']],
        'notification_on_failed_messages' => true,
        'message_bus' => 'my.bus',
    ],
]);
$case('notifier without message bus', true, ['messenger' => true, 'notifier' => ['enabled' => true, 'message_bus' => false]]);
$case('webhook', false, ['webhook' => true]);
$case('webhook full', false, ['http_client' => true, 'serializer' => true, 'webhook' => [
    'enabled' => true,
    'message_bus' => 'my.bus',
    'routing' => ['github' => ['service' => 'my.github_parser', 'secret' => 's3cr3t'], 'plain' => ['service' => 'my.parser']],
]]);
$case('remote event', false, ['remote_event' => true]);

$json = json_encode([
    'classes' => $classes,
    'files' => $files,
    'extensions' => get_loaded_extensions(),
    'parameters' => typed_value($parameters),
    'base' => array_map($pairs, $baseDump),
    'cases' => $cases,
], \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE | \JSON_THROW_ON_ERROR);
echo str_replace([$vendor.'/', $root], ['ROOT/vendor/', 'ROOT'], $json), "\n";
