import AppKit
import Carbon
import Foundation

final class AppDelegate: NSObject, NSApplicationDelegate {
    private var idleTimer: Timer?
    private var lastURLString: String?
    private var lastDeliveryUptime: TimeInterval = 0

    func applicationWillFinishLaunching(_ notification: Notification) {
        NSAppleEventManager.shared().setEventHandler(
            self,
            andSelector: #selector(handleGetURL(event:replyEvent:)),
            forEventClass: AEEventClass(kInternetEventClass),
            andEventID: AEEventID(kAEGetURL)
        )
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        if lastURLString == nil {
            let config = (try? loadBridgeConfig()) ?? .defaultConfig
            resetIdleTimer(seconds: config.idleExitSeconds)
        }
    }

    @objc func handleGetURL(event: NSAppleEventDescriptor, replyEvent: NSAppleEventDescriptor) {
        guard let urlString = event.paramDescriptor(forKeyword: keyDirectObject)?.stringValue else { return }
        let pidDescriptor = event.attributeDescriptor(forKeyword: AEKeyword(keySenderPIDAttr))
        let sourcePID = pidDescriptor?.int32Value
        let sourceApp = sourcePID.flatMap { NSRunningApplication(processIdentifier: pid_t($0))?.bundleIdentifier }
        dispatch(urlString, sourceAppBundleId: sourceApp)
    }

    func application(_ application: NSApplication, open urls: [URL]) {
        for url in urls { dispatch(url.absoluteString, sourceAppBundleId: nil) }
    }

    private func dispatch(_ urlString: String, sourceAppBundleId: String?) {
        let now = ProcessInfo.processInfo.systemUptime
        if lastURLString == urlString, now - lastDeliveryUptime < 0.5 { return }
        lastURLString = urlString
        lastDeliveryUptime = now

        let config = (try? loadBridgeConfig()) ?? .defaultConfig
        let result = resolveRoute(rawURLString: urlString, sourceAppBundleId: sourceAppBundleId, config: config)
        guard let targetURL = URL(string: result.urlString) else {
            resetIdleTimer(seconds: config.idleExitSeconds)
            return
        }

        guard let targetBundleId = result.targetBundleId else {
            NSWorkspace.shared.open(targetURL)
            resetIdleTimer(seconds: config.idleExitSeconds)
            return
        }
        var appURL = NSWorkspace.shared.urlForApplication(withBundleIdentifier: targetBundleId)
        if appURL == nil, !result.isCustomScheme {
            appURL = NSWorkspace.shared.urlForApplication(withBundleIdentifier: "com.apple.Safari")
        }
        if let appURL {
            let configuration = NSWorkspace.OpenConfiguration()
            configuration.activates = !result.openInBackground
            NSWorkspace.shared.open([targetURL], withApplicationAt: appURL, configuration: configuration)
        } else if result.isCustomScheme {
            NSWorkspace.shared.open(targetURL)
        }
        resetIdleTimer(seconds: config.idleExitSeconds)
    }

    private func resetIdleTimer(seconds: Double) {
        idleTimer?.invalidate()
        idleTimer = Timer.scheduledTimer(withTimeInterval: max(0.1, seconds), repeats: false) { _ in NSApp.terminate(nil) }
    }
}

if let code = CLI.runIfNeeded(arguments: CommandLine.arguments) { exit(code) }
let app = NSApplication.shared
app.setActivationPolicy(.prohibited)
let delegate = AppDelegate()
app.delegate = delegate
app.run()
