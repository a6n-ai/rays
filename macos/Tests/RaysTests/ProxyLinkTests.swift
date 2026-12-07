import Testing
@testable import Rays

@Suite struct ProxyLinkTests {
    @Test(arguments: ["", "  ", "socks5h://127.0.0.1:1080", "http://proxy.example:8080", "https://p.example", "socks5://localhost:9050"])
    func acceptsProxyLinksAndEmpty(link: String) {
        #expect(ProxyLink.problem(link) == nil)
    }

    @Test(arguments: ["proxy.example:8080", "ftp://p.example", "socks5h://user:pw@p.example:1080", "http://user@p.example", "http://", "not a link"])
    func refusesAnythingElse(link: String) {
        #expect(ProxyLink.problem(link) != nil)
    }
}
