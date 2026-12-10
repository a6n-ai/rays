import Foundation
import Testing
@testable import Rays

private final class BlockedSite: URLProtocol {
    override class func canInit(with request: URLRequest) -> Bool { true }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }
    override func stopLoading() {}
    override func startLoading() {
        let blocked = request.url!.host == "blocked.test"
        let response = HTTPURLResponse(url: request.url!, statusCode: blocked ? 403 : 200, httpVersion: nil, headerFields: nil)!
        client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
        client?.urlProtocol(self, didLoad: Data((blocked ? "Website Blocked" : "zip").utf8))
        client?.urlProtocolDidFinishLoading(self)
    }
}

struct UpdateDownloadTests {
    private let session: URLSession = {
        let config = URLSessionConfiguration.ephemeral
        config.protocolClasses = [BlockedSite.self]
        return URLSession(configuration: config)
    }()

    @Test func aBlockedSiteFallsBackToTheNextLink() async throws {
        let links = [URL(string: "https://blocked.test/Rays.zip")!, URL(string: "https://github.test/Rays.zip")!]
        let file = try await Updater.download(links, session: session)
        defer { try? FileManager.default.removeItem(at: file) }
        #expect(try String(contentsOf: file, encoding: .utf8) == "zip")
        await #expect(throws: URLError.self) { try await Updater.download([links[0]], session: session) }
    }

    @Test func aReleaseCarriesBothZipLinks() throws {
        let json = #"{"tag_name":"v9.0.0","html_url":"https://github.test/r","assets":[{"name":"Rays-9.0.0.zip","browser_download_url":"https://github.test/Rays-9.0.0.zip","digest":"sha256:ab"}]}"#
        let release = try Updater.parse(Data(json.utf8))
        #expect(release.zip?.host == "rays.a6n.ai")
        #expect(release.zipDirect?.absoluteString == "https://github.test/Rays-9.0.0.zip")
    }
}
