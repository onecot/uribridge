import Foundation

var failures = 0
func expect(_ condition: @autoclosure () -> Bool, _ message: String) {
    if !condition() { failures += 1; fputs("FAIL: \(message)\n", stderr) }
}
func route(_ url: String, _ rule: RoutingRule, browser: String = "Safari", strip: [String]? = nil, source: String? = nil) -> RouteResult {
    resolveRoute(rawURLString: url, sourceAppBundleId: source, config: BridgeConfig(defaultBrowser: browser, stripParams: strip, rules: [rule]))
}

@main
struct RouterTests {
    static func main() throws {
let legacyJSON = #"{"defaultBrowser":"Safari","idleExitSeconds":1.5,"rules":[{"host":"www.zotero.org","pathPrefix":"/open","allowedScheme":"zotero","targetBundleId":"org.zotero.zotero"},{"host":"obsidian.md","pathPrefix":"/open","allowedScheme":"obsidian","targetBundleId":"md.obsidian"}]}"#
let legacy = try JSONDecoder().decode(BridgeConfig.self, from: Data(legacyJSON.utf8))
expect(legacy.rules.count == 2, "legacy rules decode")
expect(legacy.rules[0].match?.fragmentScheme == "zotero", "legacy allowedScheme maps to fragmentScheme")
let zotero = resolveRoute(rawURLString: "https://www.zotero.org/open#zotero://open-pdf/library/items/5TUXH53C?page=5", config: legacy)
expect(zotero.urlString == "zotero://open-pdf/library/items/5TUXH53C?page=5", "legacy Zotero deep link is extracted verbatim")
let obsidian = resolveRoute(rawURLString: "https://obsidian.md/open#obsidian://open?vault=Obsidian&file=ML%20Concepts/AdaBoost%20%28draft%29%23How%20it%20works", config: legacy)
expect(obsidian.urlString == "obsidian://open?vault=Obsidian&file=ML%20Concepts/AdaBoost%20%28draft%29%23How%20it%20works", "Obsidian percent escapes survive extraction")

let exact = RoutingRule(match: MatchCriteria(host: "example.com"), openWith: "Chrome")
expect(route("https://EXAMPLE.com/a", exact).targetBundleId == "com.google.Chrome", "exact host matches case insensitively")
expect(route("https://sub.example.com/a", exact).targetBundleId == "com.apple.Safari", "exact host does not match subdomain")
let wildcard = RoutingRule(match: MatchCriteria(host: "*.github.com"), openWith: "Chrome")
expect(route("https://github.com/x", wildcard).targetBundleId == "com.apple.Safari", "wildcard host excludes apex")
expect(route("https://sub.github.com/x", wildcard).targetBundleId == "com.google.Chrome", "wildcard host matches subdomain")
expect(route("https://a.b.github.com/x", wildcard).targetBundleId == "com.google.Chrome", "wildcard host matches nested subdomain")
let hosts = RoutingRule(match: MatchCriteria(hosts: ["one.test", "two.test"]), openWith: "Chrome")
expect(route("https://two.test/", hosts).targetBundleId == "com.google.Chrome" && route("https://no.test/", hosts).targetBundleId == "com.apple.Safari", "hosts array")
let prefix = RoutingRule(match: MatchCriteria(host: "example.com", pathPrefix: "/docs"), openWith: "Chrome")
expect(route("https://example.com/docs", prefix).targetBundleId == "com.google.Chrome", "pathPrefix matches exact path")
expect(route("https://example.com/docs/page", prefix).targetBundleId == "com.google.Chrome", "pathPrefix matches child path")
expect(route("https://example.com/docsite", prefix).targetBundleId == "com.apple.Safari", "pathPrefix does not match partial segment")
let pathRegex = RoutingRule(match: MatchCriteria(pathRegex: "^/tickets/[0-9]+$"), openWith: "Chrome")
expect(route("https://example.com/tickets/42", pathRegex).targetBundleId == "com.google.Chrome", "pathRegex")
let urlRegex = RoutingRule(match: MatchCriteria(urlRegex: "^https://example\\.com/"), openWith: "Chrome")
expect(route("https://example.com/a", urlRegex).targetBundleId == "com.google.Chrome", "urlRegex")
let scheme = RoutingRule(match: MatchCriteria(scheme: "mailto"), openWith: "Mail")
expect(route("mailto:hello@example.com", scheme).targetBundleId == "com.apple.mail", "scheme match")
let source = RoutingRule(match: MatchCriteria(sourceApp: "Slack"), openWith: "Chrome")
expect(route("https://example.com", source, source: "com.tinyspeck.slackmacgap").targetBundleId == "com.google.Chrome", "source app alias matches bundle ID")
expect(route("https://example.com", source, source: "slack").targetBundleId == "com.google.Chrome", "source app matches friendly name")

let fragmentRule = RoutingRule(match: MatchCriteria(host: "example.com", fragmentScheme: "zotero"), rewrite: RewriteAction(extractFragment: true), openWith: "Zotero")
expect(route("https://example.com/#zotero://open/1", fragmentRule).urlString == "zotero://open/1", "fragment scheme extracted")
expect(route("https://example.com/#file:///etc/passwd", fragmentRule).urlString == "https://example.com/#file:///etc/passwd", "file fragment is not extracted")
expect(route("https://example.com/#javascript:alert(1)", fragmentRule).urlString == "https://example.com/#javascript:alert(1)", "javascript fragment is not extracted")
let unsafe = RoutingRule(match: MatchCriteria(host: "example.com"), rewrite: RewriteAction(extractFragment: true))
expect(route("https://example.com/#zotero://open", unsafe).urlString == "https://example.com/#zotero://open", "extractFragment without scheme is blocked")

let stripping = RoutingRule(match: MatchCriteria(host: "example.com"), rewrite: RewriteAction(stripParams: ["private", "utm_*"]))
let strippedResult = route("https://example.com/?keep=1&utm_source=x&private=y#frag", stripping)
expect(strippedResult.urlString == "https://example.com/?keep=1#frag", "rule stripParams preserves fragment and other query")
expect(strippedResult.targetBundleId == "com.apple.Safari", "matched http rule without openWith falls back to defaultBrowser to prevent launch loop")
let globalStrip = resolveRoute(rawURLString: "https://example.com/?utm_source=x&keep=2#f", config: BridgeConfig(stripParams: ["utm_*"]))
expect(globalStrip.urlString == "https://example.com/?keep=2#f", "global stripParams")
let onlyTracking = resolveRoute(rawURLString: "https://example.com/?utm_source=x", config: BridgeConfig(stripParams: ["utm_*"]))
expect(onlyTracking.urlString == "https://example.com/", "empty query marker is removed")

let zoom = RoutingRule(match: MatchCriteria(host: "zoom.us"), rewrite: RewriteAction(replace: RegexReplace(regex: "^https://zoom\\.us/j/", with: "zoommtg://zoom.us/j/")))
expect(route("https://zoom.us/j/123", zoom).urlString == "zoommtg://zoom.us/j/123", "regex replacement")
let background = RoutingRule(match: MatchCriteria(host: "example.com"), openInBackground: true)
expect(route("https://example.com", background).openInBackground, "openInBackground")
let disabled = RoutingRule(enabled: false, match: MatchCriteria(host: "example.com"), openWith: "Chrome")
expect(route("https://example.com", disabled).targetBundleId == "com.apple.Safari", "disabled rule skipped")
let first = RoutingRule(name: "first", match: MatchCriteria(host: "example.com"), openWith: "Chrome")
let second = RoutingRule(name: "second", match: MatchCriteria(host: "example.com"), openWith: "Firefox")
let ordered = resolveRoute(rawURLString: "https://example.com", config: BridgeConfig(rules: [first, second]))
expect(ordered.matchedRuleName == "first" && ordered.targetBundleId == "com.google.Chrome", "first matching rule wins")
expect(route("https://example.com", RoutingRule(match: MatchCriteria(host: "example.com"), openWith: "dev.onecot.uribridge")).targetBundleId == "com.apple.Safari", "self-loop target falls back to Safari")

let invalid = BridgeConfig(idleExitSeconds: -1, rules: [
    RoutingRule(name: "bad", match: MatchCriteria(pathRegex: "["), rewrite: RewriteAction(extractFragment: true, replace: RegexReplace(regex: "(", with: "x")))
])
let validation = validateConfig(invalid).joined(separator: " ")
expect(validation.contains("negative") && validation.contains("pathRegex") && validation.contains("fragmentScheme") && validation.contains("replace.regex"), "config validation reports bad timeout, regex and unsafe extraction")
expect(resolveAppBundleId("sLaCk") == "com.tinyspeck.slackmacgap", "alias resolution is case insensitive")
expect(resolveAppBundleId("Helium") == "net.imput.helium", "Helium browser alias resolves to bundle ID")

if failures > 0 { fputs("\(failures) test(s) failed\n", stderr); exit(1) }
print("RouterTests: all checks passed")
    }
}
