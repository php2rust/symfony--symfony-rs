<?php
// What ext-memcached does, for crates/cache/tests/data/memcached.json
// (scripts/record.sh cache-memcached): the class constants, the options of
// a new \Memcached, the options and servers MemcachedAdapter::
// createConnection() gives for the DSNs and options of MemcachedAdapterTest
// and a few more, and the flags and bytes it stores for strings (read back
// with the text protocol from the server at MEMCACHED_HOST:11211). Strings
// are hex where they may hold any byte.
//
// Needs ext-memcached, which the oracle image does not have: run in an
// image with it (php2rust-cache-oracle:...-memcached3.4.0: libmemcached
// 1.1.4 and php-memcached 3.4.0 built from source, JSON serializer on, SASL
// off), with a memcached 1.6 server at MEMCACHED_HOST.

require '/demo/vendor/autoload.php';

use Symfony\Component\Cache\Adapter\MemcachedAdapter;

$constants = (new ReflectionClass(Memcached::class))->getConstants();
$options = array_filter($constants, static fn ($name) => str_starts_with($name, 'OPT_'), ARRAY_FILTER_USE_KEY);

// The options in their order, as [key, value] pairs (JSON objects lose it).
$pairs = static fn (array $options): array => array_map(null, array_keys($options), array_values($options));

$getOptions = static function (Memcached $client) use ($options): array {
    $values = [];
    foreach ($options as $name => $option) {
        $values[$name] = @$client->getOption($option);
    }

    return $values;
};

$out = [
    'php' => PHP_VERSION,
    'memcached' => phpversion('memcached'),
    'libmemcached' => Memcached::LIBMEMCACHED_VERSION_HEX,
    'constants' => $constants,
    'defaults' => $getOptions(new Memcached()),
    'connections' => [],
    'errors' => [],
    'stored' => [],
];

$connections = [
    [[], []],
    [[], ['binary_protocol' => false]],
    [[], ['libketama_compatible' => false, 'distribution' => 'modula', 'compression' => true, 'serializer' => 'php', 'hash' => 'md5']],
    [[], ['libketama_compatible' => true]],
    [[], ['distribution' => 'consistent']],
    [[], ['hash' => 'crc', 'distribution' => 'virtual_bucket']],
    [[], ['serializer' => 'json']],
    [[], ['prefix_key' => 'pre_', 'compression' => false, 'compression_type' => 1]],
    [[], [Memcached::OPT_RETRY_TIMEOUT => 8, 'connect_timeout' => '250', 'unknown_option' => 1]],
    ['memcached://127.0.0.1/50', []],
    ['memcached://localhost:11222?weight=25', []],
    ['memcached:///var/run/memcached.sock?weight=25', []],
    ['memcached:///var/local/run/memcached.socket?weight=25', []],
    [['memcached://127.0.0.1/50'], []],
    [[['127.0.0.1', 11211]], []],
    [[['localhost', '11222', 25]], []],
    ['memcached://localhost:11222?retry_timeout=10', [Memcached::OPT_RETRY_TIMEOUT => 8]],
    ['memcached://localhost:11222?socket_recv_size=1&socket_send_size=2', [Memcached::OPT_RETRY_TIMEOUT => 8]],
    ['memcached:?host[localhost]&host[localhost:12345]&host[/some/memcached.sock:]=3', []],
    ['memcached://localhost?host[foo.bar]=3', []],
    [['memcached://a', 'memcached://b:1/2'], ['tcp_keepalive' => true]],
];
foreach ($connections as [$servers, $connectionOptions]) {
    $client = MemcachedAdapter::createConnection($servers, $connectionOptions);
    $out['connections'][] = [
        'servers' => $servers,
        'options' => $pairs($connectionOptions),
        'get_options' => $getOptions($client),
        'server_list' => $client->getServerList(),
    ];
}

foreach ([
    [[], ['hash' => 'zyx']],
    [[], ['serializer' => 'zyx']],
    [[], ['distribution' => 'zyx']],
    [[], ['serializer' => 'igbinary']],
    [[], ['serializer' => 'msgpack']],
    [[], ['compression_type' => 3]],
    [[], ['prefix_key' => str_repeat('p', 200)]],
    [[], ['hash' => 'hsieh']],
    ['redis://localhost', []],
    ['memcached://', []],
    ['memcached:?host=localhost', []],
] as [$servers, $connectionOptions]) {
    try {
        MemcachedAdapter::createConnection($servers, $connectionOptions);
        $error = null;
    } catch (Throwable $e) {
        $error = ['class' => $e::class, 'message' => $e->getMessage()];
    }
    $out['errors'][] = ['servers' => $servers, 'options' => $pairs($connectionOptions), 'error' => $error];
}

// A client of a server that does not answer.
$client = MemcachedAdapter::createConnection('memcached://127.0.0.1:1');
$out['dead_server'] = ['get' => $client->get('foo'), 'code' => $client->getResultCode(), 'message' => $client->getResultMessage()];
$client->getMulti(['foo']);
$out['dead_server']['get_multi'] = ['code' => $client->getResultCode(), 'message' => $client->getResultMessage()];

// Result codes and messages of failed calls.
$results = [];
$client = new Memcached();
$client->get('foo');
$results['no_servers_get'] = [$client->getResultCode(), $client->getResultMessage()];
foreach ([true, false] as $binary) {
    $client = MemcachedAdapter::createConnection('memcached://'.(getenv('MEMCACHED_HOST') ?: '127.0.0.1'), ['binary_protocol' => $binary]);
    $name = $binary ? 'binary' : 'text';
    $results[$name.'_get_miss'] = [$client->get('symfony-rs-missing'), $client->getResultCode(), $client->getResultMessage()];
    $results[$name.'_get_multi_miss'] = [$client->getMulti(['symfony-rs-missing']), $client->getResultCode(), $client->getResultMessage()];
    $results[$name.'_key_250'] = [$client->get(str_repeat('k', 250)), $client->getResultCode(), $client->getResultMessage()];
    $results[$name.'_key_251'] = [$client->get(str_repeat('k', 251)), $client->getResultCode(), $client->getResultMessage()];
    $results[$name.'_set_multi_key_251'] = [$client->setMulti([str_repeat('k', 251) => 'v']), $client->getResultCode(), $client->getResultMessage()];
    $results[$name.'_key_space'] = [$client->get('a b'), $client->getResultCode(), $client->getResultMessage()];
    $results[$name.'_delete_multi'] = [$client->setMulti(['symfony-rs-d1' => 'v']), $client->deleteMulti(['symfony-rs-d1', 'symfony-rs-d2']), $client->getResultCode(), $client->getResultMessage()];
    $big = '';
    mt_srand(7);
    for ($i = 0; $i < 1100000; ++$i) {
        $big .= chr(mt_rand(0, 255));
    }
    $results[$name.'_set_multi_too_big'] = [$client->setMulti(['symfony-rs-big' => $big]), $client->getResultCode(), $client->getResultMessage()];
    $results[$name.'_get_after_too_big'] = [$client->get('symfony-rs-big'), $client->getResultCode(), $client->getResultMessage()];
    $results[$name.'_flush'] = [$client->flush(), $client->getResultCode(), $client->getResultMessage()];
}
$out['results'] = $results;

// The server of each key: libketama's continuum over three servers.
$keys = [];
for ($i = 0; $i < 64; ++$i) {
    $keys[] = 'key-'.$i;
}
$keys[] = '';
$keys[] = str_repeat('x', 200);
$out['server_by_key'] = [];
foreach ([
    [[['10.0.0.1', 11211], ['10.0.0.2', 11211], ['10.0.0.3', 11211]], []],
    [[['10.0.0.1', 11211, 1], ['10.0.0.2', 11212, 3], ['/tmp/m.sock', 0, 2]], []],
    [[['10.0.0.1', 11211], ['10.0.0.2', 11211]], ['libketama_compatible' => false]],
    [[['10.0.0.1', 11211], ['10.0.0.2', 11211], ['10.0.0.3', 11211]], ['prefix_key' => 'p:']],
] as [$servers, $connectionOptions]) {
    $client = MemcachedAdapter::createConnection($servers, $connectionOptions);
    $hosts = [];
    foreach ($keys as $key) {
        $server = $client->getServerByKey($key);
        $hosts[] = false === $server ? null : $server['host'].':'.$server['port'];
    }
    $out['server_by_key'][] = ['servers' => $servers, 'options' => $pairs($connectionOptions), 'keys' => $keys, 'hosts' => $hosts];
}

// Stored bytes: what setMulti() writes for strings, read back raw.
$host = getenv('MEMCACHED_HOST') ?: '127.0.0.1';
$client = MemcachedAdapter::createConnection('memcached://'.$host);
$socket = fsockopen($host, 11211);
mt_srand(42);
$noise = '';
for ($i = 0; $i < 4000; ++$i) {
    $noise .= chr(mt_rand(0, 255));
}
$texts = [
    'empty' => '',
    'short' => 'foobar',
    'serialized' => serialize(['a' => 1, 'b' => [true, null, 1.5]]),
    'repeat_1999' => str_repeat('ab', 999).'c',
    'repeat_2000' => str_repeat('ab', 1000),
    'repeat_2001' => str_repeat('ab', 1000).'c',
    'text_5000' => substr(str_repeat('The quick brown fox jumps over the lazy dog. ', 120), 0, 5000),
    'noise_2500' => substr($noise, 0, 2500),
    'half_noise_3000' => substr($noise, 0, 1500).str_repeat('x', 1500),
    'mostly_noise_3000' => substr($noise, 0, 2400).str_repeat('x', 600),
    'binary_10000' => str_repeat(substr($noise, 0, 100), 100),
    'long_100000' => str_repeat(substr($noise, 0, 1000).str_repeat("\0", 1000), 50),
];
foreach ($texts as $name => $text) {
    $key = 'symfony-rs-memcached-'.$name;
    if (!$client->setMulti([$key => $text], 0)) {
        throw new LogicException('setMulti() failed: '.$client->getResultMessage());
    }
    fwrite($socket, "get $key\r\n");
    $header = fgets($socket);
    if (!preg_match('/^VALUE \S+ (\d+) (\d+)\r\n$/', $header, $m)) {
        throw new LogicException('unexpected reply: '.$header);
    }
    $data = '';
    while (\strlen($data) < $m[2] + 2) {
        $data .= fread($socket, $m[2] + 2 - \strlen($data));
    }
    fgets($socket); // END
    if ($client->get($key) !== $text) {
        throw new LogicException('get() does not give the text back');
    }
    $out['stored'][] = ['name' => $name, 'value' => bin2hex($text), 'flags' => (int) $m[1], 'data' => bin2hex(substr($data, 0, -2))];
    $client->delete($key);
}
fclose($socket);

echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_PRESERVE_ZERO_FRACTION), "\n";
