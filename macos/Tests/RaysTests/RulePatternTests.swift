import Testing
@testable import Rays

@Suite struct RulePatternTests {
    @Test(arguments: [
        ("SSFB_BILL_20260312.csv", "SSFB_BILL_*.csv"),
        ("report-2026-03-12.pdf", "report-*.pdf"),
        ("IMG_0042 (2).jpg", "IMG_* (*).jpg"),
        ("holiday.mp4", "holiday.mp4"),
        ("backup2026", "backup*"),
    ])
    func numbersBecomeStars(name: String, pattern: String) {
        #expect(SorterRuleDraft.pattern(for: name) == pattern)
    }
}
