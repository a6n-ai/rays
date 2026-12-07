import Testing
@testable import Rays

struct SorterRowStateTests {
    private func folder(watching: Bool, binary: String? = nil) -> SorterFolder {
        SorterFolder(path: "/a", watching: watching, label: "local.sorter", agentBinary: binary)
    }

    @Test func watchingWithoutAIWarns() {
        let row = folder(watching: true).rowState(aiReady: false)
        #expect(row.subtitle == "Sorting by type only")
        #expect(row.status == .warning)
    }

    @Test func watchingWithAIIsFine() {
        let row = folder(watching: true).rowState(aiReady: true)
        #expect(row.subtitle == "Sorting new files")
        #expect(row.status == .ok)
    }

    @Test func pausedWinsOverAI() {
        let row = folder(watching: false).rowState(aiReady: false)
        #expect(row.subtitle == "Paused")
        #expect(row.status == .off)
    }

    @Test func oldCopyWinsOverAI() {
        let row = folder(watching: true, binary: "/Volumes/Rays/Rays.app/Contents/MacOS/sorter").rowState(aiReady: false)
        #expect(row.subtitle == "Old copy, needs update")
        #expect(row.status == .warning)
    }
}
