//! Port of Symfony\Component\Routing\Tests\Matcher\CompiledUrlMatcherTest.php
//! on [`CompiledUrlMatcher`]: the class extends `UrlMatcherTest` upstream,
//! whose tests run here from `url_matcher/mod.rs`, with a matcher built
//! from [`CompiledUrlMatcherDumper::get_compiled_routes`].
//!
//! Symfony source copyright (c) Fabien Potencier; distributed under MIT.
//!
//! Upstream: symfony/routing Tests/Matcher/CompiledUrlMatcherTest.php

use php2rs_compatibility_tools::value::PhpArray;
use php2rs_rustfony_routing::compiled_url_matcher::CompiledUrlMatcher;
use php2rs_rustfony_routing::compiled_url_matcher_dumper::CompiledUrlMatcherDumper;
use php2rs_rustfony_routing::exception::Error;
use php2rs_rustfony_routing::redirectable_url_matcher::RedirectableUrlMatcherInterface;
use php2rs_rustfony_routing::request_context::RequestContext;
use php2rs_rustfony_routing::route::{Arguments, Route};
use php2rs_rustfony_routing::route_collection::RouteCollection;
use php2rs_rustfony_routing::url_matcher::UrlMatcher;
use symfony_http_foundation::request::Request;
use url_matcher::{Matcher, TestResult};

use crate::url_matcher;

impl<R: RedirectableUrlMatcherInterface> Matcher for CompiledUrlMatcher<R> {
    fn match_path(&self, pathinfo: &[u8]) -> Result<PhpArray, Error> {
        Self::match_path(self, pathinfo)
    }

    fn match_request(&self, request: &mut Request) -> Result<PhpArray, Error> {
        Self::match_request(self, request)
    }

    fn context(&self) -> &RequestContext {
        Self::context(self)
    }
}

/// A matcher whose dumper failed (a condition that does not parse, a
/// route that does not compile): each match throws the dumper's error, as `getUrlMatcher()` does upstream.
struct Failed(Error, RequestContext);

impl Matcher for Failed {
    fn match_path(&self, _: &[u8]) -> Result<PhpArray, Error> {
        Err(self.0.clone())
    }

    fn match_request(&self, _: &mut Request) -> Result<PhpArray, Error> {
        Err(self.0.clone())
    }

    fn context(&self) -> &RequestContext {
        &self.1
    }
}

/// `getUrlMatcher($routes, $context)`.
fn get_url_matcher(routes: RouteCollection, context: Option<RequestContext>) -> Box<dyn Matcher> {
    let context = context.unwrap_or_default();
    match CompiledUrlMatcherDumper::new(routes).get_compiled_routes() {
        Ok(compiled) => Box::new(CompiledUrlMatcher::new(compiled, context)),
        Err(e) => Box::new(Failed(e, context)),
    }
}

#[test]
fn testStaticHostIsCaseInsensitive() -> TestResult {
    let mut collection = RouteCollection::new();
    collection.add(
        "static_host_route",
        Route::with(
            "/test",
            Arguments {
                host: "API.example.com".into(),
                ..Arguments::default()
            },
        )?,
        0,
    );

    let context = RequestContext::new(
        "/test",
        "GET",
        "api.example.com",
        "http",
        80,
        443,
        "/",
        "",
        None,
    );
    let matcher = UrlMatcher::new(collection.clone(), context.clone());

    let result = matcher.match_path(b"/test")?;
    url_matcher::assert_equals(&[("_route", "static_host_route")], &only_route(&result));

    let dumper = CompiledUrlMatcherDumper::new(collection);
    let compiled_routes = dumper.get_compiled_routes()?;

    let compiled_matcher = CompiledUrlMatcher::new(compiled_routes, context);

    let result = compiled_matcher.match_path(b"/test")?;
    url_matcher::assert_equals(&[("_route", "static_host_route")], &only_route(&result));
    Ok(())
}

/// `$result['_route']`, alone.
fn only_route(result: &PhpArray) -> PhpArray {
    let mut only = PhpArray::new();
    if let Some(route) = url_matcher::at(result, "_route") {
        only.insert(
            php2rs_compatibility_tools::value::Key::from_bytes(b"_route"),
            route.clone(),
        );
    }
    only
}

#[test]
fn testZero() -> TestResult {
    url_matcher::testZero(get_url_matcher)
}

#[test]
fn testNoMethodSoAllowed() -> TestResult {
    url_matcher::testNoMethodSoAllowed(get_url_matcher)
}

#[test]
fn testMethodNotAllowed() -> TestResult {
    url_matcher::testMethodNotAllowed(get_url_matcher)
}

#[test]
fn testMatchRequestHonorsTheRequestsMethodOverTheStaticContext() -> TestResult {
    url_matcher::testMatchRequestHonorsTheRequestsMethodOverTheStaticContext(get_url_matcher)
}

#[test]
fn testMatchRequestRestoresTheContextAfterwards() -> TestResult {
    url_matcher::testMatchRequestRestoresTheContextAfterwards(get_url_matcher)
}

#[test]
fn testMethodNotAllowedOnRoot() -> TestResult {
    url_matcher::testMethodNotAllowedOnRoot(get_url_matcher)
}

#[test]
fn testHeadAllowedWhenRequirementContainsGet() -> TestResult {
    url_matcher::testHeadAllowedWhenRequirementContainsGet(get_url_matcher)
}

#[test]
fn testHeadAllowedWhenRequirementContainsHead() -> TestResult {
    url_matcher::testHeadAllowedWhenRequirementContainsHead(get_url_matcher)
}

#[test]
fn testMethodNotAllowedAggregatesAllowedMethods() -> TestResult {
    url_matcher::testMethodNotAllowedAggregatesAllowedMethods(get_url_matcher)
}

#[test]
fn testPatternMatchAndParameterReturn() -> TestResult {
    url_matcher::testPatternMatchAndParameterReturn(get_url_matcher)
}

#[test]
fn testDefaultsAreMerged() -> TestResult {
    url_matcher::testDefaultsAreMerged(get_url_matcher)
}

#[test]
fn testMethodIsIgnoredIfNoMethodGiven() -> TestResult {
    url_matcher::testMethodIsIgnoredIfNoMethodGiven(get_url_matcher)
}

#[test]
fn testRouteWithOptionalVariableAsFirstSegment() -> TestResult {
    url_matcher::testRouteWithOptionalVariableAsFirstSegment(get_url_matcher)
}

#[test]
fn testRouteWithOnlyOptionalVariables() -> TestResult {
    url_matcher::testRouteWithOnlyOptionalVariables(get_url_matcher)
}

#[test]
fn testRouteWithOnlyOptionalVariablesCannotSkipTheFirstOne() -> TestResult {
    url_matcher::testRouteWithOnlyOptionalVariablesCannotSkipTheFirstOne(get_url_matcher)
}

#[test]
fn testMatchWithPrefixes() -> TestResult {
    url_matcher::testMatchWithPrefixes(get_url_matcher)
}

#[test]
fn testMatchWithDynamicPrefix() -> TestResult {
    url_matcher::testMatchWithDynamicPrefix(get_url_matcher)
}

#[test]
fn testMatchSpecialRouteName() -> TestResult {
    url_matcher::testMatchSpecialRouteName(get_url_matcher)
}

#[test]
fn testMatchImportantVariable() -> TestResult {
    url_matcher::testMatchImportantVariable(get_url_matcher)
}

#[test]
fn testShortPathDoesNotMatchImportantVariable() -> TestResult {
    url_matcher::testShortPathDoesNotMatchImportantVariable(get_url_matcher)
}

#[test]
fn testLocalizedRouteWithImportantLocaleOnlyMatchesItsLocale() -> TestResult {
    url_matcher::testLocalizedRouteWithImportantLocaleOnlyMatchesItsLocale(get_url_matcher)
}

#[test]
fn testTrailingEncodedNewlineIsNotOverlooked() -> TestResult {
    url_matcher::testTrailingEncodedNewlineIsNotOverlooked(get_url_matcher)
}

#[test]
fn testMatchNonAlpha() -> TestResult {
    url_matcher::testMatchNonAlpha(get_url_matcher)
}

#[test]
fn testMatchWithDotMetacharacterInRequirements() -> TestResult {
    url_matcher::testMatchWithDotMetacharacterInRequirements(get_url_matcher)
}

#[test]
fn testMatchOverriddenRoute() -> TestResult {
    url_matcher::testMatchOverriddenRoute(get_url_matcher)
}

#[test]
fn testMatchRegression() -> TestResult {
    url_matcher::testMatchRegression(get_url_matcher)
}

#[test]
fn testMultipleParams() -> TestResult {
    url_matcher::testMultipleParams(get_url_matcher)
}

#[test]
fn testDefaultRequirementForOptionalVariables() -> TestResult {
    url_matcher::testDefaultRequirementForOptionalVariables(get_url_matcher)
}

#[test]
fn testMatchingIsEager() -> TestResult {
    url_matcher::testMatchingIsEager(get_url_matcher)
}

#[test]
fn testAdjacentVariables() -> TestResult {
    url_matcher::testAdjacentVariables(get_url_matcher)
}

#[test]
fn testOptionalVariableWithNoRealSeparator() -> TestResult {
    url_matcher::testOptionalVariableWithNoRealSeparator(get_url_matcher)
}

#[test]
fn testRequiredVariableWithNoRealSeparator() -> TestResult {
    url_matcher::testRequiredVariableWithNoRealSeparator(get_url_matcher)
}

#[test]
fn testDefaultRequirementOfVariable() -> TestResult {
    url_matcher::testDefaultRequirementOfVariable(get_url_matcher)
}

#[test]
fn testDefaultRequirementOfVariableDisallowsSlash() -> TestResult {
    url_matcher::testDefaultRequirementOfVariableDisallowsSlash(get_url_matcher)
}

#[test]
fn testDefaultRequirementOfVariableDisallowsNextSeparator() -> TestResult {
    url_matcher::testDefaultRequirementOfVariableDisallowsNextSeparator(get_url_matcher)
}

#[test]
fn testDotSegmentsDoNotMatch() -> TestResult {
    url_matcher::testDotSegmentsDoNotMatch(get_url_matcher)
}

#[test]
fn testDotsThatAreNotDotSegmentsMatch() -> TestResult {
    url_matcher::testDotsThatAreNotDotSegmentsMatch(get_url_matcher)
}

#[test]
fn testMissingTrailingSlash() -> TestResult {
    url_matcher::testMissingTrailingSlash(get_url_matcher)
}

#[test]
fn testExtraTrailingSlash() -> TestResult {
    url_matcher::testExtraTrailingSlash(get_url_matcher)
}

#[test]
fn testMissingTrailingSlashForNonSafeMethod() -> TestResult {
    url_matcher::testMissingTrailingSlashForNonSafeMethod(get_url_matcher)
}

#[test]
fn testExtraTrailingSlashForNonSafeMethod() -> TestResult {
    url_matcher::testExtraTrailingSlashForNonSafeMethod(get_url_matcher)
}

#[test]
fn testMoreThanOneTrailingSlash() -> TestResult {
    url_matcher::testMoreThanOneTrailingSlash(get_url_matcher)
}

#[test]
fn testMoreThanOneTrailingSlashWithCatchAllRoute() -> TestResult {
    url_matcher::testMoreThanOneTrailingSlashWithCatchAllRoute(get_url_matcher)
}

#[test]
fn testMoreThanOneTrailingSlashWithRootRouteAfterCatchAllRoute() -> TestResult {
    url_matcher::testMoreThanOneTrailingSlashWithRootRouteAfterCatchAllRoute(get_url_matcher)
}

#[test]
fn testSchemeRequirement() -> TestResult {
    url_matcher::testSchemeRequirement(get_url_matcher)
}

#[test]
fn testSchemeRequirementForNonSafeMethod() -> TestResult {
    url_matcher::testSchemeRequirementForNonSafeMethod(get_url_matcher)
}

#[test]
fn testCondition() -> TestResult {
    url_matcher::testCondition(get_url_matcher)
}

#[test]
fn testConstantCondition() -> TestResult {
    url_matcher::testConstantCondition(get_url_matcher)
}

#[test]
fn testZeroCondition() -> TestResult {
    url_matcher::testZeroCondition(get_url_matcher)
}

#[test]
fn testZeroConditionNextToOtherConditions() -> TestResult {
    url_matcher::testZeroConditionNextToOtherConditions(get_url_matcher)
}

#[test]
fn testRequestCondition() -> TestResult {
    url_matcher::testRequestCondition(get_url_matcher)
}

#[test]
fn testRouteParametersCondition() -> TestResult {
    url_matcher::testRouteParametersCondition(get_url_matcher)
}

#[test]
fn testSiblingRoutes() -> TestResult {
    url_matcher::testSiblingRoutes(get_url_matcher)
}

#[test]
fn testSamePathWithDifferentScheme() -> TestResult {
    url_matcher::testSamePathWithDifferentScheme(get_url_matcher)
}

#[test]
fn testDecodeOnce() -> TestResult {
    url_matcher::testDecodeOnce(get_url_matcher)
}

#[test]
fn testCannotRelyOnPrefix() -> TestResult {
    url_matcher::testCannotRelyOnPrefix(get_url_matcher)
}

#[test]
fn testWithHost() -> TestResult {
    url_matcher::testWithHost(get_url_matcher)
}

#[test]
fn testWithHostOnRouteCollection() -> TestResult {
    url_matcher::testWithHostOnRouteCollection(get_url_matcher)
}

#[test]
fn testVariationInTrailingSlashWithHosts() -> TestResult {
    url_matcher::testVariationInTrailingSlashWithHosts(get_url_matcher)
}

#[test]
fn testVariationInTrailingSlashWithHostsInReverse() -> TestResult {
    url_matcher::testVariationInTrailingSlashWithHostsInReverse(get_url_matcher)
}

#[test]
fn testVariationInTrailingSlashWithHostsAndVariable() -> TestResult {
    url_matcher::testVariationInTrailingSlashWithHostsAndVariable(get_url_matcher)
}

#[test]
fn testVariationInTrailingSlashWithHostsAndVariableInReverse() -> TestResult {
    url_matcher::testVariationInTrailingSlashWithHostsAndVariableInReverse(get_url_matcher)
}

#[test]
fn testVariationInTrailingSlashWithMethods() -> TestResult {
    url_matcher::testVariationInTrailingSlashWithMethods(get_url_matcher)
}

#[test]
fn testVariationInTrailingSlashWithMethodsInReverse() -> TestResult {
    url_matcher::testVariationInTrailingSlashWithMethodsInReverse(get_url_matcher)
}

#[test]
fn testVariableVariationInTrailingSlashWithMethods() -> TestResult {
    url_matcher::testVariableVariationInTrailingSlashWithMethods(get_url_matcher)
}

#[test]
fn testVariableVariationInTrailingSlashWithMethodsInReverse() -> TestResult {
    url_matcher::testVariableVariationInTrailingSlashWithMethodsInReverse(get_url_matcher)
}

#[test]
fn testMixOfStaticAndVariableVariationInTrailingSlashWithHosts() -> TestResult {
    url_matcher::testMixOfStaticAndVariableVariationInTrailingSlashWithHosts(get_url_matcher)
}

#[test]
fn testMixOfStaticAndVariableVariationInTrailingSlashWithMethods() -> TestResult {
    url_matcher::testMixOfStaticAndVariableVariationInTrailingSlashWithMethods(get_url_matcher)
}

#[test]
fn testWithOutHostHostDoesNotMatch() -> TestResult {
    url_matcher::testWithOutHostHostDoesNotMatch(get_url_matcher)
}

#[test]
fn testPathIsCaseSensitive() -> TestResult {
    url_matcher::testPathIsCaseSensitive(get_url_matcher)
}

#[test]
fn testHostIsCaseInsensitive() -> TestResult {
    url_matcher::testHostIsCaseInsensitive(get_url_matcher)
}

#[test]
fn testNoConfiguration() -> TestResult {
    url_matcher::testNoConfiguration(get_url_matcher)
}

#[test]
fn testNestedCollections() -> TestResult {
    url_matcher::testNestedCollections(get_url_matcher)
}

#[test]
fn testSchemeAndMethodMismatch() -> TestResult {
    url_matcher::testSchemeAndMethodMismatch(get_url_matcher)
}

#[test]
fn testUnicodeRoute() -> TestResult {
    url_matcher::testUnicodeRoute(get_url_matcher)
}

#[test]
fn testRequirementWithCapturingGroup() -> TestResult {
    url_matcher::testRequirementWithCapturingGroup(get_url_matcher)
}

#[test]
fn testDotAllWithCatchAll() -> TestResult {
    url_matcher::testDotAllWithCatchAll(get_url_matcher)
}

#[test]
fn testHostPattern() -> TestResult {
    url_matcher::testHostPattern(get_url_matcher)
}

#[test]
fn testUtf8Prefix() -> TestResult {
    url_matcher::testUtf8Prefix(get_url_matcher)
}

#[test]
fn testUtf8AndMethodMatching() -> TestResult {
    url_matcher::testUtf8AndMethodMatching(get_url_matcher)
}

#[test]
fn testHostWithDot() -> TestResult {
    url_matcher::testHostWithDot(get_url_matcher)
}

#[test]
fn testHostVariableMatchingDotsKeepsTheOrderOfRoutes() -> TestResult {
    url_matcher::testHostVariableMatchingDotsKeepsTheOrderOfRoutes(get_url_matcher)
}

#[test]
fn testHostVariableSharingItsLabelKeepsTheOrderOfRoutes() -> TestResult {
    url_matcher::testHostVariableSharingItsLabelKeepsTheOrderOfRoutes(get_url_matcher)
}

#[test]
fn testVariableWithVariableLengthRequirementKeepsTheOrderOfRoutes() -> TestResult {
    url_matcher::testVariableWithVariableLengthRequirementKeepsTheOrderOfRoutes(get_url_matcher)
}

#[test]
fn testVariableWithVariableLengthRequirementKeepsTheCompiledRegexpValid() -> TestResult {
    url_matcher::testVariableWithVariableLengthRequirementKeepsTheCompiledRegexpValid(
        get_url_matcher,
    )
}

#[test]
fn testHostVariableDoesNotMatchThePath() -> TestResult {
    url_matcher::testHostVariableDoesNotMatchThePath(get_url_matcher)
}

#[test]
fn testHostVariableWithPermissiveRequirementDoesNotMatchThePath() -> TestResult {
    url_matcher::testHostVariableWithPermissiveRequirementDoesNotMatchThePath(get_url_matcher)
}

#[test]
fn testHostVariableWithPermissiveRequirementMatchesTheHostOnly() -> TestResult {
    url_matcher::testHostVariableWithPermissiveRequirementMatchesTheHostOnly(get_url_matcher)
}

#[test]
fn testHostVariableWithNamedGroupInRequirementDoesNotMatchThePath() -> TestResult {
    url_matcher::testHostVariableWithNamedGroupInRequirementDoesNotMatchThePath(get_url_matcher)
}

#[test]
fn testStaticRouteWithHostVariableDoesNotMatchThePath() -> TestResult {
    url_matcher::testStaticRouteWithHostVariableDoesNotMatchThePath(get_url_matcher)
}

#[test]
fn testHostVariableNamedRouteDoesNotMatchThePath() -> TestResult {
    url_matcher::testHostVariableNamedRouteDoesNotMatchThePath(get_url_matcher)
}

#[test]
fn testRouteVariableDoesNotReplaceTheRouteName() -> TestResult {
    url_matcher::testRouteVariableDoesNotReplaceTheRouteName(get_url_matcher)
}

#[test]
fn testNamedGroupsInRequirements() -> TestResult {
    url_matcher::testNamedGroupsInRequirements(get_url_matcher)
}

#[test]
fn testVariableInHostAndPathTakesTheValueOfTheHost() -> TestResult {
    url_matcher::testVariableInHostAndPathTakesTheValueOfTheHost(get_url_matcher)
}

#[test]
fn testSlashVariant() -> TestResult {
    url_matcher::testSlashVariant(get_url_matcher)
}

#[test]
fn testSlashVariant2() -> TestResult {
    url_matcher::testSlashVariant2(get_url_matcher)
}

#[test]
fn testSlashWithVerb() -> TestResult {
    url_matcher::testSlashWithVerb(get_url_matcher)
}

#[test]
fn testSlashAndVerbPrecedence() -> TestResult {
    url_matcher::testSlashAndVerbPrecedence(get_url_matcher)
}

#[test]
fn testGreedyTrailingRequirement() -> TestResult {
    url_matcher::testGreedyTrailingRequirement(get_url_matcher)
}

#[test]
fn testGreedyTrailingRequirementAfterNamedGroup() -> TestResult {
    url_matcher::testGreedyTrailingRequirementAfterNamedGroup(get_url_matcher)
}

#[test]
fn testTrailingRequirementWithDefault() -> TestResult {
    url_matcher::testTrailingRequirementWithDefault(get_url_matcher)
}

#[test]
fn testTrailingRequirementWithDefaultA() -> TestResult {
    url_matcher::testTrailingRequirementWithDefaultA(get_url_matcher)
}

#[test]
fn testTrailingRequirementWithDefaultB() -> TestResult {
    url_matcher::testTrailingRequirementWithDefaultB(get_url_matcher)
}

#[test]
fn testRestrictiveTrailingRequirementWithStaticRouteAfter() -> TestResult {
    url_matcher::testRestrictiveTrailingRequirementWithStaticRouteAfter(get_url_matcher)
}

#[test]
fn testUtf8VarName() -> TestResult {
    url_matcher::testUtf8VarName(get_url_matcher)
}

#[test]
fn testParameterWithRequirementWithDefault() -> TestResult {
    url_matcher::testParameterWithRequirementWithDefault(get_url_matcher)
}

#[test]
fn testMapping() -> TestResult {
    url_matcher::testMapping(get_url_matcher)
}

#[test]
fn testMappingwithAlias() -> TestResult {
    url_matcher::testMappingwithAlias(get_url_matcher)
}

#[test]
fn testMoreThanOneTrailingSlashWithTrailingVar() -> TestResult {
    url_matcher::testMoreThanOneTrailingSlashWithTrailingVar(get_url_matcher)
}

#[test]
fn testMoreThanOneTrailingSlashWithSeveralTrailingVars() -> TestResult {
    url_matcher::testMoreThanOneTrailingSlashWithSeveralTrailingVars(get_url_matcher)
}

#[test]
fn testMoreThanOneTrailingSlashWithEmptiableTrailingVar() -> TestResult {
    url_matcher::testMoreThanOneTrailingSlashWithEmptiableTrailingVar(get_url_matcher)
}

#[test]
fn testTrailingSlashRouteWithEmptiableTrailingVarAfterAStaticPart() -> TestResult {
    url_matcher::testTrailingSlashRouteWithEmptiableTrailingVarAfterAStaticPart(get_url_matcher)
}
