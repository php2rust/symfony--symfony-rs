<?php
// A normalizer, an encoder and a name converter that an application writes, in the Serializer
// (scripts/record.sh serializer-objects).
// crates/serializer/tests/dependency_injection/own_components.rs makes the
// same objects.
//
//   php serializer_objects.php

require __DIR__.'/lib/upstream_install.php';

upstream_install('symfony/serializer');

use Symfony\Component\Serializer\Encoder\DecoderInterface;
use Symfony\Component\Serializer\Encoder\EncoderInterface;
use Symfony\Component\Serializer\Encoder\JsonDecode;
use Symfony\Component\Serializer\Encoder\JsonEncode;
use Symfony\Component\Serializer\Encoder\JsonEncoder;
use Symfony\Component\Serializer\Mapping\Factory\ClassMetadataFactory;
use Symfony\Component\Serializer\Mapping\Loader\AttributeLoader;
use Symfony\Component\Serializer\NameConverter\MetadataAwareNameConverter;
use Symfony\Component\Serializer\NameConverter\NameConverterInterface;
use Symfony\Component\Serializer\Normalizer\ArrayDenormalizer;
use Symfony\Component\Serializer\Normalizer\DenormalizerInterface;
use Symfony\Component\Serializer\Normalizer\NormalizerAwareInterface;
use Symfony\Component\Serializer\Normalizer\NormalizerAwareTrait;
use Symfony\Component\Serializer\Normalizer\NormalizerInterface;
use Symfony\Component\Serializer\Serializer;

final class Price
{
    public function __construct(public readonly mixed $amount)
    {
    }
}

final class PriceNormalizer implements NormalizerInterface, DenormalizerInterface, NormalizerAwareInterface
{
    use NormalizerAwareTrait;

    public function getSupportedTypes(?string $format): array
    {
        return [Price::class => true];
    }

    public function supportsNormalization(mixed $data, ?string $format = null, array $context = []): bool
    {
        return $data instanceof Price;
    }

    public function normalize(mixed $data, ?string $format = null, array $context = []): string
    {
        if (null === $data->amount) {
            throw new DomainException('A price without an amount', 3);
        }
        if ($data->amount instanceof Price) {
            return 'inner '.$this->normalizer->normalize($data->amount, $format, $context);
        }

        return $data->amount.' '.($context['currency'] ?? 'EUR').' '.$format;
    }

    public function supportsDenormalization(mixed $data, string $type, ?string $format = null, array $context = []): bool
    {
        return Price::class === $type;
    }

    public function denormalize(mixed $data, string $type, ?string $format = null, array $context = []): Price
    {
        return new Price((int) $data);
    }
}

final class LinesEncoder implements EncoderInterface, DecoderInterface
{
    public function encode(mixed $data, string $format, array $context = []): string
    {
        return implode("\n", $data);
    }

    public function supportsEncoding(string $format): bool
    {
        return 'lines' === $format;
    }

    public function decode(string $data, string $format, array $context = []): array
    {
        return explode("\n", $data);
    }

    public function supportsDecoding(string $format): bool
    {
        return 'lines' === $format;
    }
}

final class PrefixConverter implements NameConverterInterface
{
    public function normalize(string $propertyName, ?string $class = null, ?string $format = null, array $context = []): string
    {
        return implode(':', ['n', $propertyName, $class, $format, $context['prefix'] ?? '']);
    }

    public function denormalize(string $propertyName, ?string $class = null, ?string $format = null, array $context = []): string
    {
        return implode(':', ['d', $propertyName, $class, $format, $context['prefix'] ?? '']);
    }
}

$converter = new MetadataAwareNameConverter(new ClassMetadataFactory(new AttributeLoader()), new PrefixConverter());
$serializer = new Serializer([new PriceNormalizer(), new ArrayDenormalizer()], [new LinesEncoder()]);
$json = new JsonEncoder(
    new JsonEncode(['json_encode_options' => \JSON_HEX_TAG | \JSON_UNESCAPED_UNICODE]),
    new JsonDecode(['json_decode_recursion_depth' => 2]),
);
$prices = [new Price(5), new Price(new Price(7))];
$calls = [
    'serialize' => static fn () => $serializer->serialize($prices, 'lines'),
    'serialize_with_context' => static fn () => $serializer->serialize($prices, 'lines', ['currency' => 'JPY']),
    'normalize' => static fn () => $serializer->normalize($prices[0]),
    'normalize_throws' => static fn () => $serializer->normalize([new Price(null)]),
    'deserialize' => static fn () => array_map(static fn (Price $price) => $price->amount, $serializer->deserialize("3\n4", Price::class.'[]', 'lines')),
    'supports_normalization' => static fn () => $serializer->supportsNormalization($prices[0]),
    'supports_denormalization' => static fn () => $serializer->supportsDenormalization('3', Price::class),
    'supports_encoding' => static fn () => $serializer->supportsEncoding('lines'),
    'supports_decoding' => static fn () => $serializer->supportsDecoding('json'),
    'normalize_name' => static fn () => $converter->normalize('amount', null, 'json', ['prefix' => 'p']),
    'denormalize_name' => static fn () => $converter->denormalize('amount'),
    'json_encode' => static fn () => $json->encode(['<é>', '/'], 'json'),
    'json_encode_context' => static fn () => $json->encode(['<é>', '/'], 'json', ['json_encode_options' => \JSON_UNESCAPED_SLASHES]),
    'json_decode' => static fn () => $json->decode('[1, "a"]', 'json'),
    'json_decode_depth' => static fn () => $json->decode('[[[1]]]', 'json'),
    'unknown_format' => static fn () => $serializer->serialize($prices, 'json'),
];
$recorded = [];
foreach ($calls as $name => $call) {
    try {
        $recorded[$name] = ['gives' => $call()];
    } catch (Exception $e) {
        $recorded[$name] = ['throws' => $e::class, 'message' => $e->getMessage(), 'code' => $e->getCode()];
    }
}
echo json_encode($recorded, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
