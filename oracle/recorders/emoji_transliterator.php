<?php

// symfony/emoji's EmojiTransliterator on ext-intl (ICU 72.1): create()
// with good and bad ids, transliterate() on whole strings and on slices
// (UTF-16 offsets), and the intl errors (intl.use_exceptions 0 and 1).
// Output: crates/emoji/tests/data/oracle.json (scripts/record.sh emoji).
//
//   docker compose -f oracle/compose.yaml run --rm -T php oracle/recorders/emoji_transliterator.php

require '/work/upstream/symfony/emoji/EmojiTransliterator.php';

use Symfony\Component\Emoji\EmojiTransliterator;

ini_set('intl.use_exceptions', '0');

$hex = static fn (string $s): string => bin2hex($s);
$error = static fn (): array => ['code' => intl_get_error_code(), 'message' => intl_get_error_message()];

$out = ['versions' => ['php' => PHP_VERSION, 'icu' => INTL_ICU_VERSION], 'list_ids' => EmojiTransliterator::listIDs()];

// create(): the id it gets, or the IntlException.
$ids = ['en', 'EN', 'emoji-en', 'Emoji-FR', 'invalid', 'emoji-invalid', 'github', 'github-emoji', 'GitHub-Emoji', 'text', 'slack-emoji',
    'strip', '../en', 'emoji-../en', 'emoji-en_ca', 'emoji-zh_hant_hk', 'emoji-zh_hant', 'emoji-fr_xx', 'emoji-undefined_locale', '', 'emoji-', 'en ', 'emoji-a/b', 'emoji-en.php'];
foreach ($ids as $id) {
    foreach ([Transliterator::FORWARD, Transliterator::REVERSE] as $direction) {
        try {
            $tr = EmojiTransliterator::create($id, $direction);
            $out['create'][] = ['id' => $id, 'direction' => $direction, 'result' => $tr->id];
        } catch (IntlException $e) {
            $out['create'][] = ['id' => $id, 'direction' => $direction, 'exception' => $e->getMessage(), 'code' => $e->getCode()];
        }
    }
}

// transliterate() of whole strings.
$strings = [
    'un 😺, 🐈‍⬛, et a 🦁 vont au 🏞️', 'a 😺, 🐈‍⬛, and a 🦁 go to 🏞️... 😍 🎉 💛', '↔ - ↔️', '🤼', ':a:', ':tada: :+1: :smile:', 'plain ascii',
    '©®™ 🅰️ 🅰', '😀', '', ':tada', 'a:tada:b', "Not \xE9 UTF-8", "\xF0\x9F\x98", "😀\xFF",
    "\u{2764}\u{FE0F}\u{2764}\u{FE0F} \u{1F3F3}\u{FE0F}\u{200D}\u{1F308} \u{1F937}\u{200D}\u{2640}\u{FE0F}", "\u{A9}\u{FE0F} 1\u{FE0F} 1\u{FE0F}\u{20E3}\u{FE0F}",
    "\u{1F44D}".str_repeat("\u{1F3FD}\u{FE0F}", 12), "\u{2764}".str_repeat("\u{FE0F}", 21)."x", "\u{FE0F}\u{200D}\u{FE0F}\u{2764}\u{200D}\u{FE0F}\u{2764}\u{FE0F}\u{200D}",
];
$trIds = ['emoji-en', 'emoji-fr', 'emoji-github', 'emoji-gitlab', 'emoji-slack', 'emoji-text', 'emoji-strip', 'github-emoji', 'gitlab-emoji', 'slack-emoji', 'text-emoji', 'emoji-en_ca'];
foreach ($trIds as $id) {
    $tr = EmojiTransliterator::create($id);
    foreach ($strings as $s) {
        $r = $tr->transliterate($s);
        $out['whole'][] = ['id' => $id, 'input' => $hex($s), 'result' => false === $r ? false : $hex($r)] + (false === $r ? $error() : []);
    }
}

// transliterate() of slices. ICU 72 never returns when an offset falls
// inside a surrogate pair (the `[:any:]*` rule of EmojiTransliterator
// loops), so those cases run in a child PHP with a timeout and are
// recorded as "hangs" when it times out.
$splits = static function (string $s): array {
    $splits = [];
    if (!preg_match('//u', $s)) {
        return $splits;
    }
    $unit = 0;
    foreach (preg_split('//u', $s, -1, PREG_SPLIT_NO_EMPTY) as $char) {
        if (\strlen($char) === 4) {
            $splits[] = $unit + 1;
            $unit += 2;
        } else {
            ++$unit;
        }
    }

    return $splits;
};
$child = static function (string $s, int $start, int $end): array {
    $code = 'require "/work/upstream/symfony/emoji/EmojiTransliterator.php"; ini_set("intl.use_exceptions", "0");'
        .' try { $r = @Symfony\Component\Emoji\EmojiTransliterator::create("emoji-en")->transliterate(hex2bin($argv[1]), (int) $argv[2], (int) $argv[3]); } catch (ValueError $e) { echo json_encode(["value_error" => $e->getMessage()]); exit; }'
        .' echo json_encode(false === $r ? ["result" => false, "code" => intl_get_error_code(), "message" => intl_get_error_message()] : ["result" => bin2hex($r)]);';
    $p = proc_open(['timeout', '5', PHP_BINARY, '-r', $code, '--', bin2hex($s), (string) $start, (string) $end], [1 => ['pipe', 'w'], 2 => ['pipe', 'w']], $pipes);
    $json = stream_get_contents($pipes[1]);
    fclose($pipes[1]);
    fclose($pipes[2]);
    $status = proc_close($p);

    return 124 === $status ? ['hangs' => true] : json_decode($json, true, flags: JSON_THROW_ON_ERROR);
};
$tr = EmojiTransliterator::create('emoji-en');
foreach (['😀😀', 'Abc', 'a😀b😀c', '', "Not \xE9 UTF-8", '🐈‍⬛x🦁'] as $s) {
    $split = $splits($s);
    for ($start = -1; $start <= 6; ++$start) {
        for ($end = -2; $end <= 7; ++$end) {
            $case = ['input' => $hex($s), 'start' => $start, 'end' => $end];
            if ($start < 0 || $end < -1 || (-1 !== $end && $start > $end)) {
                try {
                    $r = @$tr->transliterate($s, $start, $end);
                    $out['slice'][] = $case + ['result' => false === $r ? false : $hex($r)] + (false === $r ? $error() : []);
                } catch (ValueError $e) {
                    $out['slice'][] = $case + ['value_error' => $e->getMessage()];
                }
                continue;
            }
            if (\in_array($start, $split, true) || \in_array($end, $split, true)) {
                $out['slice'][] = $case + $child($s, $start, $end);
                continue;
            }
            $r = @$tr->transliterate($s, $start, $end);
            $out['slice'][] = $case + ['result' => false === $r ? false : $hex($r)] + (false === $r ? $error() : []);
        }
    }
}

// The IntlException of transliterate() with intl.use_exceptions on.
ini_set('intl.use_exceptions', '1');
foreach ([["Not \xE9 UTF-8", 0, -1], ['😀😀', 1, -1], ['Abc', 1, 5], ['Abc', 2, 1], ['Abc', -1, -1], ['Abc', 0, -2]] as [$s, $start, $end]) {
    try {
        $r = $tr->transliterate($s, $start, $end);
        $out['exceptions'][] = ['input' => $hex($s), 'start' => $start, 'end' => $end, 'result' => $hex($r)];
    } catch (ValueError $e) {
        $out['exceptions'][] = ['input' => $hex($s), 'start' => $start, 'end' => $end, 'value_error' => $e->getMessage()];
    } catch (IntlException $e) {
        $out['exceptions'][] = ['input' => $hex($s), 'start' => $start, 'end' => $end, 'exception' => $e->getMessage(), 'code' => $e->getCode()];
    }
}
ini_set('intl.use_exceptions', '0');

// getErrorCode()/getErrorMessage() before and after a slice call.
$tr = EmojiTransliterator::create('emoji-en');
$out['error_state'][] = ['when' => 'new', 'code' => $tr->getErrorCode(), 'message' => $tr->getErrorMessage()];
$tr->transliterate('Abc', 1, 5);
$out['error_state'][] = ['when' => 'after bad offsets', 'code' => $tr->getErrorCode(), 'message' => $tr->getErrorMessage()];
$tr->transliterate('Abc', 1, 2);
$out['error_state'][] = ['when' => 'after good slice', 'code' => $tr->getErrorCode(), 'message' => $tr->getErrorMessage()];
$tr->transliterate("Not \xE9 UTF-8");
$out['error_state'][] = ['when' => 'after not UTF-8', 'code' => $tr->getErrorCode(), 'message' => $tr->getErrorMessage()];
$tr->transliterate('😀😀', 1, -1);
$out['error_state'][] = ['when' => 'after lone surrogate', 'code' => $tr->getErrorCode(), 'message' => $tr->getErrorMessage()];
$tr->transliterate('😀');
$out['error_state'][] = ['when' => 'after whole string', 'code' => $tr->getErrorCode(), 'message' => $tr->getErrorMessage()];
$tr = EmojiTransliterator::create('emoji-en');
$tr->transliterate("Not \xE9 UTF-8");
$out['error_state'][] = ['when' => 'new, after not UTF-8', 'code' => $tr->getErrorCode(), 'message' => $tr->getErrorMessage()];

echo json_encode($out, JSON_PRETTY_PRINT | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES | JSON_THROW_ON_ERROR), "\n";
