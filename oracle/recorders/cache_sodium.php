<?php
// Sealed boxes that PHP's sodium extension writes, for
// crates/cache/tests/data/sodium.json (scripts/record.sh cache-sodium):
// key pairs from sodium_crypto_box_keypair(), and sodium_crypto_box_seal()
// of serialize()d values for the first pair, as SodiumMarshaller::marshall()
// gives them over a DefaultMarshaller. Strings are hex.

$pairs = [sodium_crypto_box_keypair(), sodium_crypto_box_keypair()];
$public = sodium_crypto_box_publickey($pairs[0]);
$out = ['php' => PHP_VERSION, 'sodium' => SODIUM_LIBRARY_VERSION, 'key_pairs' => array_map('bin2hex', $pairs), 'sealed' => []];
foreach (['123', ['a' => 1, 'b' => [true, null]], '', str_repeat('x', 1000)] as $value) {
    $serialized = serialize($value);
    $sealed = sodium_crypto_box_seal($serialized, $public);
    if (sodium_crypto_box_seal_open($sealed, $pairs[0]) !== $serialized) {
        throw new LogicException('seal_open does not give the value back');
    }
    $out['sealed'][] = ['serialized' => bin2hex($serialized), 'sealed' => bin2hex($sealed)];
}
echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES), "\n";
