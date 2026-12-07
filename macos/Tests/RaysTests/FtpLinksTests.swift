import Testing
@testable import Rays

@Suite struct FtpLinksTests {
    @Test func ftpLinksAreFoundAndSftpOnesAreNot() {
        #expect(Links.inText("get ftp://files.example.com/pub/a.zip now") == ["ftp://files.example.com/pub/a.zip"])
        #expect(Links.inText("sftp://files.example.com/a.zip").isEmpty)
        #expect(Links.inText("https://a.example/x.zip ftp://b.example/y.zip") == ["https://a.example/x.zip", "ftp://b.example/y.zip"])
    }

    @Test func aCopiedFtpFileLinkIsOffered() {
        #expect(ClipboardWatcher.looksLikeDownload("ftp://files.example.com/pub/a.zip"))
    }
}
