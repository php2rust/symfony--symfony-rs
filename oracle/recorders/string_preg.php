<?php
// The preg_*() functions as symfony/string calls them (scripts/record.sh
// string), for crates/string/tests/preg.rs: named groups, groups that take
// no part in the match, and patterns that match an empty string.

$patterns = [
    '/(?<a>a)|(?<b>b)/', '/(?<a>x)?(b)(?P<c>c*)/', "/(?'q'[ab])(.)?/", '/(?<w>\w*)/',
    '/x*/', '/a*?/', '/a|/', '/|a/', '/\b/', '/(?=b)|b/', '/(?<=a)/', '/()b?/', '/$/', '/^/m', '/x*/u', '/(?<c>é?)/u', '/|é/u',
];
$subjects = ['', 'ab', 'bcc xb', 'xx', 'aaa', "éa b\né"];
$out = [];
foreach ($patterns as $pattern) {
    foreach ($subjects as $subject) {
        if (!str_ends_with($pattern, 'u') && !mb_check_encoding($subject, 'ASCII')) {
            continue;
        }
        $case = ['pattern' => $pattern, 'subject' => $subject];
        foreach ([0, \PREG_PATTERN_ORDER, \PREG_SET_ORDER] as $order) {
            foreach ([0, \PREG_OFFSET_CAPTURE] as $capture) {
                foreach ([0, 1, -1] as $offset) {
                    if ($offset > strlen($subject)) {
                        continue;
                    }
                    $flags = $order | $capture;
                    $function = $order ? preg_match_all(...) : preg_match(...);
                    $found = $function($pattern, $subject, $matches, $flags | \PREG_UNMATCHED_AS_NULL, $offset);
                    $case['match'][] = ['flags' => $flags, 'offset' => $offset, 'matches' => false === $found ? preg_last_error_msg() : serialize($matches)];
                }
            }
        }
        foreach (['<$0>', '[$1|\2|${3}]', '[\\$1|\\\\\\2|\\$0]'] as $to) {
            $case['replace'][] = ['to' => $to, 'result' => preg_replace($pattern, $to, $subject)];
        }
        foreach ([0, \PREG_SPLIT_NO_EMPTY, \PREG_SPLIT_DELIM_CAPTURE, \PREG_SPLIT_NO_EMPTY | \PREG_SPLIT_DELIM_CAPTURE] as $flags) {
            foreach ([-1, 2, 3] as $limit) {
                $case['split'][] = ['flags' => $flags, 'limit' => $limit, 'pieces' => preg_split($pattern, $subject, $limit, $flags | \PREG_SPLIT_OFFSET_CAPTURE)];
            }
        }
        $out[] = $case;
    }
}
$lines = array_map(
    static fn (array $case) => json_encode($case, \JSON_THROW_ON_ERROR | \JSON_UNESCAPED_SLASHES | \JSON_UNESCAPED_UNICODE),
    $out,
);
echo "[\n", implode(",\n", $lines), "\n]\n";
