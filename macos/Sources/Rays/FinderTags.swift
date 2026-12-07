import AppKit
import SwiftUI

/// Finder tags on finished downloads, and two ways to find the latest ones.
enum FinderTags {
    /// The tags a job's file gets: "Rays", and the site it came from when that is on.
    static func names(link: String, rays: Bool, site: Bool) -> [String] {
        var tags: [String] = []
        if rays { tags.append("Rays") }
        if site, let host = siteName(link) { tags.append(host) }
        return tags
    }

    static func siteName(_ link: String) -> String? {
        guard let url = URL(string: link), ["http", "https", "ftp"].contains(url.scheme?.lowercased() ?? ""),
              var host = url.host()?.lowercased(), !host.isEmpty else { return nil }
        if host.hasPrefix("www.") { host.removeFirst(4) }
        return host
    }

    /// Adds to the file's tags and keeps the ones it already has. Best effort: a volume without tags is not an error.
    static func add(_ tags: [String], to file: URL) {
        guard !tags.isEmpty else { return }
        var file = file
        let existing = (try? file.resourceValues(forKeys: [.tagNamesKey]))?.tagNames ?? []
        let merged = existing + tags.filter { !existing.contains($0) }
        var values = URLResourceValues()
        values.tagNames = merged
        try? file.setResourceValues(values)
    }

    /// The Finder search file for downloads of the last week, wherever the sorter filed them.
    static func latestSearch(in folder: URL) -> Data? {
        let query = #"kMDItemWhereFroms = "*" && kMDItemDateAdded >= $time.today(-7)"#
        let plist: [String: Any] = [
            "CompatibleVersion": 1,
            "RawQuery": query,
            "RawQueryDict": [
                "RawQuery": query,
                "SearchScopes": [folder.path(percentEncoded: false)],
                "FinderFilesOnly": true,
            ] as [String: Any],
        ]
        return try? PropertyListSerialization.data(fromPropertyList: plist, format: .xml, options: 0)
    }

    /// Saves the search where Finder lists saved searches, then opens it. Never inside a watched folder.
    @MainActor static func openLatestSearch(in folder: URL) -> Bool {
        let dir = FileManager.default.homeDirectoryForCurrentUser.appending(path: "Library/Saved Searches", directoryHint: .isDirectory)
        let file = dir.appending(path: "Latest downloads.savedSearch")
        guard let data = latestSearch(in: folder) else { return false }
        do {
            try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
            try data.write(to: file, options: .atomic)
        } catch {
            return false
        }
        return NSWorkspace.shared.open(file)
    }

    /// The newest finished file among `files`, by when it was last written.
    static func newest(_ files: [URL]) -> URL? {
        files.max { modified($0) < modified($1) }
    }

    private static func modified(_ file: URL) -> Date {
        (try? file.resourceValues(forKeys: [.contentModificationDateKey]))?.contentModificationDate ?? .distantPast
    }
}

struct FinderTagRows: View {
    @AppStorage(SettingsKey.tagRays) private var rays = false
    @AppStorage(SettingsKey.tagSite) private var site = false

    var body: some View {
        SettingRow(title: "Tag downloads in Finder", hint: "Adds the tag Rays, so Finder can list everything Rays downloaded.") {
            Toggle("Tag downloads in Finder", isOn: $rays)
                .toggleStyle(.switch)
                .labelsHidden()
        }
        SettingRow(title: "Also tag with the site", hint: "One tag per site, such as github.com. It adds up in Finder's tag list.") {
            Toggle("Also tag with the site", isOn: $site)
                .toggleStyle(.switch)
                .labelsHidden()
        }
    }
}
