import Darwin
import Foundation

struct CLI {
    static func runIfNeeded(arguments: [String]) -> Int32? {
        let args = Array(arguments.dropFirst())
        guard let command = args.first else {
            guard isatty(STDOUT_FILENO) != 0 else { return nil }
            printUsage(showStatus: true)
            return 0
        }
        if command.hasPrefix("-psn_") || command.hasPrefix("-NS") || command.hasPrefix("-Apple") {
            return nil
        }
        let known = ["test", "browser", "validate", "init", "version", "help", "-h", "--help", "-v", "--version"]
        guard known.contains(command) else {
            fputs("uribridge: unknown command '\(command)'\nRun 'uribridge --help' for usage.\n", stderr)
            return 2
        }
        return run(command: command, arguments: Array(args.dropFirst()))
    }

    private static func run(command: String, arguments: [String]) -> Int32 {
        do {
            switch command {
            case "version", "-v", "--version": print("URIBridge 1.0.1"); return 0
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
                let resolved = resolveAppBundleId(selected)
                if resolved.caseInsensitiveCompare(selected) != .orderedSame {
                    print("Default browser set to \(selected) (\(resolved))")
                } else {
                    print("Default browser set to \(selected)")
                    if !selected.contains(".") {
                        fputs("Note: '\(selected)' is not a built-in alias. Pass a macOS bundle ID (find it with: mdls -name kMDItemCFBundleIdentifier /Applications/App.app) or HTTP(S) links will fall back to Safari.\n", stderr)
                    }
                }
                return 0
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

    private static func printUsage(showStatus: Bool = false) {
        var output = """
        URIBridge 1.0.1 — zero-idle-RAM macOS URL router

        Usage:
          uribridge <command> [options]

        Commands:
          test <url> [--source <app>] [--config <path>] [--json]
              Dry-run routing for a URL without opening any app
          browser [<name-or-bundle-id>] [--config <path>]
              Show or set the fallback browser (alias or macOS bundle ID)
          validate [--config <path>]
              Check config.json syntax, regexes, and safety guards
          init [--force] [--config <path>]
              Create a starter config at ~/.config/uribridge/config.json
          version | -v | --version
              Print the URIBridge version
          help | -h | --help
              Show this help message

        Examples:
          uribridge browser
          uribridge browser Helium
          uribridge browser net.imput.helium
          uribridge test 'https://github.com' --source Slack
          uribridge validate

        Config:
          ~/.config/uribridge/config.json (override with --config <path>)
          Find an app's bundle ID: mdls -name kMDItemCFBundleIdentifier /Applications/App.app
        """
        if showStatus {
            let url = configFileURL()
            let exists = FileManager.default.fileExists(atPath: url.path)
            let current = (try? loadBridgeConfig())?.defaultBrowser ?? BridgeConfig.defaultConfig.defaultBrowser
            let resolved = resolveAppBundleId(current)
            let browserLabel = resolved.caseInsensitiveCompare(current) == .orderedSame ? current : "\(current) (\(resolved))"
            output += "\n\nCurrent:\n  Default browser: \(browserLabel)\n  Config file:     \(url.path)\(exists ? "" : " (not created yet — run 'uribridge init')")"
        }
        print(output)
    }
}

private extension JSONEncoder {
    static var pretty: JSONEncoder {
        let encoder = JSONEncoder()
        encoder.outputFormatting = [.prettyPrinted, .sortedKeys]
        return encoder
    }
}
