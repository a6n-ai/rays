import AppKit
import SwiftUI

struct CleanupItem: Identifiable, Equatable, Sendable {
    let url: URL
    let bytes: Int64
    var id: String { url.path(percentEncoded: false) }
}

/// What is worth throwing away in the watched folders: the sorter's duplicates and old installers.
struct CleanupScan: Equatable, Sendable {
    static let installerAge: TimeInterval = 30 * 24 * 3600
    /// The Installers destination may be a folder the user also keeps other things in.
    static let installerTypes: Set<String> = ["dmg", "pkg", "mpkg", "iso", "app", "xip"]
    var duplicates: [CleanupItem] = []
    var installers: [CleanupItem] = []

    static func run(folders: [(duplicates: URL, installers: URL)], now: Date = .now) -> CleanupScan {
        var scan = CleanupScan()
        for folder in folders {
            scan.duplicates += items(in: folder.duplicates, olderThan: nil)
            scan.installers += items(in: folder.installers, olderThan: now.addingTimeInterval(-installerAge))
                .filter { installerTypes.contains($0.url.pathExtension.lowercased()) }
        }
        return scan
    }

    /// Files and packages (an .app counts as one thing) under `root`. Hidden files and symlinks are left alone.
    private static func items(in root: URL, olderThan cutoff: Date?) -> [CleanupItem] {
        let keys: Set<URLResourceKey> = [.isRegularFileKey, .isPackageKey, .totalFileSizeKey, .contentModificationDateKey]
        guard let walk = FileManager.default.enumerator(at: root, includingPropertiesForKeys: Array(keys),
                                                        options: [.skipsHiddenFiles, .skipsPackageDescendants]) else { return [] }
        var found: [CleanupItem] = []
        for case let url as URL in walk {
            guard let values = try? url.resourceValues(forKeys: keys),
                  values.isRegularFile == true || values.isPackage == true else { continue }
            if let cutoff, (values.contentModificationDate ?? .distantFuture) > cutoff { continue }
            found.append(CleanupItem(url: url, bytes: values.isPackage == true ? size(of: url) : Int64(values.totalFileSize ?? 0)))
        }
        return found.sorted { $0.id.localizedStandardCompare($1.id) == .orderedAscending }
    }
}

extension CleanupScan {
    private static func size(of package: URL) -> Int64 {
        let walk = FileManager.default.enumerator(at: package, includingPropertiesForKeys: [.totalFileSizeKey])
        return (walk?.allObjects as? [URL] ?? []).reduce(0) {
            $0 + Int64((try? $1.resourceValues(forKeys: [.totalFileSizeKey]))?.totalFileSize ?? 0)
        }
    }
}

/// Nothing is ticked to start with, and files only ever go to the Trash.
struct CleanerPage: View {
    @State private var model: SorterModel
    @State private var scan: CleanupScan?
    @State private var picked = Set<String>()
    @State private var error: String?

    @MainActor init(model: SorterModel? = nil) {
        _model = State(initialValue: model ?? SorterModel())
    }

    var body: some View {
        CardForm {
            CardSection {
                HeroCard(.trash, title: "Cleaner",
                         subtitle: "Duplicates and old installers in your watched folders.",
                         learnMore: URL(string: "https://rays.a6n.ai/docs/app/sorter/")) {
                    HeroActions {
                        Button("Scan again") { Task { await load() } }
                    }
                }
            }
            if let error { ErrorLine(text: error) }
            if let scan {
                section("Duplicates", scan.duplicates, empty: "No duplicates.")
                section("Installers older than 30 days", scan.installers, empty: "No old installers.")
                HStack {
                    Spacer()
                    Button("Move \(picked.count) to Trash") { trash() }.disabled(picked.isEmpty)
                }
            } else {
                ProgressView().frame(maxWidth: .infinity)
            }
        }
        .navigationTitle("Cleaner")
        .task { await load() }
    }

    private func section(_ title: String, _ items: [CleanupItem], empty: String) -> some View {
        let total = items.reduce(0) { $0 + $1.bytes }.formatted(.byteCount(style: .file))
        return CardSection(items.isEmpty ? title : "\(title) (\(items.count), \(total))") {
            if items.isEmpty { Text(empty).foregroundStyle(.secondary).frame(minHeight: LayoutMetrics.cardRowMinHeight) }
            ForEach(items) { item in
                SettingRow(title: item.url.lastPathComponent,
                           hint: "\(item.url.deletingLastPathComponent().lastPathComponent) · \(item.bytes.formatted(.byteCount(style: .file)))") {
                    Toggle("Select \(item.url.lastPathComponent)", isOn: Binding(
                        get: { picked.contains(item.id) },
                        set: { on in if on { picked.insert(item.id) } else { picked.remove(item.id) } }))
                        .labelsHidden()
                        .toggleStyle(.checkbox)
                }
                .contextMenu { Button("Show in Finder") { NSWorkspace.shared.activateFileViewerSelecting([item.url]) } }
            }
        }
    }

    private func load() async {
        if model.status == nil { await model.refresh() }
        let folders = (model.status?.folders ?? []).map { folder in
            let root = URL(filePath: folder.path, directoryHint: .isDirectory)
            let installers = model.destination(for: folder, category: "Installers")
                .map { URL(filePath: $0, directoryHint: .isDirectory) } ?? root.appending(path: "Installers")
            return (duplicates: root.appending(path: "Duplicates"), installers: installers)
        }
        let found = await Task.detached { CleanupScan.run(folders: folders) }.value
        scan = found
        picked.formIntersection((found.duplicates + found.installers).map(\.id))
    }

    private func trash() {
        let items = ((scan?.duplicates ?? []) + (scan?.installers ?? [])).filter { picked.contains($0.id) }
        var failed: [String] = []
        for item in items {
            do { try FileManager.default.trashItem(at: item.url, resultingItemURL: nil) }
            catch { failed.append(item.url.lastPathComponent) }
        }
        error = failed.isEmpty ? nil : "Couldn't move to the Trash: \(failed.joined(separator: ", "))"
        picked = []
        Task { await load() }
    }
}
