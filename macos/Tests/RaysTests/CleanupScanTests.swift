import Foundation
import Testing
@testable import Rays

struct CleanupScanTests {
    @Test func listsAllDuplicatesButOnlyOldInstallers() throws {
        let fm = FileManager.default
        let root = fm.temporaryDirectory.appending(path: "cleanup-\(UUID().uuidString)")
        defer { try? fm.removeItem(at: root) }
        let now = Date.now
        func file(_ path: String, daysOld: Double) throws {
            let url = root.appending(path: path)
            try fm.createDirectory(at: url.deletingLastPathComponent(), withIntermediateDirectories: true)
            try Data("abc".utf8).write(to: url)
            try fm.setAttributes([.modificationDate: now.addingTimeInterval(-daysOld * 86400)], ofItemAtPath: url.path(percentEncoded: false))
        }
        try file("Duplicates/Work/new.pdf", daysOld: 0)
        try file("Duplicates/.sorter", daysOld: 99)
        try file("Installers/Apps/old.dmg", daysOld: 31)
        try file("Installers/Apps/fresh.dmg", daysOld: 29)
        try file("Installers/Apps/notes.txt", daysOld: 99)
        try file("Work/keep.pdf", daysOld: 99)

        let scan = CleanupScan.run(folders: [(root.appending(path: "Duplicates"), root.appending(path: "Installers"))], now: now)
        #expect(scan.duplicates.map(\.url.lastPathComponent) == ["new.pdf"])
        #expect(scan.installers.map(\.url.lastPathComponent) == ["old.dmg"])
        #expect(scan.installers.first?.bytes == 3)
    }
}
