import AppKit
import SwiftUI

/// Runs the user's own program when a download finishes. The file goes in as an argument, never through a shell,
/// because its name comes from the server.
enum AfterDownload {
    /// Nil when it ran and exited 0, otherwise a short reason. An app is asked to open the file instead.
    /// shortcut: no timeout, so a script that never exits keeps its process until Rays quits.
    static func run(_ program: String, file: URL, name: String, link: String) async -> String? {
        if program.hasSuffix(".app") || program.hasSuffix(".app/") {
            do {
                _ = try await NSWorkspace.shared.open([file], withApplicationAt: URL(filePath: program), configuration: NSWorkspace.OpenConfiguration())
                return nil
            } catch {
                return "couldn't open it in that app"
            }
        }
        let process = Process()
        process.executableURL = URL(filePath: program)
        process.arguments = [file.path(percentEncoded: false)]
        process.environment = ProcessInfo.processInfo.environment.merging([
            "RAYS_FILE": file.path(percentEncoded: false),
            "RAYS_NAME": name,
            "RAYS_URL": cleaned(link),
        ]) { _, new in new }
        process.currentDirectoryURL = file.deletingLastPathComponent()
        process.standardOutput = FileHandle.nullDevice
        process.standardError = FileHandle.nullDevice
        // A termination handler, so a slow script holds no thread of the app's async pool while it runs.
        return await withCheckedContinuation { continuation in
            process.terminationHandler = { done in
                continuation.resume(returning: done.terminationStatus == 0 ? nil : "it exited with \(done.terminationStatus)")
            }
            do {
                try process.run()
            } catch {
                process.terminationHandler = nil
                continuation.resume(returning: "couldn't start it (is it executable?)")
            }
        }
    }

    /// The link without a login or query: signed links carry tokens.
    static func cleaned(_ link: String) -> String {
        guard var parts = URLComponents(string: link) else { return "" }
        parts.user = nil
        parts.password = nil
        parts.query = nil
        parts.fragment = nil
        return parts.string ?? ""
    }
}

struct AfterDownloadRows: View {
    @AppStorage(SettingsKey.runCommand) private var enabled = false
    @AppStorage(SettingsKey.commandPath) private var path = ""

    var body: some View {
        SettingRow(title: "Run a program when done",
                   hint: "Gets the file's path as its first argument. The sorter may move the file afterwards.") {
            Toggle("Run a program when done", isOn: $enabled)
                .toggleStyle(.switch)
                .labelsHidden()
        }
        SettingRow(title: "Program", hint: path.isEmpty ? "An executable script, or an app that opens the file." : path) {
            Button(path.isEmpty ? "Choose…" : "Change…", action: choose)
        }
        .disabled(!enabled)
    }

    private func choose() {
        let panel = NSOpenPanel()
        panel.canChooseDirectories = false
        panel.allowsMultipleSelection = false
        panel.message = "Choose the program to run when a download finishes"
        if panel.runModal() == .OK, let url = panel.url { path = url.path(percentEncoded: false) }
    }
}
