<?php
// What ext-couchbase 3.2 does, for crates/cache/tests/data/couchbase.json
// (scripts/record.sh cache-couchbase): the flags and bytes a Collection
// stores for strings, what get()->content() gives back for stored flags,
// the results of exists(), the mutation tokens of upsert() and remove(),
// expiry, and the exceptions (class, message, code, parents) of the calls
// CouchbaseCollectionAdapter makes and of createConnection(). Bytes are hex.
//
// Needs ext-couchbase >= 3.0.5 < 4.0, which the oracle image does not have:
// run in an image with it (php2rust-cache-oracle:...-couchbase3.2.2:
// libcouchbase 3.3.18 and php-couchbase 3.2.2 built from source, without
// OpenSSL), with Couchbase Server 6.5.1 at COUCHBASE_HOST set up as
// symfony's integration-tests workflow does (bucket "cache", ephemeral).

require '/demo/vendor/autoload.php';

use Couchbase\GetOptions;
use Couchbase\UpsertOptions;
use Symfony\Component\Cache\Adapter\CouchbaseCollectionAdapter;

$host = getenv('COUCHBASE_HOST') ?: '127.0.0.1';
$user = getenv('COUCHBASE_USER') ?: 'Administrator';
$pass = getenv('COUCHBASE_PASS') ?: '111111@';

$call = static function (callable $f): array {
    try {
        $result = $f();

        return ['result' => $result];
    } catch (\Throwable $e) {
        return ['error' => [
            'class' => $e::class,
            'message' => $e->getMessage(),
            'code' => $e->getCode(),
            'parents' => array_values(class_parents($e)),
        ]];
    }
};

$collection = CouchbaseCollectionAdapter::createConnection("couchbase://$host/cache", ['username' => $user, 'password' => $pass]);
$prefix = 'php2rust-recorder-';

$raw = static fn (?string $bytes, int $flags, int $datatype): array => [null === $bytes ? null : bin2hex($bytes), $flags, $datatype];
$rawEncoder = static fn (array $value): array => [hex2bin($value[0]), $value[1], $value[2]];

$out = [
    'php' => PHP_VERSION,
    'couchbase' => phpversion('couchbase'),
    'stored' => [],
    'decoded' => [],
    'exists' => [],
    'tokens' => [],
    'expiry' => [],
    'errors' => [],
    'connections' => [],
];

// The bytes and flags upsert() stores for strings (all that the adapter stores).
foreach (['', 'abc', "\0\xff\x80", str_repeat('x', 300), '{"a":1}', '123', 'true'] as $i => $value) {
    $collection->upsert($prefix.'stored'.$i, $value);
    $out['stored'][] = [
        'value' => bin2hex($value),
        'stored' => $collection->get($prefix.'stored'.$i, (new GetOptions())->decoder($raw))->content(),
        'content' => $call(static fn () => ($c = $collection->get($prefix.'stored'.$i)->content()) === null ? null : bin2hex($c)),
    ];
}

// What content() gives for the string formats (common flags 0x04 string, 0x03 raw) and legacy flags 0.
foreach ([['616263', 0x04000000, 0], ['00ff', 0x03000000, 0], ['616263', 0, 0], ['22616222', 0, 0]] as $i => $stored) {
    $collection->upsert($prefix.'decoded'.$i, $stored, (new UpsertOptions())->encoder($rawEncoder));
    $content = $collection->get($prefix.'decoded'.$i)->content();
    $out['decoded'][] = ['stored' => $stored, 'content' => is_string($content) ? ['string' => bin2hex($content)] : ['value' => $content]];
}

$collection->upsert($prefix.'present', 'v');
$collection->upsert($prefix.'removed', 'v');
$collection->remove($prefix.'removed');
foreach (['present', 'missing', 'removed'] as $key) {
    $out['exists'][$key] = $call(static fn () => $collection->exists($prefix.$key)->exists());
}

$upsert = $collection->upsert($prefix.'token', 'v');
$remove = $collection->remove($prefix.'token');
foreach (['upsert' => $upsert, 'remove' => $remove] as $name => $result) {
    $token = $result->mutationToken();
    $out['tokens'][$name] = null === $token ? null : ['bucket' => $token->bucketName()];
}

// Expiry: relative up to 30 days, a Unix time above (so 31 days is long past).
$collection->upsert($prefix.'expiry-day', 'v', (new UpsertOptions())->expiry(86400));
$collection->upsert($prefix.'expiry-31-days', 'v', (new UpsertOptions())->expiry(31 * 86400));
foreach (['expiry-day', 'expiry-31-days'] as $key) {
    $out['expiry'][$key] = [
        'exists' => $call(static fn () => $collection->exists($prefix.$key)->exists()),
        'get' => $call(static fn () => $collection->get($prefix.$key)->content()),
    ];
}

$out['errors'] = [
    'get_missing' => $call(static fn () => $collection->get($prefix.'missing')),
    'remove_missing' => $call(static fn () => $collection->remove($prefix.'missing')),
    'get_key_251' => $call(static fn () => $collection->get(str_repeat('k', 251))),
    'upsert_21_mib' => $call(static fn () => $collection->upsert($prefix.'big', str_repeat('v', 21 * 1024 * 1024))),
];

// A scope and collection in the DSN, on a server without collections (6.5 has them only as a preview).
$named = CouchbaseCollectionAdapter::createConnection("couchbase://$host/cache/scope1/collection1", ['username' => $user, 'password' => $pass]);
$out['errors']['named_collection_get'] = $call(static fn () => $named->get($prefix.'missing'));
$out['errors']['named_collection_upsert'] = $call(static fn () => $named->upsert($prefix.'named', 'v')::class);
$out['errors']['default_collection_by_name'] = $call(static fn () => CouchbaseCollectionAdapter::createConnection("couchbase://$host/cache/_default/_default", ['username' => $user, 'password' => $pass])->upsert($prefix.'present', 'v')::class);

$connect = static fn (array|string $dsn, array $options = []) => $call(static fn () => CouchbaseCollectionAdapter::createConnection($dsn, $options)::class);
$out['connections'] = [
    'not_couchbase' => $connect('redis://127.0.0.1'),
    'wrong_password' => $connect("couchbase://$host/cache", ['username' => $user, 'password' => 'wrong']),
    'credentials_in_dsn' => $connect('couchbase://'.rawurlencode($user).':'.rawurlencode($pass)."@$host/cache"),
    'port_dropped' => $connect("couchbase://$host:1/cache", ['username' => $user, 'password' => $pass]),
    'unparsable' => $connect("couchbase://$host:1,$host/cache", ['username' => $user, 'password' => $pass]),
    'two_dsns' => $connect(["couchbase://$host/cache", "couchbase://$host/cache"], ['username' => $user, 'password' => $pass]),
    'missing_bucket' => $connect("couchbase://$host/missing", ['username' => $user, 'password' => $pass]),
];

foreach (['stored0', 'stored1', 'stored2', 'stored3', 'stored4', 'stored5', 'stored6', 'decoded0', 'decoded1', 'decoded2', 'decoded3', 'present', 'expiry-day', 'expiry-31-days'] as $key) {
    try {
        $collection->remove($prefix.$key);
    } catch (\Couchbase\DocumentNotFoundException) {
    }
}

echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
