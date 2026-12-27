<?php
// JWS algorithm vectors of web-token/jwt-library 4.3.1 for the JOSE subset
// of security-http (src/access_token/oidc/jose.rs; scripts/record.sh
// security-http-jws). web-token is not in upstream/: JOSE_VENDOR_DIR is a
// `composer require web-token/jwt-library:4.3.1` directory, mounted at
// /jose.
//
// Records:
// - "keys": a private key per kind, with its RFC 7638 thumbprint;
// - "signatures": per algorithm, a key's signature of an input, and
//   whether the algorithm gives the same signature again;
// - "verify": per case, what verify() gives for a changed key, input or
//   signature: true, false, or the exception's class and message;
// - "sign": per case, the exception of a sign() with a key that cannot
//   sign.
//
// Output: crates/security-http/tests/data/jws.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL & ~E_USER_DEPRECATED);
require '/jose/vendor/autoload.php';

use Jose\Component\Core\JWK;
use Jose\Component\Core\Util\Base64UrlSafe;
use Jose\Component\Core\Util\ECKey;
use Jose\Component\KeyManagement\JWKFactory;
use Jose\Component\Signature\Algorithm as A;

$keys = [
    'rsa' => JWKFactory::createRSAKey(2048)->all(),
    'rsa3072' => JWKFactory::createRSAKey(3072)->all(),
    'oct' => ['kty' => 'oct', 'k' => Base64UrlSafe::encodeUnpadded(random_bytes(64))],
    'P-256' => ECKey::createECKey('P-256')->all(),
    'P-384' => ECKey::createECKey('P-384')->all(),
    'P-521' => ECKey::createECKey('P-521')->all(),
];
$algorithms = [
    [new A\RS256(), 'rsa'], [new A\RS384(), 'rsa'], [new A\RS512(), 'rsa3072'],
    [new A\PS256(), 'rsa'], [new A\PS384(), 'rsa3072'], [new A\PS512(), 'rsa'],
    [new A\HS256(), 'oct'], [new A\HS384(), 'oct'], [new A\HS512(), 'oct'],
    [new A\ES256(), 'P-256'], [new A\ES384(), 'P-384'], [new A\ES512(), 'P-521'],
];
$enc = Base64UrlSafe::encodeUnpadded(...);
$guard = static function (callable $call): mixed {
    try {
        return $call();
    } catch (Throwable $e) {
        return ['class' => $e::class, 'message' => $e->getMessage()];
    }
};
$without = static fn (array $key, string ...$names): array => array_diff_key($key, array_flip($names));

// A MacAlgorithm has hash() where a SignatureAlgorithm has sign().
$create = static fn (Jose\Component\Core\Algorithm $a, JWK $key, string $input): string => $a instanceof A\MacAlgorithm ? $a->hash($key, $input) : $a->sign($key, $input);

$signatures = $verify = $sign = [];
$input = 'eyJhbGciOiJ4In0.cGF5bG9hZA';
foreach ($algorithms as [$algorithm, $name]) {
    $key = $keys[$name];
    $signature = $create($algorithm, new JWK($key), $input);
    $signatures[] = [
        'alg' => $algorithm->name(), 'key' => $name, 'input' => $input, 'signature' => $enc($signature),
        'repeats' => $signature === $create($algorithm, new JWK($key), $input),
    ];

    $flipped = $signature;
    $flipped[5] = chr(ord($flipped[5]) ^ 1);
    $public = 'oct' === $name ? $key : (new JWK($key))->toPublic()->all();
    $cases = [
        'public key' => [$public, $input, $signature],
        'other input' => [$public, $input.'x', $signature],
        'changed signature' => [$public, $input, $flipped],
        'short signature' => [$public, $input, substr($signature, 0, -1)],
        'long signature' => [$public, $input, $signature."\0"],
        'empty signature' => [$public, $input, ''],
        'other key type' => [['kty' => 'other'] + $public, $input, $signature],
    ];
    foreach (['rsa' => ['n', 'e'], 'oct' => ['k'], 'P-' => ['x', 'y', 'crv']] as $prefix => $members) {
        if (!str_starts_with($name, $prefix)) {
            continue;
        }
        foreach ($members as $member) {
            $cases["without $member"] = [$without($public, $member), $input, $signature];
        }
    }
    if ('oct' === $name) {
        $cases['short key'] = [['k' => $enc('short')] + $key, $input, $signature];
        $cases['key one byte short'] = [['k' => $enc(str_repeat('a', strlen($signature) - 1))] + $key, $input, $signature];
    }
    foreach ($cases as $label => [$k, $i, $s]) {
        $verify[] = [
            'alg' => $algorithm->name(), 'case' => $label, 'key' => $k, 'input' => $i, 'signature' => $enc($s),
            'result' => $guard(static fn () => $algorithm->verify(new JWK($k), $i, $s)),
        ];
    }

    $bad = 'oct' === $name
        ? ['without k' => $without($key, 'k'), 'other key type' => ['kty' => 'RSA'] + $key]
        : ['public key' => $public, 'other key type' => ['kty' => 'oct'] + $key];
    foreach ($bad as $label => $k) {
        $result = $guard(static fn () => $enc($create($algorithm, new JWK($k), $input)));
        $sign[] = ['alg' => $algorithm->name(), 'case' => $label, 'key' => $k, 'result' => $result];
    }
    if (str_starts_with($name, 'rsa')) {
        // RFC 7518 permits a private key without its primes. The result says
        // if the signature is good, as PSS signatures are random.
        foreach (['without primes' => ['p', 'q', 'dp', 'dq', 'qi'], 'without CRT values' => ['dp', 'dq', 'qi'], 'without q' => ['q']] as $label => $names) {
            $k = $without($key, ...$names);
            $result = $guard(static fn () => $algorithm->verify(new JWK($public), $input, $create($algorithm, new JWK($k), $input)));
            $sign[] = ['alg' => $algorithm->name(), 'case' => $label, 'key' => $k, 'result' => $result];
        }
    }
}

echo json_encode([
    'version' => Composer\InstalledVersions::getPrettyVersion('web-token/jwt-library'),
    'keys' => array_map(static fn (array $key): array => ['jwk' => $key, 'thumbprint' => (new JWK($key))->thumbprint('sha256')], $keys),
    'signatures' => $signatures,
    'verify' => $verify,
    'sign' => $sign,
], JSON_THROW_ON_ERROR | JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES), "\n";
