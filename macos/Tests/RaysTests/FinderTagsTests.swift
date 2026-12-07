import Foundation
import Testing
@testable import Rays

@Suite struct FinderTagsTests {
    @Test func namesFollowTheTwoSwitchesAndSkipOtherSchemes() {
        #expect(FinderTags.names(link: "https://www.GitHub.com/a/b.zip?t=1", rays: true, site: true) == ["Rays", "github.com"])
        #expect(FinderTags.names(link: "https://github.com/a", rays: true, site: false) == ["Rays"])
        #expect(FinderTags.names(link: "s3://bucket/key", rays: false, site: true).isEmpty)
        #expect(FinderTags.names(link: "https://github.com/a", rays: false, site: false).isEmpty)
    }

    @Test func addingKeepsTheTagsAFileAlreadyHas() throws {
        let file = FileManager.default.temporaryDirectory.appending(path: "tags-\(UUID().uuidString).txt")
        try "x".write(to: file, atomically: true, encoding: .utf8)
        defer { try? FileManager.default.removeItem(at: file) }
        FinderTags.add(["Mine"], to: file)
        FinderTags.add(["Rays", "Mine"], to: file)
        let tags = try file.resourceValues(forKeys: [.tagNamesKey]).tagNames ?? []
        #expect(Set(tags) == ["Mine", "Rays"])
        #expect(tags.count == 2)
    }

    @Test func theSavedSearchScopesToTheDownloadsFolderAndParses() throws {
        let data = try #require(FinderTags.latestSearch(in: URL(filePath: "/Users/x/Downloads")))
        let plist = try #require(PropertyListSerialization.propertyList(from: data, format: nil) as? [String: Any])
        let dict = try #require(plist["RawQueryDict"] as? [String: Any])
        #expect(dict["SearchScopes"] as? [String] == ["/Users/x/Downloads"])
        #expect((plist["RawQuery"] as? String)?.contains("kMDItemWhereFroms") == true)
    }

    @Test func newestPicksTheLastWrittenFile() throws {
        let dir = FileManager.default.temporaryDirectory.appending(path: "newest-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: dir) }
        let old = dir.appending(path: "old"), new = dir.appending(path: "new")
        for file in [old, new] { try "x".write(to: file, atomically: true, encoding: .utf8) }
        try FileManager.default.setAttributes([.modificationDate: Date(timeIntervalSinceNow: -3600)], ofItemAtPath: old.path)
        #expect(FinderTags.newest([old, new]) == new)
        #expect(FinderTags.newest([]) == nil)
    }
}
