<?php

// Records which servers PHP trusts over TLS: the `ssl` context options of
// its streams (http-client's NativeHttpClient, mailer's SocketStream) and
// ext-ldap's LDAP_OPT_X_TLS_* options. Each case is a server's certificate
// and the client's options; the answer is whether PHP talks to the server,
// and its message when it does not.
//
// libldap checks a server called `localhost` by the machine's own name, so
// the servers are `server.test` (an entry in /etc/hosts).
//
// Run by `scripts/record.sh tls-trust`.

$dir = sys_get_temp_dir().'/tls-trust';
@mkdir($dir);

/** Makes a key and a certificate, signed by $issuer or by itself. */
function certificate(string $name, string $cn, string $extensions, ?array $issuer = null, int $days = 3650): array
{
    global $dir;
    file_put_contents("$dir/$name.cnf", "[req]\ndistinguished_name=dn\n[dn]\n[ext]\n$extensions\n");
    $config = ['config' => "$dir/$name.cnf", 'x509_extensions' => 'ext', 'digest_alg' => 'sha256'];
    $key = openssl_pkey_new(['private_key_bits' => 2048] + $config);
    $csr = openssl_csr_new(['commonName' => $cn], $key, $config);
    $x509 = openssl_csr_sign($csr, $issuer[0] ?? null, $issuer[1] ?? $key, $days, $config, random_int(1, 1 << 30));
    openssl_x509_export($x509, $pem);
    openssl_pkey_export($key, $keyPem, null, $config);
    file_put_contents("$dir/$name.crt", $pem);
    file_put_contents("$dir/$name.key", $keyPem);
    file_put_contents("$dir/$name.pem", $pem.$keyPem);

    return [$x509, $key];
}

$host = 'subjectAltName=DNS:server.test';
$authority = "basicConstraints=critical,CA:TRUE\nkeyUsage=keyCertSign,cRLSign";
$roots = [
    'ca' => [$authority, 3650],
    'other-ca' => [$authority, 3650],
    'expired-ca' => [$authority, 0],
    'not-a-ca' => ['basicConstraints=critical,CA:FALSE', 3650],
    'no-constraints-ca' => ['subjectKeyIdentifier=hash', 3650],
    'no-sign-ca' => ["basicConstraints=critical,CA:TRUE\nkeyUsage=digitalSignature", 3650],
    'clients-ca' => ["$authority\nextendedKeyUsage=clientAuth", 3650],
];
foreach ($roots as $name => [$extensions, $days]) {
    $root = certificate($name, "Test $name", $extensions, null, $days);
    certificate("by-$name", 'server.test', $host, $root);
    if ('ca' === $name) {
        $ca = $root;
    }
}
$intermediate = certificate('intermediate', 'Test Intermediate', $authority, $ca);
certificate('by-intermediate', 'server.test', $host, $intermediate);
file_put_contents("$dir/chain.pem", file_get_contents("$dir/by-intermediate.pem").file_get_contents("$dir/intermediate.crt"));
certificate('other-name', 'other.test', 'subjectAltName=DNS:other.test', $ca);
certificate('localhost', 'localhost', 'subjectAltName=DNS:localhost', $ca);
certificate('machine', gethostname(), 'subjectAltName=DNS:'.gethostname(), $ca);
certificate('common-name', 'server.test', 'basicConstraints=CA:FALSE', $ca);
certificate('common-name-beside', 'server.test', 'subjectAltName=DNS:other.test', $ca);
certificate('expired', 'server.test', $host, $ca, 0);
certificate('for-clients', 'server.test', "$host\nextendedKeyUsage=clientAuth", $ca);
certificate('self-signed', 'server.test', $host);
certificate('self-signed-ca', 'server.test', "$host\nbasicConstraints=critical,CA:TRUE");
certificate('self-signed-other-name', 'other.test', 'subjectAltName=DNS:other.test');
certificate('self-signed-ca-other-name', 'other.test', "subjectAltName=DNS:other.test\nbasicConstraints=critical,CA:TRUE");
certificate('self-signed-expired', 'server.test', $host, null, 0);

$hash = openssl_x509_parse(file_get_contents("$dir/ca.crt"))['hash'];
$otherHash = openssl_x509_parse(file_get_contents("$dir/other-ca.crt"))['hash'];
foreach (['hashed' => "$hash.0", 'plain' => 'ca.pem', 'wrong-hash' => "$otherHash.0", 'gap' => "$hash.1"] as $name => $file) {
    @mkdir("$dir/$name");
    copy("$dir/ca.crt", "$dir/$name/$file");
}
// The certificates of 0 days end now.
sleep(2);

// Each server answers an HTTP request or an LDAP bind.
$server = <<<'PHP'
$context = stream_context_create(['ssl' => ['local_cert' => $argv[1]]]);
$server = stream_socket_server('tcp://127.0.0.1:'.$argv[2], $no, $text, STREAM_SERVER_BIND | STREAM_SERVER_LISTEN, $context);
echo "ready\n";
$c = stream_socket_accept($server, 10);
if ($c && @stream_socket_enable_crypto($c, true, STREAM_CRYPTO_METHOD_TLS_SERVER)) {
    stream_set_timeout($c, 5);
    if ('0' === (string) ($first = fread($c, 1)) || "\x30" === $first) {
        fread($c, 8192);
        fwrite($c, "\x30\x0c\x02\x01\x01\x61\x07\x0a\x01\x00\x04\x00\x04\x00");
        fread($c, 8192);
    } else {
        fwrite($c, "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok");
    }
}
PHP;

$stream = <<<'PHP'
$in = json_decode($argv[1], true);
$messages = [];
set_error_handler(static function ($type, $message) use (&$messages) { $messages[] = $message; return true; });
$c = stream_socket_client('ssl://server.test:'.$in['port'], $no, $text, 5, STREAM_CLIENT_CONNECT, stream_context_create(['ssl' => $in['options']]));
if ($c) {
    fwrite($c, "GET / HTTP/1.0\r\n\r\n");
    $c = str_ends_with((string) stream_get_contents($c), 'ok');
}
echo json_encode(['trusted' => (bool) $c, 'messages' => $messages]);
PHP;

$ldap = <<<'PHP'
$in = json_decode($argv[1], true);
$messages = [];
set_error_handler(static function ($type, $message) use (&$messages) { $messages[] = $message; return true; });
$names = ['require_cert' => LDAP_OPT_X_TLS_REQUIRE_CERT, 'cacertfile' => LDAP_OPT_X_TLS_CACERTFILE, 'cacertdir' => LDAP_OPT_X_TLS_CACERTDIR];
foreach ($in['options'] as $name => $value) {
    ldap_set_option(null, $names[$name], $value);
}
$link = ldap_connect('ldaps://'.($in['host'] ?? 'server.test').':'.$in['port']);
if (!$link) {
    echo json_encode(['trusted' => false, 'messages' => $messages, 'error' => null, 'diagnostic' => null]);
    exit;
}
ldap_set_option($link, LDAP_OPT_PROTOCOL_VERSION, 3);
ldap_set_option($link, LDAP_OPT_NETWORK_TIMEOUT, 5);
$ok = ldap_bind($link, 'cn=a', 'b');
$error = ldap_error($link);
ldap_get_option($link, LDAP_OPT_DIAGNOSTIC_MESSAGE, $diagnostic);
echo json_encode(['trusted' => $ok, 'messages' => $messages, 'error' => $error, 'diagnostic' => $diagnostic]);
PHP;

$port = 18636;
function run(string $client, string $certificate, array $options, ?string $host = null, ?string $config = null): array
{
    global $dir, $port, $server;
    ++$port;
    $process = proc_open([\PHP_BINARY, '-r', $server, '--', "$dir/$certificate.pem", (string) $port], [1 => ['pipe', 'w'], 2 => ['file', '/dev/null', 'w']], $pipes);
    fgets($pipes[1]);
    $given = array_map(static fn ($v) => is_string($v) ? str_replace('{dir}', $dir, $v) : $v, $options);
    $given = json_encode(array_filter(['port' => $port, 'host' => $host, 'options' => (object) $given]));
    $environment = $config ? ['LDAPCONF' => "$dir/$config"] + getenv() : null;
    $client = proc_open([\PHP_BINARY, '-r', $client, '--', $given], [1 => ['pipe', 'w'], 2 => ['file', '/dev/null', 'w']], $out, null, $environment);
    $answer = json_decode(stream_get_contents($out[1]), true);
    proc_close($client);
    proc_terminate($process);
    proc_close($process);
    $answer['messages'] = array_map(static fn ($m) => str_replace([$dir, (string) $port], ['{dir}', '{port}'], $m), $answer['messages']);

    return $answer;
}

// [the server's certificate, the authorities' file]
$servers = [
    'trusted' => ['by-ca', 'ca'],
    'other authority' => ['by-ca', 'other-ca'],
    'authority expired' => ['by-expired-ca', 'expired-ca'],
    'authority is none' => ['by-not-a-ca', 'not-a-ca'],
    'authority without constraints' => ['by-no-constraints-ca', 'no-constraints-ca'],
    'authority may not sign' => ['by-no-sign-ca', 'no-sign-ca'],
    'authority for clients' => ['by-clients-ca', 'clients-ca'],
    'intermediate sent' => ['chain', 'ca'],
    'intermediate not sent' => ['by-intermediate', 'ca'],
    'intermediate is the only authority' => ['by-intermediate', 'intermediate'],
    'intermediate sent and the only authority' => ['chain', 'intermediate'],
    'certificate is the authority' => ['by-ca', 'by-ca'],
    'other name' => ['other-name', 'ca'],
    'common name' => ['common-name', 'ca'],
    'common name beside another name' => ['common-name-beside', 'ca'],
    'expired' => ['expired', 'ca'],
    'for clients' => ['for-clients', 'ca'],
    'self-signed' => ['self-signed', 'ca'],
    'self-signed authority' => ['self-signed-ca', 'ca'],
    'self-signed of another name' => ['self-signed-other-name', 'ca'],
    'self-signed authority of another name' => ['self-signed-ca-other-name', 'ca'],
    'self-signed and expired' => ['self-signed-expired', 'ca'],
    'self-signed is the authority' => ['self-signed', 'self-signed'],
    'self-signed authority is the authority' => ['self-signed-ca', 'self-signed-ca'],
];
$directories = ['hashed', 'plain', 'wrong-hash', 'gap'];

$cases = [];
$add = static function (string $kind, string $client, string $name, string $certificate, array $options, ?string $host = null, ?string $config = null) use (&$cases) {
    $cases[] = ['kind' => $kind, 'name' => $name, 'server' => $certificate, 'host' => $host ?? 'server.test', 'options' => (object) $options, 'config' => $config] + run($client, $certificate, $options, $host, $config);
};
foreach ($servers as $name => [$certificate, $file]) {
    foreach ([
        '' => [],
        ', allow_self_signed' => ['allow_self_signed' => true],
        ', no verify_peer' => ['verify_peer' => false],
        ', no verify_peer_name' => ['verify_peer_name' => false],
        ', nothing verified' => ['verify_peer' => false, 'verify_peer_name' => false],
    ] as $suffix => $options) {
        $add('stream', $stream, $name.$suffix, $certificate, ['cafile' => "{dir}/$file.crt"] + $options);
    }
    foreach (['never' => 0, 'hard' => 1, 'demand' => 2, 'allow' => 3, 'try' => 4] as $level => $value) {
        $add('ldap', $ldap, "$name, $level", $certificate, ['require_cert' => $value, 'cacertfile' => "{dir}/$file.crt"]);
    }
}
foreach ($directories as $name) {
    $add('stream', $stream, "directory $name", 'by-ca', ['capath' => "{dir}/$name"]);
    $add('ldap', $ldap, "directory $name", 'by-ca', ['cacertdir' => "{dir}/$name"]);
}
$add('stream', $stream, 'depth 0', 'by-ca', ['cafile' => '{dir}/ca.crt', 'verify_depth' => 0]);
$add('stream', $stream, 'empty fingerprint list', 'by-ca', ['cafile' => '{dir}/ca.crt', 'peer_fingerprint' => []]);
$add('ldap', $ldap, 'no level', 'by-ca', ['cacertfile' => '{dir}/other-ca.crt']);
$add('ldap', $ldap, 'localhost by that name', 'localhost', ['cacertfile' => '{dir}/ca.crt'], 'localhost');
$add('ldap', $ldap, "localhost by the machine's name", 'machine', ['cacertfile' => '{dir}/ca.crt'], 'localhost');
$add('ldap', $ldap, 'file missing', 'by-ca', ['cacertfile' => '{dir}/missing.crt']);
$add('ldap', $ldap, 'file without certificates', 'by-ca', ['cacertfile' => '{dir}/ca.cnf']);
$add('ldap', $ldap, 'directory missing', 'by-ca', ['cacertdir' => '{dir}/missing']);
$add('ldap', $ldap, 'other file, hashed directory', 'by-ca', ['cacertfile' => '{dir}/other-ca.crt', 'cacertdir' => '{dir}/hashed']);

// The system's authorities, with the one that signed the server: in the
// bundle alone, or in the bundle that ldap.conf names, as Debian's does.
@mkdir("$dir/empty");
@mkdir("$dir/other");
copy("$dir/other-ca.crt", "$dir/other/other-ca.pem");
$bundle = '/etc/ssl/certs/ca-certificates.crt';
file_put_contents($bundle, file_get_contents("$dir/ca.crt"), \FILE_APPEND);
file_put_contents("$dir/ldap.conf", "TLS_CACERT\t$bundle\n");
foreach (['' => null, ', ldap.conf' => 'ldap.conf'] as $suffix => $config) {
    foreach ([
        'system' => [],
        'system, other file' => ['cacertfile' => '{dir}/other-ca.crt'],
        'system, file without certificates' => ['cacertfile' => '{dir}/ca.cnf'],
        'system, other directory' => ['cacertdir' => '{dir}/other'],
        'system, empty directory' => ['cacertdir' => '{dir}/empty'],
        'system, directory missing' => ['cacertdir' => '{dir}/missing'],
    ] as $name => $options) {
        $add('ldap', $ldap, $name.$suffix, 'by-ca', $options, null, $config);
        $add('ldap', $ldap, $name.$suffix.', other server', 'by-other-ca', $options, null, $config);
    }
}

echo json_encode(['php' => \PHP_VERSION, 'openssl' => \OPENSSL_VERSION_TEXT, 'hash' => $hash, 'cases' => $cases], \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE), "\n";
