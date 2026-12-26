<?php
// What messenger's SigningSerializer writes and answers, for
// crates/messenger/tests/data/signing.json
// (scripts/record.sh messenger-signing):
//
// - encode: the encoded envelope of a signed message (`\stdClass`), for
//   encoded arrays an inner serializer gives (headers in any order,
//   integer keys, non-string values, a signature already there), keys
//   and algorithms; or what encode() throws;
// - decode: the envelope decode() gives for encoded arrays signed in
//   several ways, with an inner serializer that is not type-aware and
//   decodes every array to a `\stdClass` message.
//
// Arrays travel as the base64 of their serialize() output (they hold
// bytes that are not UTF-8); keys as base64 too; exceptions as
// {"class", "message"}.
//
// Only the official php:8.4.27-cli-bookworm image is needed: the classes
// are loaded from upstream/symfony/messenger.

// The recorded constructor calls are deprecated since 8.2; the texts of the
// deprecations are not part of the recording.
function trigger_deprecation(string $package, string $version, string $message, mixed ...$args): void
{
}

spl_autoload_register(static function (string $class): void {
    $prefix = 'Symfony\\Component\\Messenger\\';
    if (str_starts_with($class, $prefix)) {
        $file = __DIR__.'/../../upstream/symfony/messenger/'.str_replace('\\', '/', substr($class, strlen($prefix))).'.php';
        if (is_file($file)) {
            require $file;
        }
    }
});

use Symfony\Component\Messenger\Envelope;
use Symfony\Component\Messenger\Exception\MessageDecodingFailedException;
use Symfony\Component\Messenger\Transport\Serialization\SerializerInterface;
use Symfony\Component\Messenger\Transport\Serialization\SigningSerializer;

final class FixedSerializer implements SerializerInterface
{
    public function __construct(private array $encoded = [])
    {
    }

    public function decode(array $encodedEnvelope): Envelope
    {
        return new Envelope(new \stdClass());
    }

    public function encode(Envelope $envelope): array
    {
        return $this->encoded;
    }
}

function thrown(\Throwable $e): array
{
    return ['class' => $e::class, 'message' => $e->getMessage()];
}

$stamp = 'X-Message-Stamp-';
$arrays = [
    'body only' => ['body' => 'the-body'],
    'no body' => ['headers' => ['type' => 'App\\Message']],
    'integer body' => ['body' => 42],
    'headers in reverse order' => ['body' => 'b', 'headers' => [
        $stamp.'Z' => '[{"z":1}]',
        'x-death' => 'broker',
        $stamp.'A' => '[{"a":1}]',
        'type' => 'App\\Message',
        'Content-Type' => 'application/json',
    ]],
    'headers that only look like stamps' => ['body' => 'b', 'headers' => [
        'x-message-stamp-lower' => '1',
        'X-Message-Stamp' => '2',
        'Type' => 'App\\Message',
        'X-Message-Stamp-' => '3',
    ]],
    'integer keys and values of other types' => ['body' => "b\0\xE9", 'headers' => [
        0 => 'zero',
        $stamp.'Int' => 7,
        $stamp.'Array' => ['a' => [1, 2.5, true, null]],
        $stamp.'Null' => null,
        'type' => 'App\\Message',
    ]],
    'a signature already there' => ['body' => 'b', 'headers' => [
        'Sign-Algo' => 'md5',
        'type' => 'App\\Message',
        'Body-Sign' => 'old',
    ], 'other' => 'kept'],
];
$keys = ['secret-key', '', "\0\xFFbinary key that is longer than the block size of every hash function: ".str_repeat('k', 200)];
$algorithms = ['sha256', 'md5', 'sha1', 'sha224', 'sha384', 'sha512', 'sha512/224', 'sha512/256', 'SHA256', 'crc32b', 'nope'];

$encode = [];
foreach ($arrays as $name => $array) {
    foreach ($keys as $k => $key) {
        foreach ($algorithms as $algorithm) {
            if ($k > 0 && 'sha256' !== $algorithm) {
                continue;
            }
            $case = ['name' => $name, 'input' => base64_encode(serialize($array)), 'key' => base64_encode($key), 'algorithm' => $algorithm];
            try {
                $case['output'] = base64_encode(serialize((new SigningSerializer(new FixedSerializer($array), $key, [\stdClass::class], $algorithm))->encode(new Envelope(new \stdClass()))));
            } catch (\Throwable $e) {
                $case['thrown'] = thrown($e);
            }
            $encode[] = $case;
        }
    }
}

$sign = static fn (array $array, string $algorithm = 'sha256', string $key = 'secret-key') => (new SigningSerializer(new FixedSerializer($array), $key, [\stdClass::class], $algorithm))->encode(new Envelope(new \stdClass()));
$withHeader = static function (array $array, string $name, mixed $value): array {
    $array['headers'][$name] = $value;

    return $array;
};
$without = static function (array $array, string ...$names): array {
    foreach ($names as $name) {
        unset($array['headers'][$name]);
    }

    return $array;
};
$typed = ['body' => 'b', 'headers' => ['type' => 'App\\Message', $stamp.'A' => '[]']];
$signed = $sign($typed);
$bodyOnly = $withHeader($typed, 'Body-Sign', hash_hmac('sha256', 'b', 'secret-key'));
$decodeCases = [
    'valid signature' => $signed,
    'valid signature, headers reordered' => ['body' => 'b', 'headers' => array_reverse($signed['headers'], true)],
    'valid signature, other headers added' => $withHeader($signed, 'x-death', 'broker'),
    'valid signature, without its algorithm' => $without($signed, 'Sign-Algo'),
    'valid signature, another algorithm named' => $withHeader($signed, 'Sign-Algo', 'sha512'),
    'tampered type' => $withHeader($signed, 'type', 'App\\Other'),
    'grafted stamp' => $withHeader($signed, $stamp.'B', '[]'),
    'tampered body' => ['body' => 'c'] + $signed,
    'signature stripped of its marker' => $withHeader($signed, 'Body-Sign', substr($signed['headers']['Body-Sign'], 3)),
    'body-only signature' => $bodyOnly,
    'body-only signature, tampered type' => $withHeader($bodyOnly, 'type', 'App\\Other'),
    'body-only signature, uppercase' => $withHeader($typed, 'Body-Sign', strtoupper(hash_hmac('sha256', 'b', 'secret-key'))),
    'missing signature' => $typed,
    'missing signature, algorithm named' => $withHeader($typed, 'Sign-Algo', 'sha512'),
    'missing signature, algorithm not a string' => $withHeader($typed, 'Sign-Algo', 5),
    'signature not a string' => $withHeader($typed, 'Body-Sign', [$signed['headers']['Body-Sign']]),
    'invalid signature, other algorithm' => $withHeader($withHeader($typed, 'Body-Sign', 'v2:x'), 'Sign-Algo', 'md5'),
    'invalid signature, same algorithm' => $withHeader($withHeader($typed, 'Body-Sign', 'v2:x'), 'Sign-Algo', 'sha256'),
    'signed with another key' => $sign($typed, 'sha256', 'another-key'),
    'body not a string' => $withHeader(['body' => 5], 'Body-Sign', 'v2:x'),
    'headers not an array' => ['body' => 'b', 'headers' => 'Body-Sign'],
    'empty array' => [],
];
$decode = [];
foreach ($decodeCases as $name => $array) {
    $case = ['name' => $name, 'input' => base64_encode(serialize($array))];
    try {
        $envelope = (new SigningSerializer(new FixedSerializer(), 'secret-key', [\stdClass::class]))->decode($array);
        $message = $envelope->getMessage();
        $case['class'] = $message::class;
        if ($message instanceof MessageDecodingFailedException) {
            $case['message'] = $message->getMessage();
            $case['previous'] = $message->getPrevious() ? thrown($message->getPrevious()) : null;
            $case['encoded'] = base64_encode(serialize($message->encodedEnvelope));
        }
    } catch (\Throwable $e) {
        $case['thrown'] = thrown($e);
    }
    $decode[] = $case;
}

echo json_encode(['encode' => $encode, 'decode' => $decode], \JSON_PRETTY_PRINT | \JSON_UNESCAPED_SLASHES | \JSON_INVALID_UTF8_SUBSTITUTE | \JSON_THROW_ON_ERROR), "\n";
