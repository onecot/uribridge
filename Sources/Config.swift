import Foundation

struct BridgeConfig: Codable, Equatable {
    var defaultBrowser: String = "Safari"
    var idleExitSeconds: Double = 1.5
    var stripParams: [String]? = nil
    var rules: [RoutingRule] = []

    static let defaultConfig = BridgeConfig()

    init(defaultBrowser: String = "Safari", idleExitSeconds: Double = 1.5, stripParams: [String]? = nil, rules: [RoutingRule] = []) {
        self.defaultBrowser = defaultBrowser
        self.idleExitSeconds = idleExitSeconds
        self.stripParams = stripParams
        self.rules = rules
    }

    private enum CodingKeys: String, CodingKey { case defaultBrowser, idleExitSeconds, stripParams, rules }

    init(from decoder: Decoder) throws {
        let values = try decoder.container(keyedBy: CodingKeys.self)
        defaultBrowser = try values.decodeIfPresent(String.self, forKey: .defaultBrowser) ?? "Safari"
        idleExitSeconds = try values.decodeIfPresent(Double.self, forKey: .idleExitSeconds) ?? 1.5
        stripParams = try values.decodeIfPresent([String].self, forKey: .stripParams)
        rules = try values.decodeIfPresent([RoutingRule].self, forKey: .rules) ?? []
    }
}

struct RoutingRule: Codable, Equatable {
    var name: String?
    var enabled: Bool? = true
    var match: MatchCriteria?
    var rewrite: RewriteAction?
    var openWith: String?
    var openInBackground: Bool?

    init(name: String? = nil, enabled: Bool? = true, match: MatchCriteria? = nil, rewrite: RewriteAction? = nil, openWith: String? = nil, openInBackground: Bool? = nil) {
        self.name = name
        self.enabled = enabled
        self.match = match
        self.rewrite = rewrite
        self.openWith = openWith
        self.openInBackground = openInBackground
    }

    private enum CodingKeys: String, CodingKey {
        case name, enabled, match, rewrite, openWith, openInBackground
        case host, pathPrefix, allowedScheme, targetBundleId
    }

    init(from decoder: Decoder) throws {
        let values = try decoder.container(keyedBy: CodingKeys.self)
        name = try values.decodeIfPresent(String.self, forKey: .name)
        enabled = try values.decodeIfPresent(Bool.self, forKey: .enabled) ?? true
        openInBackground = try values.decodeIfPresent(Bool.self, forKey: .openInBackground)
        if values.contains(.match) || values.contains(.rewrite) || values.contains(.openWith) {
            match = try values.decodeIfPresent(MatchCriteria.self, forKey: .match)
            rewrite = try values.decodeIfPresent(RewriteAction.self, forKey: .rewrite)
            openWith = try values.decodeIfPresent(String.self, forKey: .openWith)
        } else {
            let host = try values.decodeIfPresent(String.self, forKey: .host)
            let pathPrefix = try values.decodeIfPresent(String.self, forKey: .pathPrefix)
            let allowedScheme = try values.decodeIfPresent(String.self, forKey: .allowedScheme)
            let target = try values.decodeIfPresent(String.self, forKey: .targetBundleId)
            match = MatchCriteria(host: host, pathPrefix: pathPrefix, fragmentScheme: allowedScheme)
            rewrite = RewriteAction(extractFragment: true)
            openWith = target
        }
    }

    func encode(to encoder: Encoder) throws {
        var values = encoder.container(keyedBy: CodingKeys.self)
        try values.encodeIfPresent(name, forKey: .name)
        try values.encodeIfPresent(enabled, forKey: .enabled)
        try values.encodeIfPresent(match, forKey: .match)
        try values.encodeIfPresent(rewrite, forKey: .rewrite)
        try values.encodeIfPresent(openWith, forKey: .openWith)
        try values.encodeIfPresent(openInBackground, forKey: .openInBackground)
    }
}

struct MatchCriteria: Codable, Equatable {
    var host: String?
    var hosts: [String]?
    var pathPrefix: String?
    var pathRegex: String?
    var urlRegex: String?
    var scheme: String?
    var fragmentScheme: String?
    var sourceApp: String?
    var sourceApps: [String]?

    init(host: String? = nil, hosts: [String]? = nil, pathPrefix: String? = nil, pathRegex: String? = nil, urlRegex: String? = nil, scheme: String? = nil, fragmentScheme: String? = nil, sourceApp: String? = nil, sourceApps: [String]? = nil) {
        self.host = host
        self.hosts = hosts
        self.pathPrefix = pathPrefix
        self.pathRegex = pathRegex
        self.urlRegex = urlRegex
        self.scheme = scheme
        self.fragmentScheme = fragmentScheme
        self.sourceApp = sourceApp
        self.sourceApps = sourceApps
    }
}

struct RewriteAction: Codable, Equatable {
    var extractFragment: Bool?
    var stripParams: [String]?
    var replace: RegexReplace?

    init(extractFragment: Bool? = nil, stripParams: [String]? = nil, replace: RegexReplace? = nil) {
        self.extractFragment = extractFragment
        self.stripParams = stripParams
        self.replace = replace
    }
}

struct RegexReplace: Codable, Equatable {
    var regex: String
    var with: String
    init(regex: String, with: String) { self.regex = regex; self.with = with }
}

func resolveAppBundleId(_ nameOrBundleId: String, selfBundleId: String = "dev.onecot.uribridge") -> String {
    let name = nameOrBundleId.trimmingCharacters(in: .whitespacesAndNewlines)
    let aliases: [String: String] = [
        "safari": "com.apple.Safari", "dia": "company.thebrowser.dia",
        "chrome": "com.google.Chrome", "google chrome": "com.google.Chrome",
        "arc": "company.thebrowser.Browser", "firefox": "org.mozilla.firefox",
        "brave": "com.brave.Browser", "edge": "com.microsoft.edgemac", "microsoft edge": "com.microsoft.edgemac",
        "orion": "com.kagi.kagimacOS", "zen": "app.zen-browser.zen", "vivaldi": "com.vivaldi.Vivaldi",
        "opera": "com.operasoftware.Opera", "helium": "net.imput.helium", "zotero": "org.zotero.zotero", "obsidian": "md.obsidian",
        "slack": "com.tinyspeck.slackmacgap", "mail": "com.apple.mail", "linear": "com.linear",
        "notion": "notion.id", "vs code": "com.microsoft.VSCode", "visual studio code": "com.microsoft.VSCode",
        "zoom": "us.zoom.xos"
    ]
    let resolved = aliases[name.lowercased()] ?? name
    return resolved.caseInsensitiveCompare(selfBundleId) == .orderedSame ? "com.apple.Safari" : resolved
}

func validateConfig(_ config: BridgeConfig) -> [String] {
    var errors: [String] = []
    if config.idleExitSeconds < 0 { errors.append("idleExitSeconds must not be negative") }
    for (index, rule) in config.rules.enumerated() {
        let label = rule.name ?? "rules[\(index)]"
        if let match = rule.match {
            for (key, pattern) in [("pathRegex", match.pathRegex), ("urlRegex", match.urlRegex)] {
                if let pattern, (try? NSRegularExpression(pattern: pattern)) == nil {
                    errors.append("\(label).match.\(key) is not a valid regular expression")
                }
            }
        }
        if rule.rewrite?.extractFragment == true, rule.match?.fragmentScheme?.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty != false {
            errors.append("\(label).rewrite.extractFragment requires match.fragmentScheme")
        }
        if let replacement = rule.rewrite?.replace, (try? NSRegularExpression(pattern: replacement.regex)) == nil {
            errors.append("\(label).rewrite.replace.regex is not a valid regular expression")
        }
    }
    return errors
}

func configFileURL(path: String? = nil) -> URL {
    let selected = path ?? "~/.config/uribridge/config.json"
    return URL(fileURLWithPath: NSString(string: selected).expandingTildeInPath)
}

func loadBridgeConfig(from path: String? = nil) throws -> BridgeConfig {
    let url = configFileURL(path: path)
    guard FileManager.default.fileExists(atPath: url.path) else { return .defaultConfig }
    return try JSONDecoder().decode(BridgeConfig.self, from: Data(contentsOf: url))
}
