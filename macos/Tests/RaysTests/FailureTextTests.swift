import Testing
@testable import Rays

@MainActor
struct FailureTextTests {
    @Test(arguments: [400, 401, 403]) func signInStatusesSayWhatToDo(code: Int) {
        let text = JobRow.humanFailure("HTTP \(code)", url: "https://a.test/f", sentLogin: false)
        #expect(text == "May need sign-in (\(code)): turn on site logins in the browser extension, then add it again")
    }

    @Test func refusedLoginAsksForAFreshOne() {
        #expect(JobRow.humanFailure("HTTP 400", url: "https://a.test/f", sentLogin: true) == "Sign-in refused (400): add it again from your browser")
    }

    @Test func otherStatusesKeepTheirText() {
        #expect(JobRow.humanFailure("HTTP 404", url: "https://a.test/f", sentLogin: false) == "Not found on the server (404)")
        #expect(JobRow.humanFailure("HTTP 403", url: "s3://bucket/key", sentLogin: false) == "Access denied (403)")
    }

    @Test func aSiteChecksumMismatchSaysHowToKeepTheFile() {
        let text = JobRow.humanFailure("Checksum didn't match the site's checksum file", url: "https://a.test/f", sentLogin: false)
        #expect(text.hasPrefix("Doesn't match the site's checksum file"))
        #expect(text.contains("Turn that check off"))
        #expect(JobRow.humanFailure("Checksum didn't match", url: "https://a.test/f", sentLogin: false) == "Checksum didn't match, file deleted")
    }
}
