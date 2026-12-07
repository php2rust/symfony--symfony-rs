<?php
// FrameworkBundle's Configuration tree on the demo's Composer install
// (scripts/record.sh framework-bundle-configuration).
//
// Records:
// - "classes": for each class the tree checks, whether class_exists() or
//   interface_exists() finds it and what ContainerBuilder::willBeAvailable()
//   answers for its package;
// - "platform": SemaphoreStore::isSupported(), the OPENSSL_CIPHER_*
//   constants and the pcntl SIG* constants (what the tree reads from PHP);
// - "dumps": YamlReferenceDumper's output for debug on and off;
// - "cases": [name, debug, configs, outcome] where the outcome is the
//   processed configuration (lib/typed.php) or ["throws", class, message],
//   with the deprecations triggered meanwhile.
//
// Output: crates/framework-bundle/tests/data/configuration.json

namespace App\Workflow {
    enum Places: string
    {
        case A = 'a';
        case B = 'b';
        case C = 'c';
    }

    final class States
    {
        public const DRAFT = 'draft';
        public const REVIEW = 'review';
        public const PUBLISHED = 'published';
        public const OTHER = 'other';
    }

    class Subject
    {
    }
}

namespace {
    ini_set('display_errors', 'stderr');
    error_reporting(E_ALL);

    require '/demo/vendor/autoload.php';
    require __DIR__.'/lib/typed.php';

    use App\Workflow\Places;
    use Symfony\Bundle\FrameworkBundle\DependencyInjection\Configuration;
    use Symfony\Component\Config\Definition\Dumper\YamlReferenceDumper;
    use Symfony\Component\Config\Definition\Processor;
    use Symfony\Component\DependencyInjection\ContainerBuilder;
    use Symfony\Component\Lock\Store\SemaphoreStore;

    $deprecations = [];
    set_error_handler(static function (int $type, string $message) use (&$deprecations): bool {
        if (\E_USER_DEPRECATED === $type || \E_DEPRECATED === $type) {
            $deprecations[] = $message;

            return true;
        }

        return false;
    });

    // [class, package or null when only class_exists() is asked]
    $classes = [
        ['Symfony\Bundle\FullStack', null],
        ['Symfony\Component\Asset\Package', 'symfony/asset'],
        ['Symfony\Component\AssetMapper\AssetMapper', 'symfony/asset-mapper'],
        ['Symfony\Component\AssetMapper\Compressor\CompressorInterface', null],
        ['Symfony\Component\Cache\Adapter\DoctrineAdapter', null],
        ['Doctrine\DBAL\Connection', 'doctrine/dbal'],
        ['Symfony\Component\Form\Form', 'symfony/form'],
        ['Symfony\Component\HtmlSanitizer\HtmlSanitizerInterface', 'symfony/html-sanitizer'],
        ['Symfony\Component\HttpClient\HttpClient', 'symfony/http-client'],
        ['Symfony\Component\JsonStreamer\StreamWriterInterface', 'symfony/json-streamer'],
        ['Symfony\Component\Lock\Lock', 'symfony/lock'],
        ['Symfony\Component\Lock\Store\SemaphoreStore', null],
        ['Symfony\Component\Mailer\Mailer', 'symfony/mailer'],
        ['Symfony\Component\Messenger\MessageBusInterface', 'symfony/messenger'],
        ['Symfony\Component\Notifier\Notifier', 'symfony/notifier'],
        ['Symfony\Component\PropertyAccess\PropertyAccessor', 'symfony/property-access'],
        ['Symfony\Component\PropertyInfo\PropertyInfoExtractorInterface', 'symfony/property-info'],
        ['Symfony\Component\RateLimiter\Policy\TokenBucketLimiter', 'symfony/rate-limiter'],
        ['Symfony\Component\RemoteEvent\RemoteEvent', 'symfony/remote-event'],
        ['Symfony\Component\Scheduler\Schedule', 'symfony/scheduler'],
        ['Symfony\Component\Semaphore\Semaphore', 'symfony/semaphore'],
        ['Symfony\Component\Serializer\Serializer', 'symfony/serializer'],
        ['Seld\JsonLint\JsonParser', null],
        ['Symfony\Component\Translation\Translator', 'symfony/translation'],
        ['Symfony\Component\TypeInfo\Type', 'symfony/type-info'],
        ['Symfony\Component\Uid\Factory\UuidFactory', 'symfony/uid'],
        ['Symfony\Component\Validator\Validation', 'symfony/validator'],
        ['Symfony\Component\Webhook\Controller\WebhookController', 'symfony/webhook'],
        ['Symfony\Component\WebLink\HttpHeaderSerializer', 'symfony/weblink'],
        ['Symfony\Component\Workflow\WorkflowEvents', null],
    ];
    $availability = [];
    foreach ($classes as [$class, $package]) {
        $exists = class_exists($class) || interface_exists($class);
        $availability[] = [
            $class,
            $exists,
            null === $package ? null : ContainerBuilder::willBeAvailable($package, $class, ['symfony/framework-bundle']),
        ];
    }

    $ciphers = [];
    foreach (get_defined_constants(true)['openssl'] ?? [] as $name => $value) {
        if (str_starts_with($name, 'OPENSSL_CIPHER_')) {
            $ciphers[] = [$name, $value];
        }
    }
    $signals = [];
    foreach (get_defined_constants(true)['pcntl'] ?? [] as $name => $value) {
        if (str_starts_with($name, 'SIG')) {
            $signals[] = [$name, $value];
        }
    }
    $platform = [
        'semaphore_supported' => class_exists(SemaphoreStore::class) && SemaphoreStore::isSupported(),
        'openssl_ciphers' => $ciphers,
        'pcntl_signals' => $signals,
        'compressor_extensions' => interface_exists('Symfony\Component\AssetMapper\Compressor\CompressorInterface')
            ? Symfony\Component\AssetMapper\Compressor\CompressorInterface::DEFAULT_EXTENSIONS : null,
        'workflow_events' => class_exists('Symfony\Component\Workflow\WorkflowEvents')
            ? Symfony\Component\Workflow\WorkflowEvents::ALIASES : null,
    ];

    $dumps = [];
    foreach ([true, false] as $debug) {
        $dumps[] = [$debug, (new YamlReferenceDumper())->dump(new Configuration($debug))];
    }

    $base = ['http_method_override' => false, 'handle_all_throwables' => true, 'php_errors' => ['log' => true]];
    $workflow = static fn (array $w) => $base + ['workflows' => ['workflows' => ['w' => $w + ['supports' => ['App\Workflow\Subject']]]]];
    $transition = ['name' => 't', 'from' => 'a', 'to' => 'b'];

    $cases = [];
    // Outside the default cases, only the top-level keys the input names
    // (normalized as the root node does) are kept, the rest being the
    // defaults the first cases record in full.
    $case = static function (string $name, bool $debug, array $configs) use (&$cases, &$deprecations): void {
        $deprecations = [];
        $full = str_starts_with($name, 'default') || str_starts_with($name, 'empty');
        $outcome = typed_call(static function () use ($debug, $configs, $full) {
            $config = (new Processor())->processConfiguration(new Configuration($debug), $configs);
            if ($full) {
                return $config;
            }
            $keys = [];
            foreach ($configs as $c) {
                foreach (array_keys((array) $c) as $k) {
                    $keys[str_replace('-', '_', (string) $k)] = true;
                }
            }

            return array_intersect_key($config, $keys);
        });
        $cases[] = [$name, $debug, typed_value($configs), $outcome, $deprecations];
    };

    // ConfigurationTest's inputs
    $case('default', true, [['secret' => 's3cr3t', 'serializer' => ['default_context' => ['foo' => 'bar']]]]);
    $case('default debug off', false, [[]]);
    $case('empty debug on', true, [[]]);
    foreach ([null, 'PHPSESSID', 'a&b', ',_-!@#$%^*(){}:<>/?', 'a.b', 'a[', 'a[]', 'a[b]', 'a=b', 'a+b'] as $name) {
        $case('session name '.var_export($name, true), true, [['session' => ['name' => $name, 'cookie_secure' => 'auto', 'cookie_samesite' => 'lax']]]);
    }
    $case('assets null', true, [['assets' => null]]);
    $case('asset_mapper null', true, [['asset_mapper' => null]]);
    foreach ([true, 'es-module-shims', 'foo', false] as $polyfill) {
        $case('importmap_polyfill '.var_export($polyfill, true), true, [['asset_mapper' => ['importmap_polyfill' => $polyfill]]]);
    }
    foreach (['foobar', 'foo-bar', 'foo_bar'] as $package) {
        $case('assets package '.$package, true, [['assets' => ['packages' => [$package => []]]]]);
    }
    $package = static fn (array $c) => ['base_urls' => '//example.com', 'version' => 1, 'packages' => ['foo' => $c]];
    foreach ([['version' => 1, 'version_strategy' => 'foo'], ['json_manifest_path' => '/foo.json', 'version_strategy' => 'foo'], ['json_manifest_path' => '/foo.json', 'version' => '1']] as $i => $c) {
        $case('assets invalid '.$i, true, [['assets' => $c]]);
        $case('assets package invalid '.$i, true, [['assets' => $package($c)]]);
    }
    foreach ([
        null, 'flock', ['flock', 'semaphore'], ['foo' => 'flock', 'bar' => 'semaphore'], ['enabled' => false, 'flock'],
        ['enabled' => false, ['flock', 'semaphore']], ['resources' => ['foo' => ['flock', 'semaphore'], 'bar' => 'semaphore']],
        ['resource' => ['flock', ['name' => 'foo', 'value' => 'semaphore']]],
        ['resource' => [['name' => 'foo', 'value' => 'flock'], ['name' => 'foo', 'value' => 'semaphore'], ['name' => 'bar', 'value' => 'semaphore']]],
        ['enabled' => false], ['enabled' => true], ['foo' => null],
    ] as $i => $lock) {
        $case('lock '.$i, true, [['lock' => $lock]]);
    }
    $case('lock merge', true, [['lock' => ['payload' => 'flock']], ['lock' => ['payload' => 'semaphore']]]);
    foreach ([
        null, 'redis://default', ['enabled' => false, 'foo' => 'redis://foo', 'bar' => 'redis://bar'],
        ['resource' => ['redis://default', ['name' => 'foo', 'value' => 'redis://default']]],
    ] as $i => $semaphore) {
        $case('semaphore '.$i, true, [['semaphore' => $semaphore]]);
    }
    $case('messenger two buses no default', true, ['framework' => ['messenger' => ['default_bus' => null, 'buses' => ['first_bus' => [], 'second_bus' => []]]]]);
    $case('messenger middleware no merge', true, [
        ['messenger' => ['default_bus' => 'existing_bus', 'buses' => ['existing_bus' => ['middleware' => 'existing_bus.middleware'], 'common_bus' => ['default_middleware' => false, 'middleware' => 'common_bus.old_middleware']]]],
        ['messenger' => ['buses' => ['common_bus' => ['middleware' => 'common_bus.new_middleware'], 'new_bus' => ['middleware' => 'new_bus.middleware']]]],
    ]);
    $case('messenger unknown default bus', true, [['messenger' => ['default_bus' => 'foo', 'buses' => ['bar' => null, 'baz' => null]]]]);
    $case('messenger routing', true, [['messenger' => ['routing' => ['App\A' => 'async', 'App\B' => ['senders' => ['a', 'b']], 'App\C' => ['x' => 'a', 'y' => 'b']]]]]);
    $case('messenger transports', true, [['messenger' => ['transports' => ['async' => 'doctrine://default', 'failed' => ['dsn' => 'doctrine://default?queue_name=failed', 'retry_strategy' => ['max_retries' => 5, 'multiplier' => 3]], 'svc' => ['dsn' => 'x://', 'retry_strategy' => 'my_service']]]]]);
    $case('messenger retry service and options', true, [['messenger' => ['transports' => ['a' => ['dsn' => 'x://', 'retry_strategy' => ['service' => 's', 'delay' => 3]]]]]]);
    $case('messenger signals', true, [['messenger' => ['stop_worker_on_signals' => ['SIGTERM', 2]]]]);
    $case('messenger bad signal', true, [['messenger' => ['stop_worker_on_signals' => ['NOPE']]]]);
    $case('messenger middleware forms', true, [['messenger' => ['buses' => ['b' => ['default_middleware' => 'allow_no_handlers', 'middleware' => ['m1', ['id' => 'm2', 'arguments' => [1]], ['factory' => ['x', 'y']]]], 'c' => ['default_middleware' => true, 'middleware' => ['m' => [1, 2]]]]]]]);
    $case('messenger middleware too many keys', true, [['messenger' => ['buses' => ['b' => ['middleware' => [['a' => 1, 'b' => 2]]]]]]]);
    $case('workflow named workflows', true, [$base + ['workflows' => ['workflows' => ['type' => 'workflow', 'supports' => ['App\Workflow\Subject'], 'places' => ['draft', 'published'], 'transitions' => [['name' => 'publish', 'from' => 'draft', 'to' => 'published']], 'events_to_dispatch' => [], 'metadata' => ['title' => 'Workflows']]]]]);
    $case('workflow not an array', true, [$base + ['workflows' => ['blog' => 'foo']]]);
    $case('workflow enum arcs', true, [$base + ['workflows' => ['workflows' => ['enum' => [
        'supports' => ['App\Workflow\Subject'],
        'places' => Places::cases(),
        'initial_marking' => Places::A,
        'transitions' => [
            ['name' => 'one', 'from' => [Places::A], 'to' => [['place' => Places::B, 'weight' => 2]]],
            ['name' => 'two', 'from' => ['place' => Places::B, 'weight' => 3], 'to' => ['place' => Places::C]],
        ],
    ]]]]]);
    $case('workflow places glob', true, [$workflow(['places' => 'App\Workflow\States::*E*', 'transitions' => [$transition]])]);
    $case('workflow places bad glob', true, [$workflow(['places' => 'App\Workflow\States', 'transitions' => [$transition]])]);
    $case('workflow places missing class', true, [$workflow(['places' => 'App\Nope::*', 'transitions' => [$transition]])]);
    $case('workflow places no match', true, [$workflow(['places' => 'App\Workflow\States::ZZZ*', 'transitions' => [$transition]])]);
    $case('workflow places keyed', true, [$workflow(['places' => ['a' => null, 'b' => ['metadata' => ['x' => 1]], 'c'], 'transitions' => [$transition]])]);
    $case('workflow transitions keyed', true, [$workflow(['places' => ['a', 'b'], 'transitions' => ['go' => ['from' => 'a', 'to' => 'b'], 'x' => ['key' => 'k', 'from' => 'a', 'to' => ['place' => 'b', 'weight' => 2]]]])]);
    $case('workflow transition without name', true, [$workflow(['places' => ['a', 'b'], 'transitions' => [['from' => 'a', 'to' => 'b']]])]);
    $case('workflow arcs xml', true, [$workflow(['places' => ['a', 'b'], 'transitions' => [['name' => 't', 'from' => ['value' => 'a', 'weight' => 2], 'to' => [['value' => 'b', 'weight' => 3], 'a']]]])]);
    $case('workflow arc not a string', true, [$workflow(['places' => ['a', 'b'], 'transitions' => [['name' => 't', 'from' => [1.5], 'to' => 'b']]])]);
    $case('workflow weight zero', true, [$workflow(['places' => ['a', 'b'], 'transitions' => [['name' => 't', 'from' => 'a', 'to' => 'b', 'weight' => 0]]])]);
    $case('workflow supports missing class', true, [$base + ['workflows' => ['workflows' => ['w' => ['supports' => ['App\Nope'], 'places' => ['a'], 'transitions' => [$transition]]]]]]);
    $case('workflow supports and strategy', true, [$workflow(['support_strategy' => 's', 'places' => ['a'], 'transitions' => [$transition]])]);
    $case('workflow neither supports nor strategy', true, [$base + ['workflows' => ['workflows' => ['w' => ['places' => ['a'], 'transitions' => [$transition]]]]]]);
    $case('workflow events', true, [$workflow(['places' => ['a'], 'transitions' => [$transition], 'events_to_dispatch' => ['workflow.enter', 'workflow.leave']])]);
    $case('workflow bad events', true, [$workflow(['places' => ['a'], 'transitions' => [$transition], 'events_to_dispatch' => ['nope']])]);
    $case('workflow xml event_to_dispatch null', true, [$workflow(['places' => ['a'], 'transitions' => [$transition], 'event_to_dispatch' => null])]);
    $case('workflow validators missing', true, [$workflow(['places' => ['a'], 'transitions' => [$transition], 'definition_validators' => ['App\Nope']])]);
    $case('workflow validators not a validator', true, [$workflow(['places' => ['a'], 'transitions' => [$transition], 'definition_validators' => ['App\Workflow\Subject']])]);
    $case('workflow disable one', true, [$base + ['workflows' => ['w' => ['enabled' => false]]]]);
    $case('workflow enabled flag', true, [$base + ['workflows' => ['enabled' => true, 'w' => ['supports' => ['App\Workflow\Subject'], 'places' => ['a'], 'transitions' => [$transition]]]]]);
    $case('workflow single enabled entry', true, [$base + ['workflows' => [['enabled' => true]]]]);
    $case('serializer default context', true, [['serializer' => ['default_context' => ['foo' => 'bar']]]]);
    $case('serializer detailed errors off', true, [['serializer' => ['default_context' => ['foo' => 'bar', 'json_decode_detailed_errors' => false]]]]);
    $case('serializer merged', true, [['serializer' => ['default_context' => ['foo' => 'bar', 'json_decode_detailed_errors' => false]]], ['serializer' => ['default_context' => ['foobar' => 'baz']]]]);
    $case('serializer null debug', true, [['serializer' => null]]);
    $case('serializer null no debug', false, [['serializer' => null]]);
    $case('serializer named', true, [['serializer' => ['named_serializers' => ['api' => ['default_context' => ['a' => 1]]]]]]);
    $case('serializer named default', true, [['serializer' => ['named_serializers' => ['default' => []]]]]);
    $case('http client scoped inherit', true, [['http_client' => [
        'default_options' => ['rate_limiter' => 'default_limiter', 'retry_failed' => ['max_retries' => 77]],
        'scoped_clients' => [
            'foo' => ['base_uri' => 'http://example.com'],
            'bar' => ['base_uri' => 'http://example.com', 'rate_limiter' => true, 'retry_failed' => true],
            'baz' => ['base_uri' => 'http://example.com', 'rate_limiter' => false, 'retry_failed' => false],
            'qux' => ['base_uri' => 'http://example.com', 'rate_limiter' => 'foo_limiter', 'retry_failed' => ['max_retries' => 88, 'delay' => 999]],
        ],
    ]]]);
    $case('http client options', true, [['http_client' => [
        'default_options' => ['headers' => ['X-A' => 'b'], 'resolve' => ['host' => 'h', 'value' => '1.2.3.4'], 'retry_failed' => ['http_codes' => [429, '500' => ['GET', 'post'], ['code' => 503, 'methods' => 'put'], 504 => true]], 'caching' => ['max_ttl' => null]],
        'scoped_clients' => ['a' => 'http://a', 'b' => ['scope' => 'x', 'query' => ['key' => 'k', 'value' => 'v']], 'c' => ['scope' => 'y', 'query' => ['q' => 1]]],
    ]]]);
    $case('http client scoped without scope', true, [['http_client' => ['scoped_clients' => ['a' => ['auth_basic' => 'x']]]]]);
    $case('http client retry strategy and options', true, [['http_client' => ['default_options' => ['retry_failed' => ['retry_strategy' => 's', 'delay' => 1]]]]]);
    $case('form csrf field_attr', false, [['form' => ['csrf_protection' => ['field_attr' => ['data-example-attr' => 'value']]]]]);
    foreach (['CONNECT', 'GET', 'HEAD', 'TRACE'] as $method) {
        $case('http method override '.$method, true, [['allowed_http_method_override' => [$method]]]);
    }
    $case('http method override ok', true, [['allowed_http_method_override' => ['PUT', 'delete']]]);
    foreach (['remote_event', 'remote-event'] as $key) {
        foreach ([true, false] as $enabled) {
            $case('remote event '.$key.' '.var_export($enabled, true), true, [$base + [$key => ['enabled' => $enabled]]]);
        }
    }
    $smime = static fn (array $s) => [$base + ['mailer' => ['dsn' => 'null://null', 'smime_encrypter' => $s + ['repository' => 'my_certificate_repository']]]];
    foreach ([['cipher' => 'AES_256_CBC'], ['cipher' => 'RC2_40'], [], ['cipher' => 'NOT_A_CIPHER'], ['cipher' => 123456], ['cipher' => 9]] as $i => $s) {
        $case('smime '.$i, true, $smime($s));
    }
    $case('mailer dsn and transports', true, [['mailer' => ['dsn' => 'a://', 'transports' => ['main' => 'b://']]]]);
    $case('mailer envelope and headers', true, [['mailer' => ['envelope' => ['recipients' => ['a@b', '', 'c@d'], 'allowed_recipients' => 'x'], 'headers' => ['From' => 'me', 'X-A' => ['value' => 'b'], 'X-B' => ['c', 'd']]]]]);
    $case('trusted', true, [['trusted_hosts' => 'example.com', 'trusted_proxies' => 'private_ranges', 'trusted_headers' => '']]);
    $case('trusted subnets', true, [['trusted_proxies' => 'PRIVATE_SUBNETS']]);
    $case('cache pools', true, [['cache' => ['pools' => ['p1' => ['adapter' => 'cache.adapter.redis'], 'p2' => ['adapters' => ['a', 'b' => ['provider' => 'x', 'name' => 'n'], ['name' => 'm'], 'k' => 'v']], 'p3' => ['adapters' => [['a', 'b']]]]]]]);
    $case('cache pool provider with adapters', true, [['cache' => ['pools' => ['p' => ['adapters' => ['a', 'b'], 'provider' => 'x']]]]]);
    $case('cache reserved', true, [['cache' => ['pools' => ['cache.app' => []]]]]);
    $case('php errors log xml', true, [['php_errors' => ['log' => [['type' => 8, 'logLevel' => 'info'], ['type' => 2, 'logLevel' => 'error']]]]]);
    $case('php errors log invalid', true, [['php_errors' => ['log' => 'yes']]]);
    $case('php errors null debug on', true, [['php_errors' => ['log' => null, 'throw' => null]]]);
    $case('php errors null debug off', false, [['php_errors' => ['log' => null, 'throw' => null]]]);
    $case('exceptions', true, [['exceptions' => ['App\E' => ['log_level' => 'info', 'status_code' => 0], 'App\F' => ['status_code' => 422, 'log_channel' => 'c']]]]);
    $case('exceptions bad level', true, [['exceptions' => ['App\E' => ['log_level' => 'loud']]]]);
    $case('exceptions bad status', true, [['exceptions' => ['App\E' => ['status_code' => 99]]]]);
    $case('rate limiter', true, [['rate_limiter' => ['api' => ['policy' => 'token_bucket', 'limit' => 5, 'rate' => ['interval' => '1 minute']], 'c' => ['policy' => 'compound', 'limiters' => 'api']]]]);
    $case('rate limiter no limit', true, [['rate_limiter' => ['api' => ['policy' => 'fixed_window']]]]);
    $case('rate limiter anchor policy', true, [['rate_limiter' => ['api' => ['policy' => 'token_bucket', 'limit' => 1, 'anchor_at' => 'x']]]]);
    $case('rate limiter anchor interval', true, [['rate_limiter' => ['api' => ['policy' => 'fixed_window', 'limit' => 1, 'interval' => '1 week', 'anchor_at' => 'x']]]]);
    $case('rate limiter anchor ok', true, [['rate_limiter' => ['limiters' => ['api' => ['policy' => 'fixed_window', 'limit' => 1, 'interval' => '2 MONTHS', 'anchor_at' => 'x']]]]]);
    $case('validation auto mapping', true, [['validation' => ['auto_mapping' => ['App\A\\' => [], 'App\B\\' => ['s1'], ['namespace' => 'App\C\\', 'service' => 'x'], 'App\D\\']]]]);
    $case('validation static method false', true, [['validation' => ['static_method' => false]]]);
    $case('translator globals', true, [['translator' => ['globals' => ['v' => '3.14', 'm' => ['message' => 'hi', 'parameters' => ['%a%' => 'b']], 'bad' => ['value' => 1, 'message' => 'x']]]]]);
    $case('translator globals ok', true, [['translator' => ['globals' => ['v' => '3.14', 'm' => ['message' => 'hi', 'parameters' => ['%a%' => 'b'], 'domain' => 'd']]]]]);
    $case('asset mapper paths', true, [['asset_mapper' => ['paths' => ['assets/', 'lib/' => 'lib', ['value' => 'x/', 'namespace' => 'ns'], ['value' => 'y/']], 'precompress' => ['formats' => ['gzip']]]]]);
    $case('asset mapper bad format', true, [['asset_mapper' => ['precompress' => ['formats' => ['zip']]]]]);
    $case('request formats', true, [['request' => ['formats' => ['jsonld' => 'application/ld+json', 'csv' => ['mime_type' => ['text/csv', 'text/plain']], 'x' => ['a', 'b']]]]]);
    $case('html sanitizer', true, [['html_sanitizer' => ['sanitizers' => ['s' => ['allow_elements' => ['i' => '*', 'a' => ['attribute' => ['title']], 'b' => 1], 'allow_attributes' => ['x' => ['element' => 'a']]]]]]]);
    $case('html sanitizer ok', true, [['html_sanitizer' => ['sanitizers' => ['s' => ['allow_elements' => ['i' => '*', 'a' => ['attribute' => ['title']]], 'allow_attributes' => ['x' => ['element' => 'a']], 'drop_attributes' => ['y' => '*']]]]]]);
    $case('csrf', true, [['csrf_protection' => null, 'form' => ['csrf_protection' => false]]]);
    $case('http cache deprecated option', true, [['http_cache' => ['terminate_on_cache_hit' => true]]]);
    $case('profiler deprecated option', true, [['profiler' => ['collect_serializer_data' => true]]]);
    $case('uid', true, [['uid' => ['default_uuid_version' => 4, 'name_based_uuid_namespace' => 'n']]]);
    $case('notifier and webhook', true, [['notifier' => ['channel_policy' => ['urgent' => 'email', 'high' => ['sms', 'chat']], 'admin_recipients' => [['email' => 'a@b']]], 'webhook' => ['routing' => ['t' => ['service' => 's']]]]]);
    $case('json streamer', true, [['json_streamer' => ['default_options' => ['include_null_properties' => true, 'extra' => 1]]]]);

    echo json_encode([
        'classes' => $availability,
        'platform' => typed_value($platform),
        'dumps' => $dumps,
        'cases' => $cases,
    ], \JSON_UNESCAPED_SLASHES | \JSON_THROW_ON_ERROR), "\n";
}
