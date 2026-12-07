import Foundation
import Testing
@testable import Rays

@Suite struct AfterDownloadTests {
    @Test func passesTheFileAsOneArgumentAndLeavesTheShellOut() async throws {
        let dir = FileManager.default.temporaryDirectory.appending(path: "after-\(UUID().uuidString)")
        try FileManager.default.createDirectory(at: dir, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: dir) }
        let out = dir.appending(path: "out.txt")
        let script = dir.appending(path: "hook.sh")
        try "#!/bin/sh\nprintf '%s|%s|%s|%s' \"$#\" \"$1\" \"$RAYS_NAME\" \"$RAYS_URL\" > '\(out.path)'\n".write(to: script, atomically: true, encoding: .utf8)
        try FileManager.default.setAttributes([.posixPermissions: 0o755], ofItemAtPath: script.path)
        let nasty = dir.appending(path: "a $(touch pwned) ; 'b'.zip")
        let result = await AfterDownload.run(script.path, file: nasty, name: "a.zip", link: "https://u:p@example.com/a.zip?token=1")
        #expect(result == nil)
        let text = try String(contentsOf: out, encoding: .utf8)
        #expect(text == "1|\(nasty.path)|a.zip|https://example.com/a.zip")
        #expect(!FileManager.default.fileExists(atPath: dir.appending(path: "pwned").path))
    }

    @Test func reportsAFailingOrMissingProgram() async {
        let file = URL(filePath: "/tmp/x")
        #expect(await AfterDownload.run("/usr/bin/false", file: file, name: "x", link: "") == "it exited with 1")
        #expect(await AfterDownload.run("/no/such/program", file: file, name: "x", link: "") == "couldn't start it (is it executable?)")
    }
}
