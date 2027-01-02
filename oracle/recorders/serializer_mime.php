<?php
// Records what symfony/serializer's MimeMessageNormalizer (the serializer of
// MimeMessageNormalizerTest::createMimeSerializer()) gives for a few
// messages and parts of the pinned symfony/mime, encoded as JSON, for
// crates/serializer/tests/normalizer/mime_message_normalizer_test.rs.
//
//   scripts/record.sh serializer-mime

require __DIR__.'/lib/upstream_install.php';

upstream_install('symfony/serializer');

// egulias/email-validator is not in upstream/: Address only asks it whether
// an address is valid, and the addresses here are, so a stand-in that says
// yes is enough (the normalized values do not depend on it).
spl_autoload_register(static function (string $class): void {
    if (str_starts_with($class, 'Egulias\\EmailValidator\\')) {
        $pos = strrpos($class, '\\');
        eval('namespace '.substr($class, 0, $pos).'; class '.substr($class, $pos + 1).' { public function isValid(...$a): bool { return true; } }');
    }
});

use Symfony\Component\Mime\Address;
use Symfony\Component\Mime\Email;
use Symfony\Component\Mime\Header\Headers;
use Symfony\Component\Mime\Header\UnstructuredHeader;
use Symfony\Component\Mime\Message;
use Symfony\Component\Mime\Part\DataPart;
use Symfony\Component\Mime\Part\File;
use Symfony\Component\Mime\Part\Multipart\AlternativePart;
use Symfony\Component\Mime\Part\Multipart\MixedPart;
use Symfony\Component\Mime\Part\Multipart\RelatedPart;
use Symfony\Component\Mime\Part\TextPart;
use Symfony\Component\Mime\RawMessage;
use Symfony\Component\PropertyInfo\Extractor\PhpStanExtractor;
use Symfony\Component\PropertyInfo\Extractor\ReflectionExtractor;
use Symfony\Component\PropertyInfo\PropertyInfoExtractor;
use Symfony\Component\Serializer\Encoder\JsonEncoder;
use Symfony\Component\Serializer\Normalizer\ArrayDenormalizer;
use Symfony\Component\Serializer\Normalizer\DateTimeNormalizer;
use Symfony\Component\Serializer\Normalizer\MimeMessageNormalizer;
use Symfony\Component\Serializer\Normalizer\ObjectNormalizer;
use Symfony\Component\Serializer\Normalizer\PropertyNormalizer;
use Symfony\Component\Serializer\Serializer;

$extractor = new PropertyInfoExtractor([], [new PhpStanExtractor(), new ReflectionExtractor()]);
$propertyNormalizer = new PropertyNormalizer(null, null, $extractor);
$serializer = new Serializer([
    new ArrayDenormalizer(),
    new DateTimeNormalizer(),
    new MimeMessageNormalizer($propertyNormalizer),
    new ObjectNormalizer(null, null, null, $extractor),
    $propertyNormalizer,
], [new JsonEncoder()]);

$text = new TextPart('Text content');
$text->getHeaders()->addHeader('foo', 'bar');

$data = (new DataPart('data', 'file.txt', 'text/plain'))->setContentId('cid@example.com');

$headers = new Headers();
$headers->addTextHeader('Subject', 'Hello');
$headers->addParameterizedHeader('Content-Disposition', 'attachment', ['filename' => 'a.txt']);
$headers->addMailboxListHeader('From', [new Address('a@example.com', 'A'), 'b@example.com']);
$headers->addMailboxHeader('Sender', new Address('s@example.com'));
$headers->addPathHeader('Return-Path', 'r@example.com');
$headers->addIdHeader('Message-ID', 'id@example.com');
$headers->setMaxLineLength(60);

$email = (new Email())->subject('Text subject')->text('Text content')->html('<b>Hi</b>', 'iso-8859-1')
    ->addPart(new DataPart('attached', 'a.txt'));

$dates = new Headers();
$dates->addDateHeader('Date', new DateTimeImmutable('2026-01-02 03:04:05 +02:00'));
$dates->addDateHeader('Expires', new DateTimeImmutable('2026-01-02 03:04:05 +02:00'));
$dates->add(new UnstructuredHeader('In-Reply-To', '<original@example.com>'));
$dates->addIdHeader('References', ['original@example.com', 'reply@example.com']);

$mixed = new MixedPart(
    new AlternativePart(new TextPart('Text'), new TextPart('<p>HTML</p>', 'utf-8', 'html')),
    new DataPart('a;b', 'report.csv', 'text/csv'),
);
$logo = (new DataPart('GIF89a', 'logo.gif', 'image/gif'))->setContentId('logo@example.com');
// without it RelatedPart adds a random one
$logo->getHeaders()->addIdHeader('Content-ID', 'logo@example.com');
$related = new RelatedPart(new TextPart('<img src="cid:logo@example.com">', 'utf-8', 'html'), $logo);

$cases = [
    'text_part' => $text,
    'data_part' => $data,
    'headers' => $headers,
    'raw_message' => new RawMessage('Raw content'),
    'raw_chunks' => new RawMessage(['a', 'b']),
    'message' => new Message(null, new TextPart('body')),
    'email' => $email,
    'dates' => $dates,
    'binary_part' => new DataPart("%PDF-1.7\n%\xE2\xE3\xCF\xD3", 'invoice.pdf', 'application/pdf'),
    'file_part' => new DataPart(new File('/tmp/source.php'), 'source.txt', 'text/plain'),
    'mixed_part' => $mixed,
    'related_part' => $related,
    'email_in_another_charset' => (new Email())->text("caf\xE9", 'iso-8859-1')->html("<p>caf\xE9</p>", 'iso-8859-1'),
];
$out = [];
foreach ($cases as $name => $value) {
    $out[$name] = $serializer->serialize($value, 'json');
}

echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_THROW_ON_ERROR), "\n";
