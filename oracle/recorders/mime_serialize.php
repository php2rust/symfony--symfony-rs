<?php

// Records PHP's serialize() of symfony/mime parts and messages (their
// __serialize() and the native serialization of Headers, the header
// classes, Address, File and DateTimeImmutable) for
// crates/mime/tests/php/serialize_test.rs. Each case: its name, its class,
// serialize()'s output, and serialize() of the unserialized object
// ("reread"), both in base64. Nothing random is rendered: no boundary or
// content id is generated before serialize().
//
// Loads upstream/symfony/mime, upstream/doctrine/lexer and
// egulias/email-validator (Address checks addresses with it) from
// $EGULIAS_DIR, by default the symfony/demo copy the oracle mounts
// (/demo/vendor/egulias/email-validator; recorded with 4.0.5).
// Run by scripts/record.sh mime-serialize.

ini_set('display_errors', 'stderr');
error_reporting(\E_ALL);

$egulias = getenv('EGULIAS_DIR') ?: '/demo/vendor/egulias/email-validator';
spl_autoload_register(static function (string $class) use ($egulias): void {
    foreach ([
        'Symfony\\Component\\Mime\\' => __DIR__.'/../../upstream/symfony/mime/',
        'Doctrine\\Common\\Lexer\\' => __DIR__.'/../../upstream/doctrine/lexer/src/',
        'Egulias\\EmailValidator\\' => $egulias.'/src/',
    ] as $prefix => $dir) {
        if (str_starts_with($class, $prefix)) {
            $file = $dir.str_replace('\\', '/', substr($class, strlen($prefix))).'.php';
            if (is_file($file)) {
                require $file;
            }

            return;
        }
    }
});

use Symfony\Component\Mime\Address;
use Symfony\Component\Mime\DraftEmail;
use Symfony\Component\Mime\Email;
use Symfony\Component\Mime\Header\Headers;
use Symfony\Component\Mime\Message;
use Symfony\Component\Mime\Part\DataPart;
use Symfony\Component\Mime\Part\File;
use Symfony\Component\Mime\Part\MessagePart;
use Symfony\Component\Mime\Part\Multipart\AlternativePart;
use Symfony\Component\Mime\Part\Multipart\DigestPart;
use Symfony\Component\Mime\Part\Multipart\FormDataPart;
use Symfony\Component\Mime\Part\Multipart\MixedPart;
use Symfony\Component\Mime\Part\Multipart\RelatedPart;
use Symfony\Component\Mime\Part\SMimePart;
use Symfony\Component\Mime\Part\TextPart;
use Symfony\Component\Mime\RawMessage;

$date = new DateTimeImmutable('2026-12-14 10:20:30.123456', new DateTimeZone('Europe/Paris'));

$cases = [];

$p = new TextPart('content');
$p->getHeaders()->addTextHeader('X-Foo', 'bar');
$cases['text_part'] = $p;

$p = new TextPart("caf\xe9", 'iso-8859-1', 'html', '8bit');
$p->setDisposition('inline');
$p->setName('page.html');
$cases['text_part_html'] = $p;

$r = fopen('php://memory', 'r+');
fwrite($r, "streamed\r\nbody");
rewind($r);
$cases['text_part_stream'] = new TextPart($r);

$cases['text_part_file'] = new TextPart(new File('attachments/notes.txt'));

$p = new DataPart('Some Text file', 'test.txt', 'text/plain');
$cases['data_part'] = $p;

$p = (new DataPart('<svg/>', 'logo.svg', 'image/svg+xml'))->setContentId('logo@example.com')->asInline();
$cases['data_part_inline'] = $p;

$cases['data_part_file'] = new DataPart(new File('attachments/report.pdf'));
$cases['data_part_file_named'] = new DataPart(new File('attachments/report.pdf', 'Q4.pdf'), 'Rapport.pdf');

$m = new Message((new Headers())->addMailboxListHeader('From', ['fabien@symfony.com'])->addTextHeader('Subject', 'Hello'), new TextPart('inner'));
$cases['message_part'] = new MessagePart($m);

$cases['mixed'] = new MixedPart(new TextPart('text'), new DataPart('data', 'data.bin'));
$cases['alternative'] = new AlternativePart(new TextPart('text'), new TextPart('<b>html</b>', 'utf-8', 'html'));
$cases['digest'] = new DigestPart(new MessagePart(new RawMessage('raw one')), new MessagePart(new RawMessage('raw two')));

$image = new DataPart('GIF89a', 'image.gif', 'image/gif');
$image->getHeaders()->addIdHeader('Content-ID', 'image@example.com');
$cases['related'] = new RelatedPart(new TextPart('<img src="cid:image@example.com">', 'utf-8', 'html'), $image);

$cases['form_data'] = new FormDataPart([
    'name' => 'Fabien',
    'file' => new DataPart('file content', 'upload.txt', 'text/plain'),
    'tags' => ['a', 'b'],
    'nested' => ['x' => ['y' => 'z']],
    '7' => 'numeric key',
]);

$cases['smime'] = new SMimePart('signed body', 'application', 'pkcs7-mime', ['smime-type' => 'enveloped-data', 'name' => 'smime.p7m']);

$cases['raw_message'] = new RawMessage("Subject: raw\r\n\r\nbody");

$h = new Headers();
$h->addDateHeader('Date', $date);
$h->addMailboxListHeader('From', [new Address('fabien@symfony.com', 'Fabien'), 'helene@symfony.com']);
$h->addMailboxHeader('Sender', new Address('sender@symfony.com', 'Sender Name'));
$h->addPathHeader('Return-Path', 'bounces@symfony.com');
$h->addIdHeader('Message-ID', 'id@symfony.com');
$h->addIdHeader('References', ['a@symfony.com', 'b@symfony.com']);
$h->addParameterizedHeader('X-Params', 'value', ['a' => 'b', 'c' => null, '5' => 'five']);
$h->addTextHeader('X-Text', 'text');
$h->addTextHeader('X-Text', 'again');
$h->setMaxLineLength(100);
$cases['message'] = new Message($h, new TextPart('message body'));
$cases['message_without_body'] = new Message((new Headers())->addMailboxListHeader('To', ['you@example.com']));

$e = (new Email())
    ->from(new Address('fabien@symfony.com', 'Fabien'))
    ->to('you@example.com')
    ->cc('cc@example.com')
    ->bcc('bcc@example.com')
    ->replyTo('reply@example.com')
    ->subject('Subject')
    ->date($date)
    ->priority(Email::PRIORITY_HIGH)
    ->text('Text content')
    ->html('<p>HTML content</p>', 'iso-8859-1')
    ->attach('attachment', 'a.txt', 'text/plain')
    ->attachFromPath('attachments/report.pdf', 'report.pdf')
    ->embed('<svg/>', 'logo.svg', 'image/svg+xml');
$cases['email'] = $e;

$r = fopen('php://memory', 'r+');
fwrite($r, 'streamed text');
rewind($r);
$cases['email_stream'] = (new Email())->to('you@example.com')->text($r);
$cases['email_empty'] = new Email();

$cases['email_with_body'] = (new Email())->from('fabien@symfony.com')->setBody(new TextPart('set body'));

$cases['draft_email'] = (new DraftEmail())->to('you@example.com')->text('draft');

$out = [];
foreach ($cases as $name => $value) {
    $serialized = serialize($value);
    $read = unserialize($serialized);
    $out[] = [
        'name' => $name,
        'class' => $value::class,
        'serialized' => base64_encode($serialized),
        'reread' => base64_encode(serialize($read)),
    ];
}

echo json_encode(['php' => PHP_VERSION, 'cases' => $out], JSON_PRETTY_PRINT | JSON_UNESCAPED_SLASHES), "\n";
