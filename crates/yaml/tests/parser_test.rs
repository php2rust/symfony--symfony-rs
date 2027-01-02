//! ParserTest.php at symfony/yaml 3ea6ccdf20fb24765487c6e2dfc80c4b29121466.
//!
//! Each test has its upstream name and replays every call the upstream
//! test makes to the parser (through `$this->parser`, `new Parser(...)`,
//! `Yaml::parse()`) and the dumper, for each of its data-provider rows,
//! from `tests/data/parser_test.json` (common/replay.rs says how).
//!
//! Inputs over 64 KiB are not recorded: the four tests that build them
//! with `str_repeat()` build them here the same way, and check them
//! against the recorded length. The unreadable-file case is exercised
//! live on Unix against an unprivileged PHP oracle recording; its old
//! root-oracle recording was skipped. scripts/linux-test.sh runs non-root.
//!
//! Upstream: symfony/yaml Tests/ParserTest.php

use std::cell::Cell;
use std::fmt::Write as _;
use std::sync::LazyLock;

use common::replay::{self, TestResult, same};
use php2rs_compatibility_tools::value::{Key, PhpArray, Value, php_array};
use php2rs_rustfony_yaml::{Flags, Parser};
use serde_json::Value as Json;

use crate::common;

fn recording() -> &'static Json {
    static DATA: LazyLock<Json> =
        LazyLock::new(|| replay::load(include_str!("data/parser_test.json")));
    &DATA
}

fn replay(test: &str) -> TestResult {
    replay::replay(recording(), test)
}

/// The tests that replay their recording as it is.
const REPLAYED: &[&str] = &[
    "testAdditionallyIndentedLinesAreParsedAsNewLinesInFoldedBlocks",
    "testAnchorAfterTag",
    "testAnchorOnTheFirstLineOfAMergedBlock",
    "testAnchorOnTheFirstLineOfANestedBlock",
    "testAnchorOnTheFirstLineOfANestedBlockInASequence",
    "testAnchorOnTheRootNode",
    "testBackslashInQuotedMultiLineString",
    "testBackslashInSingleQuotedString",
    "testBlankLinesAreParsedAsNewLinesInFoldedBlocks",
    "testBlankLinesInQuotedMultiLineString",
    "testBlockChomping",
    "testBlockLiteralWithLeadingNewlines",
    "testBlockMappingOnTheDocumentStartMarkerLine",
    "testBlockScalarArray",
    "testBlockScalarAsRootNode",
    "testBlockScalarAsRootNodeFollowedByContent",
    "testBlockScalarKeepsTrailingNewlineAfterLeadingComments",
    "testBlockScalarKeepsTrailingNewlineWhenNestedInMergeKey",
    "testBlockScalarKeepsTrailingNewlineWhenNestedInSequenceItem",
    "testBlockScalarsInCompactNestedCollections",
    "testBlockScalarsWithoutContent",
    "testBlockSequenceOnTheDocumentStartMarkerLine",
    "testBooleanKeys",
    "testBuiltInTagsWithoutValue",
    "testCanParseContentWithTrailingSpaces",
    "testCircularReferenceToTheAnchorOfANestedBlock",
    "testColonInACommentIsNotAMappingIndicator",
    "testColonInMappingValueException",
    "testColonInMappingValueExceptionNotTriggeredByColonInComment",
    "testCommentAtTheRootIndent",
    "testCommentCharactersInMultiLineQuotedStrings",
    "testCommentLikeStringsAreNotStrippedInBlockScalars",
    "testComplexMappingNestedInMappingThrowsParseException",
    "testComplexMappingNestedInSequenceThrowsParseException",
    "testComplexMappingThrowsParseException",
    "testContentOnTheDocumentStartMarkerLine",
    "testCoreTagsOnBlockScalars",
    "testCoreTagsOnBlockScalarsResolveLikeOnInlineScalars",
    "testCustomTagOnBlockScalarRequiresCustomTagsFlag",
    "testCustomTagSupport",
    "testCustomTagsDisabled",
    "testDetectCircularReferences",
    "testDocumentEndMarkerFollowedByAnotherDocument",
    "testDocumentEndMarkerIsAWholeLine",
    "testDuplicateYamlDirective",
    "testEmptyBlockScalarAsRootNodeFollowedByContent",
    "testEmptyLinesBeforeTheDocumentStartMarker",
    "testEmptyMappingKeyWithCustomTag",
    "testEmptyMappingKeyWithTag",
    "testEmptyValue",
    "testEmptyValueInExpandedMappingIsSupported",
    "testEmptyValueInExpandedSequenceIsSupported",
    "testEndOfTheDocumentMarker",
    "testErrorLineAfterTheAnchorOfANestedBlock",
    "testEscapedQuoteInQuotedMultiLineString",
    "testEvalRefException",
    "testExceptionWhenUsingUnsupportedBuiltInTags",
    "testExplicitStringCasting",
    "testFilenamesAreParsedAsStringsWithoutFlag",
    "testFloatKeys",
    "testFoldedStringBlockWithComments",
    "testHashLedLinesAfterMoreIndentedEmptyLinesAreBlockScalarContent",
    "testIndentedDocument",
    "testIndentedDocumentMarkersAreContent",
    "testInlineMappingFollowedByMoreContentIsInvalid",
    "testInlineNotationSpanningMultipleLines",
    "testInlineSequenceFollowedByMoreContentIsInvalid",
    "testInvalidBinaryBlockScalarAsRootNode",
    "testInvalidCoreTagValueOnBlockScalar",
    "testInvalidIndentedDocument",
    "testInvalidInlineSequenceContainingStringWithEscapedQuotationCharacter",
    "testKeyStartingWithNulByteThrowsParseExceptionWhenMappingsAreParsedAsObjects",
    "testKeyThatStartsWithAnAmpersandInANestedBlock",
    "testLeadingCommentBlockIsIgnored",
    "testLessIndentedLineAfterTheContentOfAnAnchoredBlock",
    "testLineBreaksAroundMoreIndentedLinesInFoldedBlocks",
    "testLineNumberInException",
    "testMappingDuplicateKeyBlock",
    "testMappingDuplicateKeyFlow",
    "testMappingInASequence",
    "testMappingKeyInMultiLineStringThrowsException",
    "testMergeKeyWithAnchoredScalarBlockThrowsParseException",
    "testMergeKeysInFlowMappingsWhenMappingsAreParsedAsObjects",
    "testMergeKeysWhenMappingsAreParsedAsObjects",
    "testMultiLineComment",
    "testMultiLineQuotedStringWithTrailingBackslash",
    "testMultiLineStringLastResortParsing",
    "testMultipleDocumentsNotSupportedException",
    "testNestedFoldedStringBlockWithComments",
    "testNonBreakingSpaceIsNotAWhitespaceSeparator",
    "testNonSpecificTagSupport",
    "testNonStringFollowedByCommentEmbeddedInMapping",
    "testNonUtf8Exception",
    "testNullAsDuplicatedData",
    "testObjectForMap",
    "testObjectSupportDisabledButNoExceptions",
    "testObjectSupportEnabled",
    "testObjectsSupportDisabledWithExceptions",
    "testParseAcceptsInlineSequencesAtTheNestingDepth",
    "testParseAcceptsLargeCollectionAliasedOnce",
    "testParseAcceptsScalarAliasesWithoutCountingThem",
    "testParseAliasAsMappingKey",
    "testParseAliasFollowedByAComment",
    "testParseAnchorsNamedZero",
    "testParseBinaryData",
    "testParseBinaryDataThatLooksLikeOtherScalars",
    "testParseBlockScalarsWithManyBlankLines",
    "testParseCountsTaggedValueCollectionAliases",
    "testParseDateAsMappingValue",
    "testParseDateWithSubseconds",
    "testParseEmptyBinaryData",
    "testParseEmptySequenceItemsFollowedByBlankOrCommentLines",
    "testParseErrorReportsItsLine",
    "testParseExceptionNotAffectedByMultiLineStringLastResortParsing",
    "testParseExceptionOnDuplicate",
    "testParseFile",
    "testParseFlowCollectionFollowedByATab",
    "testParseHandlesTrailingNewlinesAfterDocumentEndMarker",
    "testParseIdeographicSpaces",
    "testParseIndentedMappings",
    "testParseIndentedValueAfterBlankLine",
    "testParseInlineMappingWithAnchoredKey",
    "testParseInlineMappingWithAnchoredQuotedValue",
    "testParseInlineMappingWithAnchoredQuotedValueContainingBraces",
    "testParseInvalidBinaryData",
    "testParseKeepsByteOrderMarkInsideTheDocument",
    "testParseLessIndentedCommentAfterBlockScalar",
    "testParseLineOfSpacesAndTabsAfterSequenceItem",
    "testParseLinesWithLongRunsOfSpaces",
    "testParseMergeKeyAliasFollowedByAComment",
    "testParseMergeKeyFollowedByATab",
    "testParseMergeKeyWithFlowSequenceStartingWithNullThrowsParseException",
    "testParseMergeKeyWithMappingThatHasZeroAsKey",
    "testParseMergeKeyWithMultiLineFlowCollection",
    "testParseMergeKeyWithSequenceOfTaggedValuesThrowsParseException",
    "testParseMergeKeyWithSequenceStartingWithNullThrowsParseException",
    "testParseMultiLineMappingValue",
    "testParseMultiLineQuotedString",
    "testParseMultiLineString",
    "testParseMultiLineStringWithFlags",
    "testParseMultiLineStringWithIndentedLines",
    "testParseMultiLineStringWithInvalidType",
    "testParseMultiLineUnquotedString",
    "testParseMultiLineUnquotedStringWithTrailingComment",
    "testParseQuotedMergeKeyAsRegularKey",
    "testParseQuotedStringContainingEscapedQuotationCharacters",
    "testParseReferencesOnMergeKeys",
    "testParseReferencesOnMergeKeysWithMappingsParsedAsObjects",
    "testParseRejectsBlockAliasesWhenDisabled",
    "testParseRejectsCollectionAliasesThatExpandToTooManyNodes",
    "testParseRejectsDocumentsThatExceedTheConfiguredCollectionAliasLimit",
    "testParseRejectsDocumentsThatExceedTheDefaultNestingDepth",
    "testParseRejectsInlineAliasesWhenDisabled",
    "testParseRejectsUnterminatedInlineMappingsThatExceedTheNestingDepth",
    "testParseRejectsUnterminatedInlineSequencesThatExceedTheNestingDepth",
    "testParseStripsByteOrderMarkAtStartOfStream",
    "testParseTaggedMultiLineQuotedString",
    "testParseTaggedQuotedString",
    "testParseUnindentedSequenceAfterBlankLines",
    "testParseUnindentedValueAfterBlankLineThrows",
    "testParseUnterminatedQuotedStringException",
    "testParseValueWithModifiers",
    "testParseValueWithNegativeModifiers",
    "testParserCleansUpReferencesBetweenRuns",
    "testParserIsStateless",
    "testParserThrowsExceptionWithCorrectLineNumber",
    "testParsingIniThrowsException",
    "testParsingMultipleDocuments",
    "testParsingNonExistentFilesThrowsException",
    "testPhpConstantTagFlowMappingKeyUsesTheConstantValueAsIs",
    "testPhpConstantTagMappingAsScalarKey",
    "testPhpConstantTagMappingKey",
    "testQuotedScalarFollowedByComments",
    "testQuotedScalarFollowedByUnexpectedCharacters",
    "testReferenceResolvingInInlineStrings",
    "testRootLevelInlineMappingFollowedByMoreContentIsInvalid",
    "testScalarInSequence",
    "testSequenceFollowedByCommentEmbeddedInMapping",
    "testSequenceInAMapping",
    "testSequenceInMappingStartedBySingleDashLine",
    "testShortcutKeyUnindentedCollectionException",
    "testSinglePairMappingsWithQuotedKeysInMultiLineFlowSequences",
    "testSkipBlankLines",
    "testSpacesOnlyLinesInBlockScalarsWithIndentationIndicator",
    "testSpecifications",
    "testStringBlockWithComments",
    "testTabLedLinesAreMoreIndentedInFoldedBlocks",
    "testTabsAsIndentationInYaml",
    "testTabsInBlockScalarHeaders",
    "testTagMappingAsScalarKey",
    "testTaggedBlockScalarInNestedList",
    "testTaggedBlockScalarsAsListItems",
    "testTaggedInlineMapping",
    "testTaggedTextAsListItem",
    "testTaggedValueNestedOnNextLine",
    "testTaggedValueTopLevelAssoc",
    "testTaggedValueTopLevelAssocInline",
    "testTaggedValueTopLevelList",
    "testTaggedValueTopLevelNull",
    "testTaggedValueTopLevelNumber",
    "testTaggedValueTopLevelOnNextLine",
    "testTaggedValueTopLevelString",
    "testTaggedValueWithoutValue",
    "testThrowExceptionIfInvalidAdditionalClosingTagOccurs",
    "testTopLevelNull",
    "testTopLevelNumber",
    "testTrailingBackslashInSingleQuotedMultiLineString",
    "testTrailingBackslashesBeforeNewlineInQuotedMultiLineString",
    "testUnindentedCollectionException",
    "testUnquotedMultilineScalarHandlesCommentsAndBlanks",
    "testUnquotedMultilineScalarStartingOnTheKeyLineWithEmptyLines",
    "testUnquotedMultilineScalarThrowsOnOrphanedLineAfterComment",
    "testUnquotedMultilineScalarWithBlankLines",
    "testUnsupportedBuiltInTagOnBlockScalar",
    "testUnsupportedBuiltInTagWithScalar",
    "testUnsupportedTagWithScalar",
    "testUppercaseHexadecimalPrefixKeys",
    "testValidTokenSeparation",
    "testWhiteSpaceIsFoldedInMultiLineQuotedString",
    "testWhitespaceAtEndOfLine",
    "testWrappedUnquotedStringWithMultipleSpacesInValue",
    "testWrongPhpConstantSyntax",
    "testYamlDirective",
];

#[test]
fn testAdditionallyIndentedLinesAreParsedAsNewLinesInFoldedBlocks() -> TestResult {
    replay("testAdditionallyIndentedLinesAreParsedAsNewLinesInFoldedBlocks")
}

#[test]
fn testAnchorAfterTag() -> TestResult {
    replay("testAnchorAfterTag")
}

#[test]
fn testAnchorOnTheRootNode() -> TestResult {
    replay("testAnchorOnTheRootNode")
}

#[test]
fn testBackslashInQuotedMultiLineString() -> TestResult {
    replay("testBackslashInQuotedMultiLineString")
}

#[test]
fn testBackslashInSingleQuotedString() -> TestResult {
    replay("testBackslashInSingleQuotedString")
}

#[test]
fn testBlankLinesAreParsedAsNewLinesInFoldedBlocks() -> TestResult {
    replay("testBlankLinesAreParsedAsNewLinesInFoldedBlocks")
}

#[test]
fn testBlankLinesInQuotedMultiLineString() -> TestResult {
    replay("testBlankLinesInQuotedMultiLineString")
}

#[test]
fn testBlockChomping() -> TestResult {
    replay("testBlockChomping")
}

#[test]
fn testBlockLiteralWithLeadingNewlines() -> TestResult {
    replay("testBlockLiteralWithLeadingNewlines")
}

#[test]
fn testBlockMappingOnTheDocumentStartMarkerLine() -> TestResult {
    replay("testBlockMappingOnTheDocumentStartMarkerLine")
}

#[test]
fn testBlockScalarArray() -> TestResult {
    replay("testBlockScalarArray")
}

#[test]
fn testBlockScalarKeepsTrailingNewlineAfterLeadingComments() -> TestResult {
    replay("testBlockScalarKeepsTrailingNewlineAfterLeadingComments")
}

#[test]
fn testBlockScalarKeepsTrailingNewlineWhenNestedInMergeKey() -> TestResult {
    replay("testBlockScalarKeepsTrailingNewlineWhenNestedInMergeKey")
}

#[test]
fn testBlockScalarKeepsTrailingNewlineWhenNestedInSequenceItem() -> TestResult {
    replay("testBlockScalarKeepsTrailingNewlineWhenNestedInSequenceItem")
}

#[test]
fn testBlockScalarsInCompactNestedCollections() -> TestResult {
    replay("testBlockScalarsInCompactNestedCollections")
}

#[test]
fn testBlockScalarsWithoutContent() -> TestResult {
    replay("testBlockScalarsWithoutContent")
}

#[test]
fn testBlockSequenceOnTheDocumentStartMarkerLine() -> TestResult {
    replay("testBlockSequenceOnTheDocumentStartMarkerLine")
}

#[test]
fn testBooleanKeys() -> TestResult {
    replay("testBooleanKeys")
}

#[test]
fn testBuiltInTagsWithoutValue() -> TestResult {
    replay("testBuiltInTagsWithoutValue")
}

#[test]
fn testCanParseContentWithTrailingSpaces() -> TestResult {
    replay("testCanParseContentWithTrailingSpaces")
}

#[test]
fn testColonInMappingValueException() -> TestResult {
    replay("testColonInMappingValueException")
}

#[test]
fn testColonInMappingValueExceptionNotTriggeredByColonInComment() -> TestResult {
    replay("testColonInMappingValueExceptionNotTriggeredByColonInComment")
}

#[test]
fn testCommentAtTheRootIndent() -> TestResult {
    replay("testCommentAtTheRootIndent")
}

#[test]
fn testCommentCharactersInMultiLineQuotedStrings() -> TestResult {
    replay("testCommentCharactersInMultiLineQuotedStrings")
}

#[test]
fn testCommentLikeStringsAreNotStrippedInBlockScalars() -> TestResult {
    replay("testCommentLikeStringsAreNotStrippedInBlockScalars")
}

#[test]
fn testComplexMappingNestedInMappingThrowsParseException() -> TestResult {
    replay("testComplexMappingNestedInMappingThrowsParseException")
}

#[test]
fn testComplexMappingNestedInSequenceThrowsParseException() -> TestResult {
    replay("testComplexMappingNestedInSequenceThrowsParseException")
}

#[test]
fn testComplexMappingThrowsParseException() -> TestResult {
    replay("testComplexMappingThrowsParseException")
}

#[test]
fn testContentOnTheDocumentStartMarkerLine() -> TestResult {
    replay("testContentOnTheDocumentStartMarkerLine")
}

#[test]
fn testCoreTagsOnBlockScalars() -> TestResult {
    replay("testCoreTagsOnBlockScalars")
}

#[test]
fn testCustomTagSupport() -> TestResult {
    replay("testCustomTagSupport")
}

#[test]
fn testCustomTagsDisabled() -> TestResult {
    replay("testCustomTagsDisabled")
}

#[test]
fn testDetectCircularReferences() -> TestResult {
    replay("testDetectCircularReferences")
}

#[test]
fn testDocumentEndMarkerFollowedByAnotherDocument() -> TestResult {
    replay("testDocumentEndMarkerFollowedByAnotherDocument")
}

#[test]
fn testDocumentEndMarkerIsAWholeLine() -> TestResult {
    replay("testDocumentEndMarkerIsAWholeLine")
}

#[test]
fn testDuplicateYamlDirective() -> TestResult {
    replay("testDuplicateYamlDirective")
}

#[test]
fn testEmptyLinesBeforeTheDocumentStartMarker() -> TestResult {
    replay("testEmptyLinesBeforeTheDocumentStartMarker")
}

#[test]
fn testEmptyMappingKeyWithCustomTag() -> TestResult {
    replay("testEmptyMappingKeyWithCustomTag")
}

#[test]
fn testEmptyMappingKeyWithTag() -> TestResult {
    replay("testEmptyMappingKeyWithTag")
}

#[test]
fn testEmptyValue() -> TestResult {
    replay("testEmptyValue")
}

#[test]
fn testEmptyValueInExpandedMappingIsSupported() -> TestResult {
    replay("testEmptyValueInExpandedMappingIsSupported")
}

#[test]
fn testEmptyValueInExpandedSequenceIsSupported() -> TestResult {
    replay("testEmptyValueInExpandedSequenceIsSupported")
}

#[test]
fn testEndOfTheDocumentMarker() -> TestResult {
    replay("testEndOfTheDocumentMarker")
}

#[test]
fn testEscapedQuoteInQuotedMultiLineString() -> TestResult {
    replay("testEscapedQuoteInQuotedMultiLineString")
}

#[test]
fn testEvalRefException() -> TestResult {
    replay("testEvalRefException")
}

#[test]
fn testExceptionWhenUsingUnsupportedBuiltInTags() -> TestResult {
    replay("testExceptionWhenUsingUnsupportedBuiltInTags")
}

#[test]
fn testExplicitStringCasting() -> TestResult {
    replay("testExplicitStringCasting")
}

#[test]
fn testFilenamesAreParsedAsStringsWithoutFlag() -> TestResult {
    replay("testFilenamesAreParsedAsStringsWithoutFlag")
}

#[test]
fn testFloatKeys() -> TestResult {
    replay("testFloatKeys")
}

#[test]
fn testFoldedStringBlockWithComments() -> TestResult {
    replay("testFoldedStringBlockWithComments")
}

#[test]
fn testHashLedLinesAfterMoreIndentedEmptyLinesAreBlockScalarContent() -> TestResult {
    replay("testHashLedLinesAfterMoreIndentedEmptyLinesAreBlockScalarContent")
}

#[test]
fn testIndentedDocumentMarkersAreContent() -> TestResult {
    replay("testIndentedDocumentMarkersAreContent")
}

#[test]
fn testInlineMappingFollowedByMoreContentIsInvalid() -> TestResult {
    replay("testInlineMappingFollowedByMoreContentIsInvalid")
}

#[test]
fn testInlineNotationSpanningMultipleLines() -> TestResult {
    replay("testInlineNotationSpanningMultipleLines")
}

#[test]
fn testInlineSequenceFollowedByMoreContentIsInvalid() -> TestResult {
    replay("testInlineSequenceFollowedByMoreContentIsInvalid")
}

#[test]
fn testInvalidInlineSequenceContainingStringWithEscapedQuotationCharacter() -> TestResult {
    replay("testInvalidInlineSequenceContainingStringWithEscapedQuotationCharacter")
}

#[test]
fn testKeyStartingWithNulByteThrowsParseExceptionWhenMappingsAreParsedAsObjects() -> TestResult {
    replay("testKeyStartingWithNulByteThrowsParseExceptionWhenMappingsAreParsedAsObjects")
}

#[test]
fn testLeadingCommentBlockIsIgnored() -> TestResult {
    replay("testLeadingCommentBlockIsIgnored")
}

#[test]
fn testLineBreaksAroundMoreIndentedLinesInFoldedBlocks() -> TestResult {
    replay("testLineBreaksAroundMoreIndentedLinesInFoldedBlocks")
}

#[test]
fn testLineNumberInException() -> TestResult {
    replay("testLineNumberInException")
}

#[test]
fn testMappingDuplicateKeyBlock() -> TestResult {
    replay("testMappingDuplicateKeyBlock")
}

#[test]
fn testMappingDuplicateKeyFlow() -> TestResult {
    replay("testMappingDuplicateKeyFlow")
}

#[test]
fn testMappingInASequence() -> TestResult {
    replay("testMappingInASequence")
}

#[test]
fn testMappingKeyInMultiLineStringThrowsException() -> TestResult {
    replay("testMappingKeyInMultiLineStringThrowsException")
}

#[test]
fn testMergeKeyWithAnchoredScalarBlockThrowsParseException() -> TestResult {
    replay("testMergeKeyWithAnchoredScalarBlockThrowsParseException")
}

#[test]
fn testMergeKeysInFlowMappingsWhenMappingsAreParsedAsObjects() -> TestResult {
    replay("testMergeKeysInFlowMappingsWhenMappingsAreParsedAsObjects")
}

#[test]
fn testMergeKeysWhenMappingsAreParsedAsObjects() -> TestResult {
    replay("testMergeKeysWhenMappingsAreParsedAsObjects")
}

#[test]
fn testMultiLineComment() -> TestResult {
    replay("testMultiLineComment")
}

#[test]
fn testMultiLineQuotedStringWithTrailingBackslash() -> TestResult {
    replay("testMultiLineQuotedStringWithTrailingBackslash")
}

#[test]
fn testMultiLineStringLastResortParsing() -> TestResult {
    replay("testMultiLineStringLastResortParsing")
}

#[test]
fn testMultipleDocumentsNotSupportedException() -> TestResult {
    replay("testMultipleDocumentsNotSupportedException")
}

#[test]
fn testNestedFoldedStringBlockWithComments() -> TestResult {
    replay("testNestedFoldedStringBlockWithComments")
}

#[test]
fn testNonSpecificTagSupport() -> TestResult {
    replay("testNonSpecificTagSupport")
}

#[test]
fn testNonStringFollowedByCommentEmbeddedInMapping() -> TestResult {
    replay("testNonStringFollowedByCommentEmbeddedInMapping")
}

#[test]
fn testNonUtf8Exception() -> TestResult {
    replay("testNonUtf8Exception")
}

#[test]
fn testNullAsDuplicatedData() -> TestResult {
    replay("testNullAsDuplicatedData")
}

#[test]
fn testObjectForMap() -> TestResult {
    replay("testObjectForMap")
}

#[test]
fn testObjectSupportDisabledButNoExceptions() -> TestResult {
    replay("testObjectSupportDisabledButNoExceptions")
}

#[test]
fn testObjectSupportEnabled() -> TestResult {
    replay("testObjectSupportEnabled")
}

#[test]
fn testObjectsSupportDisabledWithExceptions() -> TestResult {
    replay("testObjectsSupportDisabledWithExceptions")
}

#[test]
fn testParseAcceptsInlineSequencesAtTheNestingDepth() -> TestResult {
    replay("testParseAcceptsInlineSequencesAtTheNestingDepth")
}

#[test]
fn testParseAcceptsLargeCollectionAliasedOnce() -> TestResult {
    replay("testParseAcceptsLargeCollectionAliasedOnce")
}

#[test]
fn testParseAcceptsScalarAliasesWithoutCountingThem() -> TestResult {
    replay("testParseAcceptsScalarAliasesWithoutCountingThem")
}

#[test]
fn testParseAliasAsMappingKey() -> TestResult {
    replay("testParseAliasAsMappingKey")
}

#[test]
fn testParseAliasFollowedByAComment() -> TestResult {
    replay("testParseAliasFollowedByAComment")
}

#[test]
fn testParseAnchorsNamedZero() -> TestResult {
    replay("testParseAnchorsNamedZero")
}

#[test]
fn testParseBinaryData() -> TestResult {
    replay("testParseBinaryData")
}

#[test]
fn testParseBinaryDataThatLooksLikeOtherScalars() -> TestResult {
    replay("testParseBinaryDataThatLooksLikeOtherScalars")
}

#[test]
fn testParseBlockScalarsWithManyBlankLines() -> TestResult {
    replay("testParseBlockScalarsWithManyBlankLines")
}

#[test]
fn testParseCountsTaggedValueCollectionAliases() -> TestResult {
    replay("testParseCountsTaggedValueCollectionAliases")
}

#[test]
fn testParseDateAsMappingValue() -> TestResult {
    replay("testParseDateAsMappingValue")
}

#[test]
fn testParseDateWithSubseconds() -> TestResult {
    replay("testParseDateWithSubseconds")
}

#[test]
fn testParseEmptyBinaryData() -> TestResult {
    replay("testParseEmptyBinaryData")
}

#[test]
fn testParseEmptySequenceItemsFollowedByBlankOrCommentLines() -> TestResult {
    replay("testParseEmptySequenceItemsFollowedByBlankOrCommentLines")
}

#[test]
fn testParseErrorReportsItsLine() -> TestResult {
    replay("testParseErrorReportsItsLine")
}

#[test]
fn testParseExceptionNotAffectedByMultiLineStringLastResortParsing() -> TestResult {
    replay("testParseExceptionNotAffectedByMultiLineStringLastResortParsing")
}

#[test]
fn testParseExceptionOnDuplicate() -> TestResult {
    replay("testParseExceptionOnDuplicate")
}

#[test]
fn testParseFile() -> TestResult {
    replay("testParseFile")
}

#[test]
fn testParseHandlesTrailingNewlinesAfterDocumentEndMarker() -> TestResult {
    replay("testParseHandlesTrailingNewlinesAfterDocumentEndMarker")
}

#[test]
fn testParseIdeographicSpaces() -> TestResult {
    replay("testParseIdeographicSpaces")
}

#[test]
fn testParseIndentedMappings() -> TestResult {
    replay("testParseIndentedMappings")
}

#[test]
fn testParseIndentedValueAfterBlankLine() -> TestResult {
    replay("testParseIndentedValueAfterBlankLine")
}

#[test]
fn testParseInlineMappingWithAnchoredKey() -> TestResult {
    replay("testParseInlineMappingWithAnchoredKey")
}

#[test]
fn testParseInlineMappingWithAnchoredQuotedValue() -> TestResult {
    replay("testParseInlineMappingWithAnchoredQuotedValue")
}

#[test]
fn testParseInlineMappingWithAnchoredQuotedValueContainingBraces() -> TestResult {
    replay("testParseInlineMappingWithAnchoredQuotedValueContainingBraces")
}

#[test]
fn testParseInvalidBinaryData() -> TestResult {
    replay("testParseInvalidBinaryData")
}

#[test]
fn testParseKeepsByteOrderMarkInsideTheDocument() -> TestResult {
    replay("testParseKeepsByteOrderMarkInsideTheDocument")
}

#[test]
fn testParseLessIndentedCommentAfterBlockScalar() -> TestResult {
    replay("testParseLessIndentedCommentAfterBlockScalar")
}

#[test]
fn testParseLineOfSpacesAndTabsAfterSequenceItem() -> TestResult {
    replay("testParseLineOfSpacesAndTabsAfterSequenceItem")
}

#[test]
fn testParseLinesWithLongRunsOfSpaces() -> TestResult {
    replay("testParseLinesWithLongRunsOfSpaces")
}

#[test]
fn testParseMergeKeyAliasFollowedByAComment() -> TestResult {
    replay("testParseMergeKeyAliasFollowedByAComment")
}

#[test]
fn testParseMergeKeyFollowedByATab() -> TestResult {
    replay("testParseMergeKeyFollowedByATab")
}

#[test]
fn testParseMergeKeyWithFlowSequenceStartingWithNullThrowsParseException() -> TestResult {
    replay("testParseMergeKeyWithFlowSequenceStartingWithNullThrowsParseException")
}

#[test]
fn testParseMergeKeyWithMappingThatHasZeroAsKey() -> TestResult {
    replay("testParseMergeKeyWithMappingThatHasZeroAsKey")
}

#[test]
fn testParseMergeKeyWithMultiLineFlowCollection() -> TestResult {
    replay("testParseMergeKeyWithMultiLineFlowCollection")
}

#[test]
fn testParseMergeKeyWithSequenceOfTaggedValuesThrowsParseException() -> TestResult {
    replay("testParseMergeKeyWithSequenceOfTaggedValuesThrowsParseException")
}

#[test]
fn testParseMergeKeyWithSequenceStartingWithNullThrowsParseException() -> TestResult {
    replay("testParseMergeKeyWithSequenceStartingWithNullThrowsParseException")
}

#[test]
fn testParseMultiLineMappingValue() -> TestResult {
    replay("testParseMultiLineMappingValue")
}

#[test]
fn testParseMultiLineQuotedString() -> TestResult {
    replay("testParseMultiLineQuotedString")
}

#[test]
fn testParseMultiLineString() -> TestResult {
    replay("testParseMultiLineString")
}

#[test]
fn testParseMultiLineStringWithFlags() -> TestResult {
    replay("testParseMultiLineStringWithFlags")
}

#[test]
fn testParseMultiLineStringWithInvalidType() -> TestResult {
    replay("testParseMultiLineStringWithInvalidType")
}

#[test]
fn testParseMultiLineUnquotedString() -> TestResult {
    replay("testParseMultiLineUnquotedString")
}

#[test]
fn testParseMultiLineUnquotedStringWithTrailingComment() -> TestResult {
    replay("testParseMultiLineUnquotedStringWithTrailingComment")
}

#[test]
fn testParseQuotedMergeKeyAsRegularKey() -> TestResult {
    replay("testParseQuotedMergeKeyAsRegularKey")
}

#[test]
fn testParseQuotedStringContainingEscapedQuotationCharacters() -> TestResult {
    replay("testParseQuotedStringContainingEscapedQuotationCharacters")
}

#[test]
fn testParseReferencesOnMergeKeys() -> TestResult {
    replay("testParseReferencesOnMergeKeys")
}

#[test]
fn testParseReferencesOnMergeKeysWithMappingsParsedAsObjects() -> TestResult {
    replay("testParseReferencesOnMergeKeysWithMappingsParsedAsObjects")
}

#[test]
fn testParseRejectsBlockAliasesWhenDisabled() -> TestResult {
    replay("testParseRejectsBlockAliasesWhenDisabled")
}

#[test]
fn testParseRejectsCollectionAliasesThatExpandToTooManyNodes() -> TestResult {
    replay("testParseRejectsCollectionAliasesThatExpandToTooManyNodes")
}

#[test]
fn testParseRejectsDocumentsThatExceedTheConfiguredCollectionAliasLimit() -> TestResult {
    replay("testParseRejectsDocumentsThatExceedTheConfiguredCollectionAliasLimit")
}

#[test]
fn testParseRejectsDocumentsThatExceedTheDefaultNestingDepth() -> TestResult {
    replay("testParseRejectsDocumentsThatExceedTheDefaultNestingDepth")
}

#[test]
fn testParseRejectsInlineAliasesWhenDisabled() -> TestResult {
    replay("testParseRejectsInlineAliasesWhenDisabled")
}

#[test]
fn testParseRejectsUnterminatedInlineMappingsThatExceedTheNestingDepth() -> TestResult {
    replay("testParseRejectsUnterminatedInlineMappingsThatExceedTheNestingDepth")
}

#[test]
fn testParseRejectsUnterminatedInlineSequencesThatExceedTheNestingDepth() -> TestResult {
    replay("testParseRejectsUnterminatedInlineSequencesThatExceedTheNestingDepth")
}

#[test]
fn testParseStripsByteOrderMarkAtStartOfStream() -> TestResult {
    replay("testParseStripsByteOrderMarkAtStartOfStream")
}

#[test]
fn testParseUnindentedSequenceAfterBlankLines() -> TestResult {
    replay("testParseUnindentedSequenceAfterBlankLines")
}

#[test]
fn testParseUnindentedValueAfterBlankLineThrows() -> TestResult {
    replay("testParseUnindentedValueAfterBlankLineThrows")
}

#[test]
fn testParseValueWithModifiers() -> TestResult {
    replay("testParseValueWithModifiers")
}

#[test]
fn testParseValueWithNegativeModifiers() -> TestResult {
    replay("testParseValueWithNegativeModifiers")
}

#[test]
fn testParserCleansUpReferencesBetweenRuns() -> TestResult {
    replay("testParserCleansUpReferencesBetweenRuns")
}

#[test]
fn testParserIsStateless() -> TestResult {
    replay("testParserIsStateless")
}

#[test]
fn testParserThrowsExceptionWithCorrectLineNumber() -> TestResult {
    replay("testParserThrowsExceptionWithCorrectLineNumber")
}

#[test]
fn testParsingIniThrowsException() -> TestResult {
    replay("testParsingIniThrowsException")
}

#[test]
fn testParsingMultipleDocuments() -> TestResult {
    replay("testParsingMultipleDocuments")
}

#[test]
fn testParsingNonExistentFilesThrowsException() -> TestResult {
    replay("testParsingNonExistentFilesThrowsException")
}

#[cfg(unix)]
#[test]
fn testParsingNotReadableFilesThrowsException() -> TestResult {
    use std::fs;
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    struct Directory(PathBuf);
    impl Drop for Directory {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    let nonce = SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos();
    let directory = std::env::temp_dir().join(format!(
        "symfony-yaml-parser-{}-{nonce}",
        std::process::id()
    ));
    fs::DirBuilder::new().mode(0o700).create(&directory)?;
    let directory = Directory(directory);
    fs::create_dir(directory.0.join("Fixtures"))?;
    let file = directory.0.join("Fixtures/not_readable.yml");
    fs::write(&file, include_bytes!("Fixtures/index.yml"))?;
    let filename = String::from_utf8(php2rs_compatibility_tools::value::path::from_path(&file))?;
    let root = String::from_utf8(php2rs_compatibility_tools::value::path::from_path(
        &directory.0,
    ))?;
    let recorded: Json = serde_json::from_str(include_str!("data/unreadable_file.json"))?;
    let mut parser = Parser::new();

    let readable = parser.parse_file(&filename, Flags::NONE)?;
    assert!(same(
        &php2rs_compatibility_tools::value::vectors::decode(&recorded["readable"])?,
        &readable
    ));
    fs::set_permissions(&file, fs::Permissions::from_mode(0o200))?;
    // Upstream skips this test for root ('root' === getenv('USER')). A
    // superuser reads the file whatever its mode, so check that instead.
    if fs::File::open(&file).is_ok() {
        eprintln!("skipped: This test will fail if run under superuser");
        return Ok(());
    }
    assert_eq!(
        fs::File::open(&file).err().map(|error| error.kind()),
        Some(std::io::ErrorKind::PermissionDenied)
    );

    // The Result error is ParseException, as upstream expects.
    let error = parser
        .parse_file(&filename, Flags::NONE)
        .err()
        .ok_or("the unreadable file unexpectedly parsed")?;
    assert_eq!(recorded["unreadable"][0], "throws");
    assert_eq!(
        recorded["unreadable"][1],
        r"Symfony\Component\Yaml\Exception\ParseException"
    );
    let expected = recorded["unreadable"][2]
        .as_str()
        .ok_or("missing recorded exception message")?
        .replace("{tmp}", &root);
    assert_eq!(error.get_message().as_bytes(), expected.as_bytes());
    // ParserTest.php's expectExceptionMessageMatches(), unchanged.
    assert!(
        regex::Regex::new(r#"^File ".+/Fixtures/not_readable.yml" cannot be read\.$"#)?
            .is_match(&error.get_message().to_string())
    );

    fs::set_permissions(&file, fs::Permissions::from_mode(0o644))?;
    let restored = parser.parse_file(&filename, Flags::NONE)?;
    assert!(same(
        &php2rs_compatibility_tools::value::vectors::decode(&recorded["restored"])?,
        &restored
    ));
    Ok(())
}

#[test]
fn testPhpConstantTagFlowMappingKeyUsesTheConstantValueAsIs() -> TestResult {
    replay("testPhpConstantTagFlowMappingKeyUsesTheConstantValueAsIs")
}

#[test]
fn testPhpConstantTagMappingAsScalarKey() -> TestResult {
    replay("testPhpConstantTagMappingAsScalarKey")
}

#[test]
fn testPhpConstantTagMappingKey() -> TestResult {
    replay("testPhpConstantTagMappingKey")
}

#[test]
fn testReferenceResolvingInInlineStrings() -> TestResult {
    replay("testReferenceResolvingInInlineStrings")
}

#[test]
fn testRootLevelInlineMappingFollowedByMoreContentIsInvalid() -> TestResult {
    replay("testRootLevelInlineMappingFollowedByMoreContentIsInvalid")
}

#[test]
fn testScalarInSequence() -> TestResult {
    replay("testScalarInSequence")
}

#[test]
fn testSequenceFollowedByCommentEmbeddedInMapping() -> TestResult {
    replay("testSequenceFollowedByCommentEmbeddedInMapping")
}

#[test]
fn testSequenceInAMapping() -> TestResult {
    replay("testSequenceInAMapping")
}

#[test]
fn testSequenceInMappingStartedBySingleDashLine() -> TestResult {
    replay("testSequenceInMappingStartedBySingleDashLine")
}

#[test]
fn testShortcutKeyUnindentedCollectionException() -> TestResult {
    replay("testShortcutKeyUnindentedCollectionException")
}

#[test]
fn testSinglePairMappingsWithQuotedKeysInMultiLineFlowSequences() -> TestResult {
    replay("testSinglePairMappingsWithQuotedKeysInMultiLineFlowSequences")
}

#[test]
fn testSkipBlankLines() -> TestResult {
    replay("testSkipBlankLines")
}

#[test]
fn testSpacesOnlyLinesInBlockScalarsWithIndentationIndicator() -> TestResult {
    replay("testSpacesOnlyLinesInBlockScalarsWithIndentationIndicator")
}

#[test]
fn testSpecifications() -> TestResult {
    replay("testSpecifications")
}

#[test]
fn testStringBlockWithComments() -> TestResult {
    replay("testStringBlockWithComments")
}

#[test]
fn testTabLedLinesAreMoreIndentedInFoldedBlocks() -> TestResult {
    replay("testTabLedLinesAreMoreIndentedInFoldedBlocks")
}

#[test]
fn testTabsAsIndentationInYaml() -> TestResult {
    replay("testTabsAsIndentationInYaml")
}

#[test]
fn testTabsInBlockScalarHeaders() -> TestResult {
    replay("testTabsInBlockScalarHeaders")
}

#[test]
fn testTagMappingAsScalarKey() -> TestResult {
    replay("testTagMappingAsScalarKey")
}

#[test]
fn testTaggedBlockScalarInNestedList() -> TestResult {
    replay("testTaggedBlockScalarInNestedList")
}

#[test]
fn testTaggedBlockScalarsAsListItems() -> TestResult {
    replay("testTaggedBlockScalarsAsListItems")
}

#[test]
fn testTaggedInlineMapping() -> TestResult {
    replay("testTaggedInlineMapping")
}

#[test]
fn testTaggedTextAsListItem() -> TestResult {
    replay("testTaggedTextAsListItem")
}

#[test]
fn testTaggedValueNestedOnNextLine() -> TestResult {
    replay("testTaggedValueNestedOnNextLine")
}

#[test]
fn testTaggedValueTopLevelAssoc() -> TestResult {
    replay("testTaggedValueTopLevelAssoc")
}

#[test]
fn testTaggedValueTopLevelAssocInline() -> TestResult {
    replay("testTaggedValueTopLevelAssocInline")
}

#[test]
fn testTaggedValueTopLevelList() -> TestResult {
    replay("testTaggedValueTopLevelList")
}

#[test]
fn testTaggedValueTopLevelNull() -> TestResult {
    replay("testTaggedValueTopLevelNull")
}

#[test]
fn testTaggedValueTopLevelNumber() -> TestResult {
    replay("testTaggedValueTopLevelNumber")
}

#[test]
fn testTaggedValueTopLevelOnNextLine() -> TestResult {
    replay("testTaggedValueTopLevelOnNextLine")
}

#[test]
fn testTaggedValueTopLevelString() -> TestResult {
    replay("testTaggedValueTopLevelString")
}

#[test]
fn testTaggedValueWithoutValue() -> TestResult {
    replay("testTaggedValueWithoutValue")
}

#[test]
fn testThrowExceptionIfInvalidAdditionalClosingTagOccurs() -> TestResult {
    replay("testThrowExceptionIfInvalidAdditionalClosingTagOccurs")
}

#[test]
fn testTopLevelNull() -> TestResult {
    replay("testTopLevelNull")
}

#[test]
fn testTopLevelNumber() -> TestResult {
    replay("testTopLevelNumber")
}

#[test]
fn testTrailingBackslashInSingleQuotedMultiLineString() -> TestResult {
    replay("testTrailingBackslashInSingleQuotedMultiLineString")
}

#[test]
fn testTrailingBackslashesBeforeNewlineInQuotedMultiLineString() -> TestResult {
    replay("testTrailingBackslashesBeforeNewlineInQuotedMultiLineString")
}

#[test]
fn testUnindentedCollectionException() -> TestResult {
    replay("testUnindentedCollectionException")
}

#[test]
fn testUnquotedMultilineScalarHandlesCommentsAndBlanks() -> TestResult {
    replay("testUnquotedMultilineScalarHandlesCommentsAndBlanks")
}

#[test]
fn testUnquotedMultilineScalarStartingOnTheKeyLineWithEmptyLines() -> TestResult {
    replay("testUnquotedMultilineScalarStartingOnTheKeyLineWithEmptyLines")
}

#[test]
fn testUnquotedMultilineScalarThrowsOnOrphanedLineAfterComment() -> TestResult {
    replay("testUnquotedMultilineScalarThrowsOnOrphanedLineAfterComment")
}

#[test]
fn testUnquotedMultilineScalarWithBlankLines() -> TestResult {
    replay("testUnquotedMultilineScalarWithBlankLines")
}

#[test]
fn testUnsupportedBuiltInTagWithScalar() -> TestResult {
    replay("testUnsupportedBuiltInTagWithScalar")
}

#[test]
fn testUnsupportedTagWithScalar() -> TestResult {
    replay("testUnsupportedTagWithScalar")
}

#[test]
fn testUppercaseHexadecimalPrefixKeys() -> TestResult {
    replay("testUppercaseHexadecimalPrefixKeys")
}

#[test]
fn testValidTokenSeparation() -> TestResult {
    replay("testValidTokenSeparation")
}

#[test]
fn testWhiteSpaceIsFoldedInMultiLineQuotedString() -> TestResult {
    replay("testWhiteSpaceIsFoldedInMultiLineQuotedString")
}

#[test]
fn testWhitespaceAtEndOfLine() -> TestResult {
    replay("testWhitespaceAtEndOfLine")
}

#[test]
fn testWrappedUnquotedStringWithMultipleSpacesInValue() -> TestResult {
    replay("testWrappedUnquotedStringWithMultipleSpacesInValue")
}

#[test]
fn testWrongPhpConstantSyntax() -> TestResult {
    replay("testWrongPhpConstantSyntax")
}

#[test]
fn testYamlDirective() -> TestResult {
    replay("testYamlDirective")
}

/// Tests with constructed large inputs or a live Unix filesystem precondition.
const BUILT: &[&str] = &[
    "testCanParseVeryLongValue",
    "testParseAcceptsLargeCollectionAliasedManyTimes",
    "testParseHandlesLargeDocumentMarkers",
    "testParseHandlesLargeLeadingComments",
    "testParseHandlesLargeYamlHeaders",
    "testParseNestedBlocksWithHigherMaxNestingLevel",
    "testParseNestedBlocksWithManyBytes",
    "testParseNestedBlocksWithManyEmptyLines",
    "testParseNestedSequencesOnOneLineWithManyCommentLines",
    "testParseNestedSequencesOnOneLineWithManyLines",
    "testParsingNotReadableFilesThrowsException",
];

#[test]
fn every_upstream_test_is_here() {
    let mut here: Vec<&str> = REPLAYED.iter().chain(BUILT).copied().collect();
    here.sort_unstable();
    assert_eq!(replay::names(recording()), here);
}

#[test]
fn testCanParseVeryLongValue() -> TestResult {
    let long_string_with_spaces = "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxx ".repeat(20000);
    let tricky_val = Value::Array(php_array!["x" => long_string_with_spaces.as_str()]);

    let yaml_string = php2rs_rustfony_yaml::dump(&tricky_val, 2, 4, Flags::NONE)?;
    let array_from_yaml = Parser::new().parse(&yaml_string, Flags::NONE)?;

    assert!(same(&tricky_val, &array_from_yaml));
    // the calls: Yaml::dump($trickyVal), then parse($yamlString)
    replay::replay_with(
        recording(),
        "testCanParseVeryLongValue",
        &|index| match index {
            0 => tricky_val.clone(),
            _ => Value::String(yaml_string.clone()),
        },
    )
}

#[test]
fn testParseHandlesLargeYamlHeaders() -> TestResult {
    let yaml = format!("%YAML:{}\nfoo: bar\n", "1".repeat(100_000));
    replay::replay_with(recording(), "testParseHandlesLargeYamlHeaders", &|_| {
        Value::from(yaml.as_str())
    })
}

#[test]
fn testParseHandlesLargeLeadingComments() -> TestResult {
    let yaml = format!("#{}\nfoo: bar\n", "comment".repeat(20000));
    replay::replay_with(recording(), "testParseHandlesLargeLeadingComments", &|_| {
        Value::from(yaml.as_str())
    })
}

#[test]
fn testParseHandlesLargeDocumentMarkers() -> TestResult {
    let yaml = format!("--- # {}\nfoo: bar\n...   ", "header".repeat(20000));
    replay::replay_with(recording(), "testParseHandlesLargeDocumentMarkers", &|_| {
        Value::from(yaml.as_str())
    })
}

/// `serialize(new MemoryUsageRecorder())`. Upstream's object notes PHP's
/// memory usage when it wakes up; here only the parsed data is compared.
fn memory_usage_recorder() -> String {
    let class = replay::MEMORY_USAGE_RECORDER;
    format!("O:{}:\"{class}\":0:{{}}", class.len())
}

/// `$data[$key]`, `depth` times.
fn descend(
    mut data: Value,
    key: &Key,
    depth: usize,
) -> Result<Value, Box<dyn std::error::Error + Send + Sync>> {
    for level in 0..depth {
        data = data
            .as_array()
            .and_then(|array| array.get(key))
            .cloned()
            .ok_or_else(|| format!("no item at level {level}"))?;
    }
    Ok(data)
}

fn item(data: &Value, key: &str) -> Option<Value> {
    data.as_array()?.get(&Key::from(key)).cloned()
}

/// A parser that may create the classes of the upstream tests.
fn parser() -> Parser {
    Parser::with_environment(replay::environment())
}

fn assert_memory_usage_recorder(data: Option<&Value>) {
    assert!(
        matches!(data, Some(Value::Object(object)) if object.class().ends_with("MemoryUsageRecorder")),
        "{data:?}"
    );
}

/// The 100 nested `k` mappings of the upstream tests.
fn nested_mappings() -> String {
    let mut yaml = String::new();
    for i in 0..100 {
        yaml.push_str(&" ".repeat(i));
        yaml.push_str("k:\n");
    }
    yaml
}

/// Replays `test`, whose rows have one call each, with the inputs `yaml`.
fn replay_built(test: &str, yaml: &[&str]) -> TestResult {
    let row = Cell::new(0);
    replay::replay_with(recording(), test, &|_| {
        Value::from(yaml[row.replace(row.get() + 1)])
    })
}

#[test]
fn testParseAcceptsLargeCollectionAliasedManyTimes() -> TestResult {
    let items: Vec<String> = (1..=500).map(|i| format!("item{i}")).collect();
    let mut yaml = format!("defaults: &defaults [{}]\n", items.join(", "));
    for i in 0..128 {
        writeln!(yaml, "a{i}: *defaults")?;
    }

    let result = Parser::new().parse(yaml.as_bytes(), Flags::NONE)?;

    let last = item(&result, "a127").ok_or("no last alias")?;
    assert_eq!(last.as_array().map(PhpArray::len), Some(500));
    replay("testParseAcceptsLargeCollectionAliasedManyTimes")
}

#[test]
fn testParseNestedBlocksWithManyEmptyLines() -> TestResult {
    let indent = " ".repeat(100);
    let yaml = format!(
        "{}{indent}a: 1\n{}\n{indent}b: !php/object {}",
        nested_mappings(),
        "\n#".repeat(10000),
        memory_usage_recorder()
    );

    let data = parser().parse(yaml.as_bytes(), Flags::PARSE_OBJECT)?;

    let data = descend(data, &Key::from("k"), 100)?;
    assert_eq!(item(&data, "a"), Some(Value::Int(1)));
    assert_memory_usage_recorder(item(&data, "b").as_ref());
    replay("testParseNestedBlocksWithManyEmptyLines")
}

#[test]
fn testParseNestedSequencesOnOneLineWithManyCommentLines() -> TestResult {
    let yaml = format!(
        "{}!php/object {}{}",
        "- ".repeat(100),
        memory_usage_recorder(),
        "\n#".repeat(10000)
    );

    let data = parser().parse(yaml.as_bytes(), Flags::PARSE_OBJECT)?;

    assert_memory_usage_recorder(Some(&descend(data, &Key::from(0), 100)?));
    replay("testParseNestedSequencesOnOneLineWithManyCommentLines")
}

/// On a thread with a larger stack: a debug build needs more than a test
/// thread's 2 MiB for 256 levels.
#[test]
fn testParseNestedBlocksWithHigherMaxNestingLevel() -> TestResult {
    std::thread::Builder::new()
        .stack_size(16 * 1024 * 1024)
        .spawn(parse_nested_blocks_with_higher_max_nesting_level)?
        .join()
        .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
}

fn parse_nested_blocks_with_higher_max_nesting_level() -> TestResult {
    let yaml = format!(
        "{}!php/object {}{}",
        "- ".repeat(255),
        memory_usage_recorder(),
        format!("\n#{}", "-".repeat(200)).repeat(1000)
    );

    let data = parser()
        .with_limits(256, 128)?
        .parse(yaml.as_bytes(), Flags::PARSE_OBJECT)?;

    assert_memory_usage_recorder(Some(&descend(data, &Key::from(0), 255)?));
    replay_built("testParseNestedBlocksWithHigherMaxNestingLevel", &[&yaml])
}

#[test]
fn testParseNestedBlocksWithManyBytes() -> TestResult {
    let mut rows = Vec::new();
    // provideNestedBlocksWithManyBytes(): many lines, long lines
    for (lines, length) in [(10000, 1), (2, 500_000)] {
        let indent = " ".repeat(100);
        let text = "x".repeat(length);
        let mut yaml = nested_mappings();
        for i in 0..lines {
            writeln!(yaml, "{indent}a{i}: {text}")?;
        }
        write!(yaml, "{indent}b: !php/object {}", memory_usage_recorder())?;

        let data = parser().parse(yaml.as_bytes(), Flags::PARSE_OBJECT)?;

        let data = descend(data, &Key::from("k"), 100)?;
        assert_eq!(
            item(&data, &format!("a{}", lines - 1)),
            Some(Value::from(text.as_str()))
        );
        assert_memory_usage_recorder(item(&data, "b").as_ref());
        rows.push(yaml);
    }
    replay_built("testParseNestedBlocksWithManyBytes", &[&rows[0], &rows[1]])
}

#[test]
fn testParseNestedSequencesOnOneLineWithManyLines() -> TestResult {
    let indent = " ".repeat(200);
    let mut yaml = format!("{}a0: 0\n", "- ".repeat(100));
    for i in 1..10000 {
        writeln!(yaml, "{indent}a{i}: {i}")?;
    }
    write!(yaml, "{indent}b: !php/object {}", memory_usage_recorder())?;

    let data = parser().parse(yaml.as_bytes(), Flags::PARSE_OBJECT)?;

    let data = descend(data, &Key::from(0), 100)?;
    assert_eq!(item(&data, "a9999"), Some(Value::Int(9999)));
    assert_memory_usage_recorder(item(&data, "b").as_ref());
    replay_built("testParseNestedSequencesOnOneLineWithManyLines", &[&yaml])
}

#[test]
fn testBlockScalarAsRootNode() -> TestResult {
    replay("testBlockScalarAsRootNode")
}

#[test]
fn testBlockScalarAsRootNodeFollowedByContent() -> TestResult {
    replay("testBlockScalarAsRootNodeFollowedByContent")
}

#[test]
fn testEmptyBlockScalarAsRootNodeFollowedByContent() -> TestResult {
    replay("testEmptyBlockScalarAsRootNodeFollowedByContent")
}

#[test]
fn testInvalidBinaryBlockScalarAsRootNode() -> TestResult {
    replay("testInvalidBinaryBlockScalarAsRootNode")
}

#[test]
fn testCustomTagOnBlockScalarRequiresCustomTagsFlag() -> TestResult {
    replay("testCustomTagOnBlockScalarRequiresCustomTagsFlag")
}

#[test]
fn testCoreTagsOnBlockScalarsResolveLikeOnInlineScalars() -> TestResult {
    replay("testCoreTagsOnBlockScalarsResolveLikeOnInlineScalars")
}

#[test]
fn testInvalidCoreTagValueOnBlockScalar() -> TestResult {
    replay("testInvalidCoreTagValueOnBlockScalar")
}

#[test]
fn testUnsupportedBuiltInTagOnBlockScalar() -> TestResult {
    replay("testUnsupportedBuiltInTagOnBlockScalar")
}

#[test]
fn testNonBreakingSpaceIsNotAWhitespaceSeparator() -> TestResult {
    replay("testNonBreakingSpaceIsNotAWhitespaceSeparator")
}

#[test]
fn testParseUnterminatedQuotedStringException() -> TestResult {
    replay("testParseUnterminatedQuotedStringException")
}

#[test]
fn testAnchorOnTheFirstLineOfAMergedBlock() -> TestResult {
    replay("testAnchorOnTheFirstLineOfAMergedBlock")
}

#[test]
fn testAnchorOnTheFirstLineOfANestedBlock() -> TestResult {
    replay("testAnchorOnTheFirstLineOfANestedBlock")
}

#[test]
fn testAnchorOnTheFirstLineOfANestedBlockInASequence() -> TestResult {
    replay("testAnchorOnTheFirstLineOfANestedBlockInASequence")
}

#[test]
fn testCircularReferenceToTheAnchorOfANestedBlock() -> TestResult {
    replay("testCircularReferenceToTheAnchorOfANestedBlock")
}

#[test]
fn testColonInACommentIsNotAMappingIndicator() -> TestResult {
    replay("testColonInACommentIsNotAMappingIndicator")
}

#[test]
fn testErrorLineAfterTheAnchorOfANestedBlock() -> TestResult {
    replay("testErrorLineAfterTheAnchorOfANestedBlock")
}

#[test]
fn testIndentedDocument() -> TestResult {
    replay("testIndentedDocument")
}

#[test]
fn testInvalidIndentedDocument() -> TestResult {
    replay("testInvalidIndentedDocument")
}

#[test]
fn testKeyThatStartsWithAnAmpersandInANestedBlock() -> TestResult {
    replay("testKeyThatStartsWithAnAmpersandInANestedBlock")
}

#[test]
fn testLessIndentedLineAfterTheContentOfAnAnchoredBlock() -> TestResult {
    replay("testLessIndentedLineAfterTheContentOfAnAnchoredBlock")
}

#[test]
fn testParseFlowCollectionFollowedByATab() -> TestResult {
    replay("testParseFlowCollectionFollowedByATab")
}

#[test]
fn testParseMultiLineStringWithIndentedLines() -> TestResult {
    replay("testParseMultiLineStringWithIndentedLines")
}

#[test]
fn testParseTaggedMultiLineQuotedString() -> TestResult {
    replay("testParseTaggedMultiLineQuotedString")
}

#[test]
fn testParseTaggedQuotedString() -> TestResult {
    replay("testParseTaggedQuotedString")
}

#[test]
fn testQuotedScalarFollowedByComments() -> TestResult {
    replay("testQuotedScalarFollowedByComments")
}

#[test]
fn testQuotedScalarFollowedByUnexpectedCharacters() -> TestResult {
    replay("testQuotedScalarFollowedByUnexpectedCharacters")
}
