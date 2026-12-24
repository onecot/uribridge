import Foundation

struct RouteResult: Equatable {
    var urlString: String
    var targetBundleId: String?
    var matchedRuleName: String?
    var openInBackground: Bool
    var isCustomScheme: Bool
}

func resolveRoute(rawURLString: String, sourceAppBundleId: String? = nil, config: BridgeConfig, selfBundleId: String = "dev.onecot.uribridge") -> RouteResult {
    let rawParts = rawURLString.split(separator: "#", maxSplits: 1, omittingEmptySubsequences: false)
    let base = String(rawParts[0])
    let fragment = rawParts.count > 1 ? String(rawParts[1]) : nil
    let components = URLComponents(string: base)
    let scheme = components?.scheme ?? ""
    let host = components?.host ?? ""
    let path = components?.path ?? ""

    for rule in config.rules where rule.enabled != false {
        guard let match = rule.match,
              matchesHost(host, patterns: [match.host].compactMap { $0 } + (match.hosts ?? [])),
              matchesPath(path, prefix: match.pathPrefix),
              regexMatches(match.pathRegex, value: path),
              regexMatches(match.urlRegex, value: rawURLString),
              match.scheme.map({ $0.caseInsensitiveCompare(scheme) == .orderedSame }) ?? true,
              matchesFragmentScheme(fragment, expected: match.fragmentScheme),
              matchesSource(sourceAppBundleId, expected: [match.sourceApp].compactMap { $0 } + (match.sourceApps ?? [])) else { continue }

        var rewritten = rawURLString
        if rule.rewrite?.extractFragment == true, match.fragmentScheme != nil, matchesFragmentScheme(fragment, expected: match.fragmentScheme), let fragment {
            rewritten = fragment
        }
        if let replacement = rule.rewrite?.replace, let regex = try? NSRegularExpression(pattern: replacement.regex) {
            let range = NSRange(rewritten.startIndex..., in: rewritten)
            rewritten = regex.stringByReplacingMatches(in: rewritten, range: range, withTemplate: replacement.with)
        }
        let rewrittenBase = String(rewritten.split(separator: "#", maxSplits: 1, omittingEmptySubsequences: false)[0])
        let rewrittenScheme = URLComponents(string: rewrittenBase)?.scheme?.lowercased() ?? ""
        let globalParams = ["http", "https"].contains(rewrittenScheme) ? (config.stripParams ?? []) : []
        rewritten = stripQueryParams(rewritten, names: (rule.rewrite?.stripParams ?? []) + globalParams)
        let resultScheme = URLComponents(string: String(rewritten.split(separator: "#", maxSplits: 1, omittingEmptySubsequences: false)[0]))?.scheme ?? ""
        let isCustom = !["http", "https"].contains(resultScheme.lowercased())
        let resolvedTarget: String? = if let openWith = rule.openWith {
            resolveAppBundleId(openWith, selfBundleId: selfBundleId)
        } else {
            isCustom ? nil : resolveAppBundleId(config.defaultBrowser, selfBundleId: selfBundleId)
        }
        return RouteResult(
            urlString: rewritten,
            targetBundleId: resolvedTarget,
            matchedRuleName: rule.name,
            openInBackground: rule.openInBackground ?? false,
            isCustomScheme: isCustom
        )
    }

    let stripped = stripQueryParams(rawURLString, names: ((scheme.lowercased() == "http" || scheme.lowercased() == "https") ? (config.stripParams ?? []) : []))
    let fallbackScheme = URLComponents(string: String(stripped.split(separator: "#", maxSplits: 1, omittingEmptySubsequences: false)[0]))?.scheme ?? ""
    return RouteResult(urlString: stripped, targetBundleId: resolveAppBundleId(config.defaultBrowser, selfBundleId: selfBundleId), matchedRuleName: nil, openInBackground: false, isCustomScheme: !["http", "https"].contains(fallbackScheme.lowercased()))
}

private func regexMatches(_ pattern: String?, value: String) -> Bool {
    guard let pattern else { return true }
    guard let regex = try? NSRegularExpression(pattern: pattern) else { return false }
    return regex.firstMatch(in: value, range: NSRange(value.startIndex..., in: value)) != nil
}

private func matchesHost(_ host: String, patterns: [String]) -> Bool {
    guard !patterns.isEmpty else { return true }
    return patterns.contains { pattern in
        let escaped = NSRegularExpression.escapedPattern(for: pattern).replacingOccurrences(of: "\\*", with: ".*")
        guard let regex = try? NSRegularExpression(pattern: "^\(escaped)$", options: [.caseInsensitive]) else { return false }
        return regex.firstMatch(in: host, range: NSRange(host.startIndex..., in: host)) != nil
    }
}

private func matchesPath(_ path: String, prefix: String?) -> Bool {
    guard let prefix else { return true }
    return path == prefix || path.hasPrefix(prefix.hasSuffix("/") ? prefix : prefix + "/")
}

private func matchesFragmentScheme(_ fragment: String?, expected: String?) -> Bool {
    guard let expected else { return true }
    guard let fragment else { return false }
    let prefix = expected.trimmingCharacters(in: .whitespacesAndNewlines) + "://"
    return fragment.trimmingCharacters(in: .whitespacesAndNewlines).range(of: "^\(NSRegularExpression.escapedPattern(for: prefix))", options: [.regularExpression, .caseInsensitive]) != nil
}

private func matchesSource(_ source: String?, expected: [String]) -> Bool {
    guard !expected.isEmpty else { return true }
    guard let source else { return false }
    let resolvedSource = resolveAppBundleId(source)
    return expected.contains { candidate in
        source.caseInsensitiveCompare(candidate) == .orderedSame || resolvedSource.caseInsensitiveCompare(resolveAppBundleId(candidate)) == .orderedSame
    }
}

private func stripQueryParams(_ input: String, names: [String]) -> String {
    guard !names.isEmpty else { return input }
    let pieces = input.split(separator: "#", maxSplits: 1, omittingEmptySubsequences: false)
    let base = String(pieces[0])
    let fragment = pieces.count > 1 ? "#" + pieces[1] : ""
    guard let queryMark = base.firstIndex(of: "?") else { return input }
    let prefix = String(base[..<queryMark])
    let query = String(base[base.index(after: queryMark)...])
    let kept = query.split(separator: "&", omittingEmptySubsequences: false).filter { item in
        let rawName = String(item.split(separator: "=", maxSplits: 1, omittingEmptySubsequences: false).first ?? "")
        let name = rawName.removingPercentEncoding ?? rawName
        return !names.contains { pattern in
            if pattern.hasSuffix("*") {
                return name.hasPrefix(String(pattern.dropLast()))
            }
            return name == pattern
        }
    }
    let newQuery = kept.joined(separator: "&")
    return prefix + (newQuery.isEmpty ? "" : "?" + newQuery) + fragment
}
