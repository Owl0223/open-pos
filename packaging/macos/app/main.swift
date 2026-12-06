// RunicDevs Open POS for macOS: a Dock app that runs the bundled POS server
// while it's open. Opening it (or clicking its Dock icon) opens the register in
// the browser; quitting it stops the server. Drag it to Applications to install, drag it to the
// Bin to uninstall. Data lives in ~/Library/Application Support/RunicDevs Open POS.

import AppKit
import ServiceManagement

let product = "RunicDevs Open POS"

final class AppDelegate: NSObject, NSApplicationDelegate, NSMenuDelegate {
    private var server: Process?
    private var port: Int?
    private var external = false      // another server (not ours) is answering
    private var quitting = false
    private var restarts = 0
    private var openWhenReady = true
    private var readyTimer: Timer?
    private var terminateReply = false

    private let statusLine = NSMenuItem(title: "Starting…", action: nil, keyEquivalent: "")
    private let openItem = NSMenuItem(title: "Open Register", action: #selector(openRegister), keyEquivalent: "o")
    private let networkItem = NSMenuItem(title: "Copy Network Address", action: #selector(copyNetworkAddress), keyEquivalent: "c")
    private let restartItem = NSMenuItem(title: "Restart Server", action: #selector(restartServer), keyEquivalent: "")
    private let loginItem = NSMenuItem(title: "Start at Login", action: #selector(toggleLogin), keyEquivalent: "")

    private lazy var dataDir: URL = {
        let base = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0]
        let dir = base.appendingPathComponent(product, isDirectory: true)
        try? FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        return dir
    }()

    private lazy var logURL: URL = {
        let logs = FileManager.default.urls(for: .libraryDirectory, in: .userDomainMask)[0]
            .appendingPathComponent("Logs", isDirectory: true)
        try? FileManager.default.createDirectory(at: logs, withIntermediateDirectories: true)
        return logs.appendingPathComponent("\(product).log")
    }()

    // MARK: lifecycle

    func applicationDidFinishLaunching(_ notification: Notification) {
        // The standard app menu (shown at the top of the screen while the app is in front).
        let appMenu = NSMenu()
        appMenu.delegate = self
        statusLine.isEnabled = false
        appMenu.addItem(NSMenuItem(title: "About \(product)", action: #selector(about), keyEquivalent: ""))
        appMenu.addItem(.separator())
        appMenu.addItem(statusLine)
        appMenu.addItem(openItem)
        appMenu.addItem(networkItem)
        appMenu.addItem(restartItem)
        appMenu.addItem(.separator())
        appMenu.addItem(loginItem)
        appMenu.addItem(NSMenuItem(title: "Show Data in Finder", action: #selector(showData), keyEquivalent: ""))
        appMenu.addItem(NSMenuItem(title: "Open Log", action: #selector(openLog), keyEquivalent: ""))
        appMenu.addItem(.separator())
        appMenu.addItem(NSMenuItem(title: "Hide \(product)", action: #selector(NSApplication.hide(_:)), keyEquivalent: "h"))
        appMenu.addItem(NSMenuItem(title: "Quit \(product)", action: #selector(quit), keyEquivalent: "q"))
        for item in appMenu.items where item.action != nil && item.action != #selector(NSApplication.hide(_:)) { item.target = self }
        let appItem = NSMenuItem()
        appItem.submenu = appMenu
        let mainMenu = NSMenu()
        mainMenu.addItem(appItem)
        NSApp.mainMenu = mainMenu

        startServer()
    }

    /// Clicking the Dock icon (or opening the app again) opens the register.
    func applicationShouldHandleReopen(_ sender: NSApplication, hasVisibleWindows flag: Bool) -> Bool {
        openRegister()
        return false
    }

    /// Right-click on the Dock icon.
    func applicationDockMenu(_ sender: NSApplication) -> NSMenu? {
        let menu = NSMenu()
        for (title, action) in [("Open Register", #selector(openRegister)), ("Copy Network Address", #selector(copyNetworkAddress))] {
            let item = NSMenuItem(title: title, action: action, keyEquivalent: "")
            item.target = self
            item.isEnabled = port != nil
            menu.addItem(item)
        }
        return menu
    }

    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        quitting = true
        guard let p = server, p.isRunning else { return .terminateNow }
        // SIGTERM: the server finishes in-flight requests and checkpoints the database.
        terminateReply = true
        p.terminate()
        DispatchQueue.main.asyncAfter(deadline: .now() + 5) { [weak self] in
            if let p = self?.server, p.isRunning { kill(p.processIdentifier, SIGKILL) }
            self?.replyTerminate()
        }
        return .terminateLater
    }

    private func replyTerminate() {
        guard terminateReply else { return }
        terminateReply = false
        NSApp.reply(toApplicationShouldTerminate: true)
    }

    func menuWillOpen(_ menu: NSMenu) {
        switch SMAppService.mainApp.status {
        case .enabled: loginItem.state = .on
        case .requiresApproval: loginItem.state = .mixed
        default: loginItem.state = .off
        }
    }

    // MARK: server process

    private func startServer() {
        guard let exe = Bundle.main.url(forAuxiliaryExecutable: "open-pos") else {
            setStatus("Server missing from the app bundle")
            return
        }
        port = nil
        external = false
        setStatus("Starting…")

        if !FileManager.default.fileExists(atPath: logURL.path) {
            FileManager.default.createFile(atPath: logURL.path, contents: nil)
        }
        let log = try? FileHandle(forWritingTo: logURL)
        log?.seekToEndOfFile()

        let p = Process()
        p.executableURL = exe
        p.arguments = ["--db", dataDir.appendingPathComponent("open-pos.db").path]
        p.currentDirectoryURL = dataDir
        p.standardOutput = log ?? FileHandle.nullDevice
        p.standardError = log ?? FileHandle.nullDevice
        p.terminationHandler = { [weak self] proc in
            DispatchQueue.main.async { self?.serverExited(proc.terminationStatus) }
        }
        do {
            try p.run()
            server = p
            waitUntilReady()
        } catch {
            setStatus("Could not start the server")
        }
    }

    private func serverExited(_ status: Int32) {
        server = nil
        if quitting {
            replyTerminate()
            return
        }
        // Exit 0 right away means another POS server is already running on this
        // Mac (e.g. an older install); use that one rather than a second copy.
        probe { [weak self] found in
            guard let self else { return }
            if let found {
                self.port = found
                self.external = true
                self.setStatus("Using the server already running on \(Self.url(found))")
                return
            }
            if self.restarts < 5 {
                self.restarts += 1
                self.setStatus("Server stopped, restarting…")
                DispatchQueue.main.asyncAfter(deadline: .now() + Double(self.restarts)) { self.startServer() }
            } else {
                self.port = nil
                self.setStatus("Server stopped. See the log.")
            }
        }
    }

    private func waitUntilReady() {
        readyTimer?.invalidate()
        var tries = 0
        readyTimer = Timer.scheduledTimer(withTimeInterval: 0.4, repeats: true) { [weak self] timer in
            guard let self else { timer.invalidate(); return }
            tries += 1
            self.probe { found in
                guard let found, self.port == nil else {
                    if tries > 50 { timer.invalidate(); if self.port == nil { self.setStatus("Server did not start. See the log.") } }
                    return
                }
                timer.invalidate()
                self.port = found
                self.restarts = 0
                self.setStatus("Running on \(Self.url(found))")
                if self.openWhenReady {
                    self.openWhenReady = false
                    self.openRegister()
                }
            }
        }
    }

    /// Which port answers as RunicDevs Open POS: 80, or the 7700 fallback.
    private func probe(_ done: @escaping (Int?) -> Void) {
        func check(_ ports: [Int]) {
            guard let p = ports.first else { DispatchQueue.main.async { done(nil) }; return }
            var req = URLRequest(url: URL(string: "http://127.0.0.1:\(p)/api/health")!)
            req.timeoutInterval = 1
            Self.session.dataTask(with: req) { data, _, _ in
                if let data, String(decoding: data, as: UTF8.self).contains(product) {
                    DispatchQueue.main.async { done(p) }
                } else {
                    check(Array(ports.dropFirst()))
                }
            }.resume()
        }
        check([80, 7700])
    }

    /// In-memory only: no cache or cookie files in ~/Library, so deleting the
    /// app leaves nothing behind but the user's data and log.
    private static let session: URLSession = {
        let config = URLSessionConfiguration.ephemeral
        config.urlCache = nil
        config.httpCookieStorage = nil
        return URLSession(configuration: config)
    }()

    private static func url(_ port: Int, host: String = "localhost") -> String {
        port == 80 ? "http://\(host)" : "http://\(host):\(port)"
    }

    private func setStatus(_ text: String) {
        statusLine.title = text
        let ready = port != nil
        openItem.isEnabled = ready
        networkItem.isEnabled = ready && lanIP() != nil
        restartItem.isHidden = external
        if let ip = lanIP(), let port {
            networkItem.title = "Copy Network Address (\(Self.url(port, host: ip)))"
        } else {
            networkItem.title = "Copy Network Address"
        }
    }

    // MARK: actions

    @objc private func openRegister() {
        guard let port else { return }
        NSWorkspace.shared.open(URL(string: Self.url(port))!)
    }

    @objc private func copyNetworkAddress() {
        guard let port, let ip = lanIP() else { return }
        NSPasteboard.general.clearContents()
        NSPasteboard.general.setString(Self.url(port, host: ip), forType: .string)
    }

    @objc private func restartServer() {
        restarts = 0
        if let p = server, p.isRunning {
            p.terminationHandler = { [weak self] _ in DispatchQueue.main.async { self?.server = nil; self?.startServer() } }
            p.terminate()
        } else {
            startServer()
        }
    }

    @objc private func toggleLogin() {
        let service = SMAppService.mainApp
        do {
            switch service.status {
            case .enabled: try service.unregister()
            case .requiresApproval: SMAppService.openSystemSettingsLoginItems()
            default: try service.register()
            }
        } catch {
            let alert = NSAlert()
            alert.messageText = "Could not change the login item"
            alert.informativeText = error.localizedDescription
            alert.runModal()
        }
    }

    @objc private func showData() {
        NSWorkspace.shared.activateFileViewerSelecting([dataDir])
    }

    @objc private func openLog() {
        NSWorkspace.shared.open(logURL)
    }

    @objc private func about() {
        NSApp.activate(ignoringOtherApps: true)
        NSApp.orderFrontStandardAboutPanel(options: [
            .credits: NSAttributedString(string: "Self-hosted point of sale. Data: ~/Library/Application Support/\(product)"),
        ])
    }

    @objc private func quit() {
        NSApp.terminate(nil)
    }
}

// MARK: helpers

/// First IPv4 address on a Wi-Fi/Ethernet interface, for other tills to use.
func lanIP() -> String? {
    var list: UnsafeMutablePointer<ifaddrs>?
    guard getifaddrs(&list) == 0, let first = list else { return nil }
    defer { freeifaddrs(list) }
    for ptr in sequence(first: first, next: { $0.pointee.ifa_next }) {
        let ifa = ptr.pointee
        guard let addr = ifa.ifa_addr, addr.pointee.sa_family == UInt8(AF_INET),
              String(cString: ifa.ifa_name).hasPrefix("en") else { continue }
        var host = [CChar](repeating: 0, count: Int(NI_MAXHOST))
        if getnameinfo(addr, socklen_t(addr.pointee.sa_len), &host, socklen_t(host.count), nil, 0, NI_NUMERICHOST) == 0 {
            let ip = String(cString: host)
            if !ip.hasPrefix("169.254.") { return ip }
        }
    }
    return nil
}

let app = NSApplication.shared
let delegate = AppDelegate()
app.delegate = delegate
app.setActivationPolicy(.regular)
app.run()
