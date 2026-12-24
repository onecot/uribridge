import Foundation

struct CLI {
    static func runIfNeeded(arguments: [String]) -> Int32? {
        let args = Array(arguments.dropFirst())
        guard let command = args.first, !command.hasPrefix("-psn_") else { return nil }
        let known = ["test", "browser", "validate", "init", "version", "help", "-h", "--help", "-v", "--version"]
        guard known.contains(command) else { return nil }
        return run(command: command, arguments: Array(args.dropFirst()))
    }

    private static func run(command: String, arguments: [String]) -> Int32 {
        do {
            switch command {
            case "version", "-v", "--version": print("URIBridge 1.0.0"); return 0
            case "help", "-h", "--help": printUsage(); return 0
            case "validate":
                let config = try loadBridgeConfig(from: optionValue("--config", in: arguments))
                let errors = validateConfig(config)
                if errors.isEmpty { print("Configuration is valid."); return 0 }
                errors.forEach { fputs("Error: \($0)\n", stderr) }; return 1
            case "init":
                let path = optionValue("--config", in: arguments)
                let url = configFileURL(path: path)
                let force = arguments.contains("--force")
                if FileManager.default.fileExists(atPath: url.path), !force {
                    fputs("Config already exists: \(url.path) (use --force to replace)\n", stderr); return 1
                }
                try writeConfig(.defaultConfig, to: url)
                print("Wrote \(url.path)"); return 0
            case "browser":
                let selected = arguments.enumerated().first { index, value in
                    !value.hasPrefix("-") && (index == 0 || arguments[index - 1] != "--config")
                }?.element
                guard let selected else { print(try loadBridgeConfig(from: optionValue("--config", in: arguments)).defaultBrowser); return 0 }
                let url = configFileURL(path: optionValue("--config", in: arguments))
                var config = try loadBridgeConfig(from: optionValue("--config", in: arguments))
                config.defaultBrowser = selected
                try writeConfig(config, to: url)
                print("Default browser set to \(selected)"); return 0
            case "test":
                guard let rawURL = arguments.enumerated().first(where: { index, value in
                    !value.hasPrefix("-") && (index == 0 || (arguments[index - 1] != "--source" && arguments[index - 1] != "--config"))
                })?.element else {
                    fputs("Usage: uribridge test <url> [--source <app>] [--config <path>] [--json]\n", stderr); return 2
                }
                let config = try loadBridgeConfig(from: optionValue("--config", in: arguments))
                let sourceArg = optionValue("--source", in: arguments).map { resolveAppBundleId($0) }
                let result = resolveRoute(rawURLString: rawURL, sourceAppBundleId: sourceArg, config: config)
                if arguments.contains("--json") {
                    let object: [String: Any] = ["urlString": result.urlString, "targetBundleId": result.targetBundleId as Any? ?? NSNull(), "matchedRuleName": result.matchedRuleName as Any? ?? NSNull(), "openInBackground": result.openInBackground, "isCustomScheme": result.isCustomScheme]
                    let data = try JSONSerialization.data(withJSONObject: object, options: [.prettyPrinted, .sortedKeys])
                    print(String(decoding: data, as: UTF8.self))
                } else {
                    print("URL: \(result.urlString)")
                    print("Target: \(result.targetBundleId ?? "system default")")
                    if let name = result.matchedRuleName { print("Rule: \(name)") }
                    print("Background: \(result.openInBackground)")
                }
                return 0
            default: return 0
            }
        } catch {
            fputs("uribridge: \(error.localizedDescription)\n", stderr)
            return 1
        }
    }

    private static func optionValue(_ option: String, in arguments: [String]) -> String? {
        for (index, value) in arguments.enumerated() {
            if value == option, arguments.indices.contains(index + 1) { return arguments[index + 1] }
            if value.hasPrefix(option + "=") { return String(value.dropFirst(option.count + 1)) }
        }
        return nil
    }

    private static func writeConfig(_ config: BridgeConfig, to destination: URL) throws {
        let directory = destination.deletingLastPathComponent()
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        let data = try JSONEncoder.pretty.encode(config)
        let temporary = directory.appendingPathComponent(".uribridge-\(UUID().uuidString).tmp")
        do {
            try data.write(to: temporary, options: .atomic)
            if rename(temporary.path, destination.path) != 0 {
                let code = errno
                try? FileManager.default.removeItem(at: temporary)
                throw NSError(domain: NSPOSIXErrorDomain, code: Int(code))
            }
        } catch {
            try? FileManager.default.removeItem(at: temporary)
            throw error
        }
    }

    private static func printUsage() {
        print("""
        URIBridge 1.0.0 — lightweight macOS URL router

        Usage:
          uribridge test <url> [--source <app>] [--config <path>] [--json]
          uribridge browser [<name-or-bundle-id>] [--config <path>]
          uribridge validate [--config <path>]
          uribridge init [--force] [--config <path>]
          uribridge version | help
        """)
    }
}

private extension JSONEncoder {
    static var pretty: JSONEncoder {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        return encoder
    }
}
