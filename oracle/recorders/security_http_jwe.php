<?php
// Compact JWE vectors of web-token/jwt-library 4.3.1 for the JWE subset of
// security-http (src/access_token/oidc/jwe.rs; scripts/record.sh
// security-http-jwe). web-token is not in upstream/: JOSE_VENDOR_DIR is a
// `composer require web-token/jwt-library:4.3.1` directory, mounted at
// /jose.
//
// Records:
// - "keys": one private ECDH-ES key per NIST curve;
// - "tokens": per curve and content encryption, a token web-token built
//   for the key (ECDH-ES, with the payload and the extra header given);
// - "decrypt": per case, what JWEDecrypter::decrypt() of a token
//   (possibly changed) with a key set gives: the payload, false, or the
//   exception's class and message;
// - "concat_kdf": ConcatKDF::generate() outputs.
//
// Output: crates/security-http/tests/data/jwe.json

ini_set('display_errors', 'stderr');
error_reporting(E_ALL & ~E_USER_DEPRECATED);
require '/jose/vendor/autoload.php';

use Jose\Component\Core\AlgorithmManager;
use Jose\Component\Core\JWK;
use Jose\Component\Core\JWKSet;
use Jose\Component\Core\Util\ECKey;
use Jose\Component\Encryption\Algorithm\ContentEncryption;
use Jose\Component\Encryption\Algorithm\KeyEncryption\ECDHES;
use Jose\Component\Encryption\Algorithm\KeyEncryption\ECDHSS;
use Jose\Component\Encryption\Algorithm\KeyEncryption\Util\ConcatKDF;
use Jose\Component\Encryption\JWEBuilder;
use Jose\Component\Encryption\JWEDecrypter;
use Jose\Component\Encryption\Serializer\CompactSerializer;
use Jose\Component\Encryption\Serializer\JWESerializerManager;

$contents = [
    new ContentEncryption\A128GCM(), new ContentEncryption\A192GCM(), new ContentEncryption\A256GCM(),
    new ContentEncryption\A128CBCHS256(), new ContentEncryption\A192CBCHS384(), new ContentEncryption\A256CBCHS512(),
];
$manager = new AlgorithmManager([new ECDHES(), new ECDHSS(), ...$contents]);
$serializer = new CompactSerializer();

$keys = [];
foreach (['P-256', 'P-384', 'P-521'] as $crv) {
    $keys[$crv] = ECKey::createECKey($crv, ['use' => 'enc', 'kid' => "enc-$crv"])->all();
}

$build = static function (string $payload, array $key, array $header) use ($manager, $serializer): string {
    return $serializer->serialize((new JWEBuilder($manager))
        ->withPayload($payload)
        ->withSharedProtectedHeader($header)
        ->addRecipient((new JWK($key))->toPublic())
        ->build(), 0);
};

$tokens = [];
foreach ($keys as $crv => $key) {
    foreach ($contents as $content) {
        $header = ['alg' => 'ECDH-ES', 'enc' => $content->name()];
        if ('A192GCM' === $content->name()) {
            $header += ['apu' => 'QWxpY2U', 'apv' => 'Qm9i'];
        }
        $payload = "payload of $crv ".$content->name().' é';
        $tokens[] = ['crv' => $crv, 'header' => $header, 'payload' => $payload, 'token' => $build($payload, $key, $header)];
    }
}

$decrypt = static function (string $token, array $keys) use ($manager): array {
    try {
        $jwe = (new JWESerializerManager([new CompactSerializer()]))->unserialize($token);
        $result = (new JWEDecrypter($manager))->decrypt($jwe, new JWKSet(array_map(static fn ($k) => new JWK($k), $keys)), 0);

        return $result->isDecrypted() ? ['payload' => $result->getJwe()->getPayload()] : ['decrypted' => false];
    } catch (\Throwable $e) {
        return ['exception' => $e::class, 'message' => $e->getMessage()];
    }
};

$b64 = static fn (string $s): string => rtrim(strtr(base64_encode($s), '+/', '-_'), '=');
$p256 = $keys['P-256'];
$token = $build('hello', $p256, ['alg' => 'ECDH-ES', 'enc' => 'A128GCM']);
$cbc = $build('hello', $p256, ['alg' => 'ECDH-ES', 'enc' => 'A128CBC-HS256']);
$parts = explode('.', $token);
$cbcParts = explode('.', $cbc);
$withHeader = static function (array $header) use ($parts, $b64): string {
    return implode('.', [$b64(json_encode($header)), ...array_slice($parts, 1)]);
};
$header = json_decode(base64_decode(strtr($parts[0], '-_', '+/')), true);
$flip = static fn (string $part): string => $b64(substr_replace($d = base64_decode(strtr($part, '-_', '+/')), chr(ord($d[0]) ^ 1), 0, 1));
$otherKey = ECKey::createECKey('P-256', ['use' => 'enc'])->all();

$cases = [
    'valid' => [$token, [$p256]],
    'valid with other keys first' => [$token, [$otherKey, $keys['P-384'], $p256]],
    'wrong key' => [$token, [$otherKey]],
    'empty key set' => [$token, []],
    'tag changed' => [implode('.', [...array_slice($parts, 0, 4), $flip($parts[4])]), [$p256]],
    'cipher text changed' => [implode('.', [...array_slice($parts, 0, 3), $flip($parts[3]), $parts[4]]), [$p256]],
    'cbc tag changed' => [implode('.', [...array_slice($cbcParts, 0, 4), $flip($cbcParts[4])]), [$p256]],
    'cbc valid' => [$cbc, [$p256]],
    'short tag' => [implode('.', [...array_slice($parts, 0, 4), $b64('short')]), [$p256]],
    'iv size' => [implode('.', [$parts[0], $parts[1], $b64('0123456789'), $parts[3], $parts[4]]), [$p256]],
    'encrypted key set' => [implode('.', [$parts[0], $b64('key'), ...array_slice($parts, 2)]), [$p256]],
    'no enc' => [$withHeader(array_diff_key($header, ['enc' => 1])), [$p256]],
    'no alg' => [$withHeader(array_diff_key($header, ['alg' => 1])), [$p256]],
    'alg not string' => [$withHeader(['alg' => 1] + $header), [$p256]],
    'unknown alg' => [$withHeader(['alg' => 'RSA-OAEP'] + $header), [$p256]],
    'unknown enc' => [$withHeader(['enc' => 'A512GCM'] + $header), [$p256]],
    'enc empty' => [$withHeader(['enc' => ''] + $header), [$p256]],
    'no epk' => [$withHeader(array_diff_key($header, ['epk' => 1])), [$p256]],
    'ecdh-ss' => [$withHeader(['alg' => 'ECDH-SS'] + $header), [$p256]],
    'key for signatures' => [$token, [['use' => 'sig'] + $p256]],
    'key ops derive' => [$token, [array_diff_key($p256, ['use' => 1]) + ['key_ops' => ['deriveBits']]]],
    'key ops sign' => [$token, [array_diff_key($p256, ['use' => 1]) + ['key_ops' => ['sign']]]],
    'key alg other' => [$token, [['alg' => 'ECDH-SS'] + $p256]],
    'key alg same' => [$token, [['alg' => 'ECDH-ES'] + $p256]],
    'four parts' => [implode('.', array_slice($parts, 0, 4)), [$p256]],
    'six parts' => [$token.'.x', [$p256]],
    'header not json' => [implode('.', [$b64('nope'), ...array_slice($parts, 1)]), [$p256]],
    'header not base64url' => [implode('.', ['a+b', ...array_slice($parts, 1)]), [$p256]],
];
$decrypted = [];
foreach ($cases as $name => [$t, $k]) {
    $decrypted[] = ['name' => $name, 'token' => $t, 'keys' => $k] + $decrypt($t, $k);
}

$kdf = [];
foreach ([['', 'A128GCM', 128, '', ''], ['Z', 'A256CBC-HS512', 512, 'QWxpY2U', 'Qm9i'], [str_repeat("\x01", 66), 'A192GCM', 192, '', 'eA']] as [$z, $alg, $size, $apu, $apv]) {
    $kdf[] = ['z' => bin2hex($z), 'algorithm' => $alg, 'size' => $size, 'apu' => $apu, 'apv' => $apv, 'key' => bin2hex(ConcatKDF::generate($z, $alg, $size, $apu, $apv))];
}

echo json_encode([
    'version' => \Composer\InstalledVersions::getPrettyVersion('web-token/jwt-library'),
    'keys' => $keys,
    'tokens' => $tokens,
    'decrypt' => $decrypted,
    'concat_kdf' => $kdf,
], \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE), "\n";
