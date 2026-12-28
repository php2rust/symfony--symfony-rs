//! Upstream: symfony/tui Tests/StateDiff.php
//!
//! Compares TUI output states and generates visual diffs. Outputs are PHP
//! strings: bytes, split into lines on `\n`. Upstream's arrays become the
//! structs below, with the array keys as field names.

use php2rs_rustfony_tui::ansi::ScreenBufferHtmlRenderer;
use php2rs_rustfony_tui::terminal::ScreenBuffer;

/// A line's `type`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DiffType {
    Unchanged,
    Added,
    Removed,
    Changed,
}

impl DiffType {
    /// The type's name in upstream's arrays.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Unchanged => "unchanged",
            Self::Added => "added",
            Self::Removed => "removed",
            Self::Changed => "changed",
        }
    }
}

/// `array{type: string, line_num: int|null, content: string, new_content?: string}`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiffLine {
    pub r#type: DiffType,
    pub line_num: Option<usize>,
    pub content: Vec<u8>,
    pub new_content: Option<Vec<u8>>,
}

/// `array{added: int, removed: int, changed: int, unchanged: int}`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub added: usize,
    pub removed: usize,
    pub changed: usize,
    pub unchanged: usize,
}

/// What `compare()` returns.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Comparison {
    pub identical: bool,
    pub summary: String,
    pub diff_lines: Vec<DiffLine>,
    pub diff_text: Vec<u8>,
    pub stats: Stats,
}

/// `array{action: string, input: string, output_raw?: string}`.
#[derive(Clone, Debug, Default)]
pub struct Step {
    pub action: Vec<u8>,
    pub input: Vec<u8>,
    /// Base64-encoded output.
    pub output_raw: Option<Vec<u8>>,
}

/// A failure of `generateHtmlReport()`'s `$failures`.
#[derive(Clone, Debug, Default)]
pub struct Failure {
    pub expected: Vec<u8>,
    pub expected_raw: Option<Vec<u8>>,
    pub actual: Vec<u8>,
    pub actual_raw: Option<Vec<u8>>,
    pub step: Vec<u8>,
    pub example: Option<Vec<u8>>,
    pub all_steps: Option<Vec<Step>>,
}

/// A success of `generateHtmlReport()`'s `$successes`.
#[derive(Clone, Debug, Default)]
pub struct Success {
    pub example: Vec<u8>,
    pub all_steps: Vec<Step>,
    #[expect(
        dead_code,
        reason = "part of upstream's array shape; generateHtmlReport() counts the steps itself"
    )]
    pub step_count: usize,
}

/// `StateDiff`.
pub struct StateDiff;

impl StateDiff {
    /// Compare two outputs and return diff information.
    pub fn compare(expected: &[u8], actual: &[u8]) -> Comparison {
        if expected == actual {
            return Comparison {
                identical: true,
                summary: "Outputs are identical".to_owned(),
                diff_lines: Vec::new(),
                diff_text: Vec::new(),
                stats: Stats::default(),
            };
        }

        let expected_lines = explode(expected);
        let actual_lines = explode(actual);

        let diff = Self::compute_diff(&expected_lines, &actual_lines);
        let stats = Self::compute_stats(&diff);

        Comparison {
            identical: false,
            summary: format!(
                "{} added, {} removed, {} changed, {} unchanged",
                stats.added, stats.removed, stats.changed, stats.unchanged
            ),
            diff_text: Self::format_unified_diff(&diff, &expected_lines, &actual_lines),
            diff_lines: diff,
            stats,
        }
    }

    /// Generate a side-by-side comparison (upstream's `$width` defaults to 80).
    ///
    /// Returns the terminal-formatted side-by-side view.
    pub fn side_by_side(expected: &[u8], actual: &[u8], width: i64) -> Vec<u8> {
        let expected_lines = explode(expected);
        let actual_lines = explode(actual);
        let max_lines = expected_lines.len().max(actual_lines.len());
        let col_width = usize::try_from((width - 3) / 2).unwrap_or(0);

        let rule = || {
            let mut line = "─".repeat(col_width).into_bytes();
            line.extend_from_slice(" │ ".as_bytes());
            line.extend_from_slice("─".repeat(col_width).as_bytes());
            line
        };

        let mut output: Vec<Vec<u8>> = Vec::new();
        output.push(rule());
        let mut header = str_pad(b"Expected", col_width);
        header.extend_from_slice(" │ ".as_bytes());
        header.extend_from_slice(&str_pad(b"Actual", col_width));
        output.push(header);
        output.push(rule());

        for i in 0..max_lines {
            let left = expected_lines.get(i).copied().unwrap_or_default();
            let right = actual_lines.get(i).copied().unwrap_or_default();

            let marker = if left == right { "│" } else { "≠" };

            let mut line = str_pad(mb_substr(left, col_width), col_width);
            line.push(b' ');
            line.extend_from_slice(marker.as_bytes());
            line.push(b' ');
            line.extend_from_slice(&str_pad(mb_substr(right, col_width), col_width));
            output.push(line);
        }

        output.push(rule());

        output.join(&b'\n')
    }

    /// Generate HTML diff report.
    pub fn generate_html_report(
        failures: &[(&str, Failure)],
        successes: &[(&str, Success)],
        total_steps: usize,
        passed_steps: usize,
        title: &str,
    ) -> Vec<u8> {
        let failure_count = failures.len();
        let success_count = successes.len();
        let has_failures = failure_count > 0;

        let title_color = if has_failures { "#d32f2f" } else { "#2e7d32" };
        let title_icon = if has_failures { "🔴" } else { "✅" };
        let summary_bg = if has_failures { "#ffebee" } else { "#e8f5e9" };

        let mut head = HEAD.to_owned();
        for (search, replace) in [
            ("%TITLE%", title),
            ("%TITLE_COLOR%", title_color),
            ("%TITLE_ICON%", title_icon),
            ("%SUMMARY_BG%", summary_bg),
            ("%PASSED_STEPS%", &passed_steps.to_string()),
            ("%TOTAL_STEPS%", &total_steps.to_string()),
            ("%SUCCESS_COUNT%", &success_count.to_string()),
            ("%FAILURE_COUNT%", &failure_count.to_string()),
        ] {
            head = head.replace(search, replace);
        }
        let mut html = head.into_bytes();

        // Failed examples section
        if !failures.is_empty() {
            html.extend_from_slice(
                format!(
                    "<h2 class=\"section-title\">❌ Failed Examples ({})</h2>",
                    failures.len()
                )
                .as_bytes(),
            );

            for (failure_index, (name, data)) in failures.iter().enumerate() {
                failure_html(&mut html, failure_index, name, data);
            }
        } // end failures section

        // Passed examples section
        if !successes.is_empty() {
            html.extend_from_slice(
                format!(
                    "<h2 class=\"section-title\">✅ Passed Examples ({})</h2>",
                    successes.len()
                )
                .as_bytes(),
            );

            for (success_index, (_, data)) in successes.iter().enumerate() {
                success_html(&mut html, success_index, data);
            }
        }

        // Add JavaScript for tab switching
        html.extend_from_slice(SCRIPT.as_bytes());

        html
    }

    /// Compute line-by-line diff using longest common subsequence.
    fn compute_diff(expected: &[&[u8]], actual: &[&[u8]]) -> Vec<DiffLine> {
        let m = expected.len();
        let n = actual.len();

        // Build LCS table
        let mut lcs = vec![vec![0_usize; n + 1]; m + 1];

        for i in 1..=m {
            for j in 1..=n {
                lcs[i][j] = if expected[i - 1] == actual[j - 1] {
                    lcs[i - 1][j - 1] + 1
                } else {
                    lcs[i - 1][j].max(lcs[i][j - 1])
                };
            }
        }

        // Backtrack to build diff
        let mut diff = Vec::new();
        let mut i = m;
        let mut j = n;

        while i > 0 || j > 0 {
            if i > 0 && j > 0 && expected[i - 1] == actual[j - 1] {
                diff.push(line(DiffType::Unchanged, i, expected[i - 1]));
                i -= 1;
                j -= 1;
            } else if j > 0 && (0 == i || lcs[i][j - 1] >= lcs[i - 1][j]) {
                diff.push(line(DiffType::Added, j, actual[j - 1]));
                j -= 1;
            } else {
                diff.push(line(DiffType::Removed, i, expected[i - 1]));
                i -= 1;
            }
        }
        // Built backwards: upstream unshifts each line
        diff.reverse();

        // Detect "changed" lines (adjacent removed + added)
        let mut result = Vec::new();
        let mut lines = diff.into_iter().peekable();

        while let Some(current) = lines.next() {
            // Check for removed followed by added (marks as changed)
            if DiffType::Removed == current.r#type
                && let Some(added) = lines.next_if(|next| DiffType::Added == next.r#type)
            {
                result.push(DiffLine {
                    r#type: DiffType::Changed,
                    line_num: current.line_num,
                    content: current.content,
                    new_content: Some(added.content),
                });
            } else {
                result.push(current);
            }
        }

        result
    }

    /// Compute statistics from diff.
    fn compute_stats(diff: &[DiffLine]) -> Stats {
        let mut stats = Stats::default();

        for line in diff {
            match line.r#type {
                DiffType::Added => stats.added += 1,
                DiffType::Removed => stats.removed += 1,
                DiffType::Changed => stats.changed += 1,
                DiffType::Unchanged => stats.unchanged += 1,
            }
        }

        stats
    }

    /// Format diff as unified diff text.
    fn format_unified_diff(diff: &[DiffLine], expected: &[&[u8]], actual: &[&[u8]]) -> Vec<u8> {
        let mut lines: Vec<Vec<u8>> = vec![
            b"--- expected".to_vec(),
            b"+++ actual".to_vec(),
            format!("@@ -{},{} +{},{} @@", 1, expected.len(), 1, actual.len()).into_bytes(),
        ];

        for entry in diff {
            let prefixed = |prefix: u8, content: &[u8]| [&[prefix], content].concat();
            match entry.r#type {
                DiffType::Unchanged => lines.push(prefixed(b' ', &entry.content)),
                DiffType::Removed => lines.push(prefixed(b'-', &entry.content)),
                DiffType::Added => lines.push(prefixed(b'+', &entry.content)),
                DiffType::Changed => {
                    lines.push(prefixed(b'-', &entry.content));
                    if let Some(new_content) = &entry.new_content {
                        lines.push(prefixed(b'+', new_content));
                    }
                }
            }
        }

        lines.join(&b'\n')
    }

    /// Render terminal output to HTML with colors preserved.
    fn render_to_html(output: &[u8]) -> Vec<u8> {
        let width = 80;
        // Calculate height based on content - count newlines and add buffer
        // Terminal output may use cursor positioning, so we need enough height
        let line_count = crate::support::count(output, b"\n") + 1;
        let height = 24.max(
            i64::try_from(line_count)
                .unwrap_or(i64::MAX)
                .saturating_add(5),
        ); // At least 24 lines, plus buffer for cursor movements

        let mut screen = ScreenBuffer::new(width, height);
        screen.write(output);

        ScreenBufferHtmlRenderer::new(None, None).convert(&screen)
    }
}

/// One failed example of the report.
fn failure_html(html: &mut Vec<u8>, failure_index: usize, name: &str, data: &Failure) {
    let diff = StateDiff::compare(&data.expected, &data.actual);
    let tab_id_prefix = format!("failure{failure_index}");

    html.extend_from_slice(b"<div class=\"example failed\">");
    html.extend_from_slice(b"<h3><span class=\"badge failed\">FAILED</span> ");
    html.extend_from_slice(&htmlspecialchars(
        data.example.as_deref().unwrap_or(name.as_bytes()),
    ));
    html.extend_from_slice(b".php</h3>");

    // Show all steps as tabs
    if let Some(all_steps) = data.all_steps.as_ref().filter(|steps| !steps.is_empty()) {
        html.extend_from_slice(b"<div class=\"steps-tabs\">");
        html.extend_from_slice(b"<h3>Steps to reproduce:</h3>");

        // Tab bar
        let step_count = all_steps.len();
        tab_bar(html, &tab_id_prefix, all_steps, Some(step_count - 1));

        // Tab contents
        for (index, step) in all_steps.iter().enumerate() {
            let is_failed_step = index == step_count - 1;
            tab_content_start(html, &tab_id_prefix, index);

            if is_failed_step {
                // For failed step, show expected vs actual side by side with colors
                html.extend_from_slice(b"<div class=\"comparison\">");

                html.extend_from_slice(b"<div class=\"comparison-panel\">");
                html.extend_from_slice(
                    "<h4 class=\"output-label expected\">✓ Expected output:</h4>".as_bytes(),
                );
                html.extend_from_slice(b"<div class=\"terminal-output\">");
                html.extend_from_slice(&StateDiff::render_to_html(
                    data.expected_raw.as_deref().unwrap_or(&data.expected),
                ));
                html.extend_from_slice(b"</div>");
                html.extend_from_slice(b"</div>");

                html.extend_from_slice(b"<div class=\"comparison-panel\">");
                html.extend_from_slice(
                    "<h4 class=\"output-label actual\">✗ Actual output:</h4>".as_bytes(),
                );
                html.extend_from_slice(b"<div class=\"terminal-output\">");
                html.extend_from_slice(&StateDiff::render_to_html(
                    data.actual_raw.as_deref().unwrap_or(&data.actual),
                ));
                html.extend_from_slice(b"</div>");
                html.extend_from_slice(b"</div>");

                html.extend_from_slice(b"</div>");

                // Show diff below
                html.extend_from_slice(b"<div class=\"diff-section\">");
                html.extend_from_slice(format!("<h4>Diff ({}):</h4>", diff.summary).as_bytes());
                diff_html(html, &diff);
                html.extend_from_slice(b"</div>");
            } else {
                // For passing steps, show expected output rendered through terminal emulator with colors
                step_output_html(html, step, "Expected output after this step:");
            }

            html.extend_from_slice(b"</div>"); // tab-content
        }

        html.extend_from_slice(b"</div>"); // steps-tabs
    } else {
        // Fallback for old format without all_steps
        html.extend_from_slice(b"<p><strong>Step:</strong> ");
        html.extend_from_slice(&htmlspecialchars(&data.step));
        html.extend_from_slice(b"</p>");
        html.extend_from_slice(format!("<div class=\"stats\">{}</div>", diff.summary).as_bytes());
        diff_html(html, &diff);
    }

    html.extend_from_slice(b"</div>"); // example failed
}

/// One passed example of the report.
fn success_html(html: &mut Vec<u8>, success_index: usize, data: &Success) {
    let tab_id_prefix = format!("success{success_index}");
    let steps = &data.all_steps;

    html.extend_from_slice(b"<div class=\"example passed\">");
    html.extend_from_slice(b"<h3><span class=\"badge passed\">PASSED</span> ");
    html.extend_from_slice(&htmlspecialchars(&data.example));
    html.extend_from_slice(
        format!(
            ".php <small style=\"color: #666; font-weight: normal;\">({} steps)</small></h3>",
            steps.len()
        )
        .as_bytes(),
    );

    // Show all steps as tabs
    html.extend_from_slice(b"<div class=\"steps-tabs\">");
    html.extend_from_slice(b"<h4>Steps:</h4>");

    // Tab bar
    tab_bar(html, &tab_id_prefix, steps, None);

    // Tab contents
    for (index, step) in steps.iter().enumerate() {
        tab_content_start(html, &tab_id_prefix, index);
        step_output_html(html, step, "Output after this step:");
        html.extend_from_slice(b"</div>"); // tab-content
    }

    html.extend_from_slice(b"</div>"); // steps-tabs
    html.extend_from_slice(b"</div>"); // example passed
}

/// The tab bar of an example's steps; `failed_step` gets the failed tab.
fn tab_bar(html: &mut Vec<u8>, tab_id_prefix: &str, steps: &[Step], failed_step: Option<usize>) {
    html.extend_from_slice(b"<div class=\"tab-bar\">");
    for (index, step) in steps.iter().enumerate() {
        let tab_class = format!(
            "tab-btn{}{}",
            if Some(index) == failed_step {
                " tab-failed"
            } else {
                ""
            },
            if 0 == index { " active" } else { "" }
        );
        let tab_id = format!("{tab_id_prefix}_step{index}");

        html.extend_from_slice(
            format!(
                "<button class=\"{tab_class}\" onclick=\"showTab('{tab_id_prefix}', {index})\" id=\"{tab_id}_btn\">"
            )
            .as_bytes(),
        );
        html.extend_from_slice(b"<span class=\"tab-header\">");
        html.extend_from_slice(
            format!("<span class=\"tab-number\">{}</span>", index + 1).as_bytes(),
        );
        if !step.input.is_empty() {
            html.extend_from_slice(b"<span class=\"tab-input\">");
            html.extend_from_slice(&htmlspecialchars(&step.input));
            html.extend_from_slice(b"</span>");
        }
        html.extend_from_slice(b"</span>");
        html.extend_from_slice(b"<span class=\"tab-action\">");
        html.extend_from_slice(&htmlspecialchars(&step.action));
        html.extend_from_slice(b"</span>");
        html.extend_from_slice(b"</button>");
    }
    html.extend_from_slice(b"</div>");
}

/// Opens the content of a step's tab.
fn tab_content_start(html: &mut Vec<u8>, tab_id_prefix: &str, index: usize) {
    let tab_id = format!("{tab_id_prefix}_step{index}");
    let content_class = format!("tab-content{}", if 0 == index { " active" } else { "" });

    html.extend_from_slice(
        format!("<div class=\"{content_class}\" id=\"{tab_id}_content\">").as_bytes(),
    );
}

/// The recorded output of a step.
fn step_output_html(html: &mut Vec<u8>, step: &Step, label: &str) {
    let expected_html = step.output_raw.as_ref().map_or_else(
        || b"(no output recorded)".to_vec(),
        |output_raw| StateDiff::render_to_html(&base64_decode(output_raw)),
    );
    html.extend_from_slice(format!("<h4 class=\"output-label\">{label}</h4>").as_bytes());
    html.extend_from_slice(b"<div class=\"terminal-output\">");
    html.extend_from_slice(&expected_html);
    html.extend_from_slice(b"</div>");
}

/// The lines of a diff.
fn diff_html(html: &mut Vec<u8>, diff: &Comparison) {
    html.extend_from_slice(b"<div class=\"diff\">");

    for line in &diff.diff_lines {
        let class = format!("diff-{}", line.r#type.as_str());
        let prefix = match line.r#type {
            DiffType::Added => '+',
            DiffType::Removed => '-',
            DiffType::Changed => '~',
            DiffType::Unchanged => ' ',
        };
        html.extend_from_slice(format!("<div class=\"diff-line {class}\">{prefix} ").as_bytes());
        html.extend_from_slice(&htmlspecialchars(&line.content));
        html.extend_from_slice(b"</div>");

        if DiffType::Changed == line.r#type
            && let Some(new_content) = &line.new_content
        {
            html.extend_from_slice(b"<div class=\"diff-line diff-added\">+ ");
            html.extend_from_slice(&htmlspecialchars(new_content));
            html.extend_from_slice(b"</div>");
        }
    }

    html.extend_from_slice(b"</div>");
}

fn line(r#type: DiffType, line_num: usize, content: &[u8]) -> DiffLine {
    DiffLine {
        r#type,
        line_num: Some(line_num),
        content: content.to_vec(),
        new_content: None,
    }
}

/// `explode("\n", $text)`.
fn explode(text: &[u8]) -> Vec<&[u8]> {
    text.split(|&byte| byte == b'\n').collect()
}

/// `str_pad($text, $length)`: spaces up to `$length` bytes.
fn str_pad(text: &[u8], length: usize) -> Vec<u8> {
    let mut padded = text.to_vec();
    padded.resize(length.max(text.len()), b' ');
    padded
}

/// `mb_substr($text, 0, $length)` in UTF-8: an invalid byte is one
/// character.
fn mb_substr(text: &[u8], length: usize) -> &[u8] {
    let mut end = 0;
    for _ in 0..length {
        let Some(&first) = text.get(end) else {
            break;
        };
        let width = match first {
            0xc2..=0xdf => 2,
            0xe0..=0xef => 3,
            0xf0..=0xf4 => 4,
            _ => 1,
        };
        end = if std::str::from_utf8(text.get(end..end + width).unwrap_or_default()).is_ok() {
            end + width
        } else {
            end + 1
        };
    }

    &text[..end]
}

/// `htmlspecialchars($text)`: `ENT_QUOTES | ENT_SUBSTITUTE | ENT_HTML401`.
fn htmlspecialchars(text: &[u8]) -> Vec<u8> {
    let mut escaped = String::new();
    for c in String::from_utf8_lossy(text).chars() {
        match c {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#039;"),
            c => escaped.push(c),
        }
    }
    escaped.into_bytes()
}

/// `base64_decode($text)`, not strict: other characters are skipped, and a
/// truncated last group decodes to `false` (an empty output).
fn base64_decode(text: &[u8]) -> Vec<u8> {
    let mut decoded = Vec::new();
    let mut bits = 0_u32;
    let mut count = 0_usize;

    for &byte in text {
        let value = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            _ => continue,
        };
        bits = (bits << 6) | u32::from(value);
        count += 1;
        if count.is_multiple_of(4) {
            decoded.extend_from_slice(&bits.to_be_bytes()[1..]);
            bits = 0;
        }
    }

    match count % 4 {
        1 => Vec::new(),
        2 => {
            decoded.push((bits >> 4).to_be_bytes()[3]);
            decoded
        }
        3 => {
            decoded.extend_from_slice(&(bits >> 2).to_be_bytes()[2..]);
            decoded
        }
        _ => decoded,
    }
}

const HEAD: &str = r#"<!DOCTYPE html>
<html>
<head>
    <meta charset="UTF-8">
    <title>%TITLE%</title>
    <style>
        body { font-family: -apple-system, BlinkMacSystemFont, 'Segoe UI', Roboto, sans-serif; margin: 20px; background: #f5f5f5; }
        h1 { color: %TITLE_COLOR%; }
        h2.section-title { color: #333; margin-top: 30px; padding-bottom: 10px; border-bottom: 2px solid #ddd; }
        .example { background: white; border: 1px solid #ddd; border-radius: 8px; margin: 20px 0; padding: 20px; box-shadow: 0 2px 4px rgba(0,0,0,0.1); }
        .example.failed { border-left: 4px solid #d32f2f; }
        .example.passed { border-left: 4px solid #2e7d32; }
        .example h3 { margin-top: 0; color: #333; border-bottom: 1px solid #eee; padding-bottom: 10px; display: flex; align-items: center; gap: 10px; }
        .example h3 .badge { padding: 2px 8px; border-radius: 4px; font-size: 12px; font-weight: bold; }
        .example h3 .badge.failed { background: #ffebee; color: #c62828; }
        .example h3 .badge.passed { background: #e8f5e9; color: #2e7d32; }
        .diff { font-family: 'Monaco', 'Menlo', 'Courier New', monospace; font-size: 12px; overflow-x: auto; }
        .diff-line { white-space: pre; padding: 2px 8px; }
        .diff-removed { background: #ffebee; color: #c62828; }
        .diff-added { background: #e8f5e9; color: #2e7d32; }
        .diff-unchanged { color: #666; }
        .diff-header { background: #f5f5f5; color: #666; font-weight: bold; }
        .stats { background: #fff3e0; padding: 10px; border-radius: 4px; margin-bottom: 15px; }
        .summary { background: %SUMMARY_BG%; padding: 15px; border-radius: 8px; margin-bottom: 20px; }
        pre { margin: 0; background: #263238; color: #aed581; padding: 15px; border-radius: 4px; overflow-x: auto; }

        /* Tab styles */
        .steps-tabs { margin-bottom: 20px; }
        .steps-tabs h4 { margin: 0 0 15px 0; color: #333; font-size: 14px; }
        .tab-bar { display: flex; flex-wrap: wrap; gap: 4px; border-bottom: 2px solid #e0e0e0; padding-bottom: 0; margin-bottom: 0; }
        .tab-btn { padding: 8px 12px; border: 1px solid #e0e0e0; border-bottom: none; border-radius: 6px 6px 0 0; background: #fafafa; cursor: pointer; font-size: 12px; display: flex; flex-direction: column; align-items: center; gap: 4px; margin-bottom: -2px; transition: all 0.15s ease; min-width: 60px; }
        .tab-btn:hover { background: #f0f0f0; }
        .tab-btn.active { background: white; border-color: #e0e0e0; border-bottom: 2px solid white; font-weight: 500; }
        .tab-btn.tab-failed { border-color: #ef5350; background: #ffebee; }
        .tab-btn.tab-failed.active { background: white; border-bottom-color: white; }
        .tab-header { display: flex; align-items: center; gap: 6px; }
        .tab-number { background: #1976d2; color: white; width: 18px; height: 18px; border-radius: 50%; display: flex; align-items: center; justify-content: center; font-size: 10px; font-weight: bold; }
        .tab-btn.tab-failed .tab-number { background: #d32f2f; }
        .tab-action { color: #333; font-size: 11px; }
        .tab-input { font-family: 'Monaco', 'Menlo', 'Courier New', monospace; background: #e3f2fd; color: #1565c0; padding: 2px 6px; border-radius: 3px; font-size: 10px; }

        .tab-content { display: none; border: 1px solid #e0e0e0; border-top: none; border-radius: 0 0 6px 6px; background: white; padding: 20px; }
        .tab-content.active { display: block; }

        .terminal-output { background: #1e1e1e; color: #d4d4d4; padding: 12px; border-radius: 4px; font-family: 'Monaco', 'Menlo', 'Courier New', monospace; font-size: 11px; white-space: pre; overflow: auto; line-height: 1.2; height: 400px; }
        .output-label { margin: 0 0 8px 0; font-size: 13px; color: #666; }
        .output-label.expected { color: #2e7d32; }
        .output-label.actual { color: #d32f2f; }

        .comparison { display: grid: grid-template-columns: 1fr 1fr; gap: 15px; margin-bottom: 15px; }
        .comparison-panel { }
        .diff-section { padding-top: 15px; border-top: 1px solid #e0e0e0; }
        .diff-section h4 { margin: 0 0 10px 0; font-size: 13px; color: #666; }
    </style>
</head>
<body>
    <h1>%TITLE_ICON% %TITLE%</h1>
    <div class="summary">
        <strong>Results:</strong> %PASSED_STEPS%/%TOTAL_STEPS% steps passed
        (%SUCCESS_COUNT% examples passed, %FAILURE_COUNT% failed)
    </div>"#;

const SCRIPT: &str = r#"<script>
function showTab(prefix, index) {
    // Hide all tab contents for this failure
    document.querySelectorAll('[id^="' + prefix + '_step"][id$="_content"]').forEach(el => {
        el.classList.remove('active');
    });
    // Deactivate all tab buttons for this failure
    document.querySelectorAll('[id^="' + prefix + '_step"][id$="_btn"]').forEach(el => {
        el.classList.remove('active');
    });
    // Show selected tab content and activate button
    document.getElementById(prefix + '_step' + index + '_content').classList.add('active');
    document.getElementById(prefix + '_step' + index + '_btn').classList.add('active');
}
</script>
</body></html>"#;
