import Testing
@testable import Rays

@Suite struct SpotlightHistoryTests {
    @Test func identifiersRoundTripAndForeignOnesAreIgnored() {
        #expect(SpotlightHistory.jobID(SpotlightHistory.identifier(42)) == 42)
        #expect(SpotlightHistory.jobID("other.42") == nil)
        #expect(SpotlightHistory.jobID("rays.job.x") == nil)
    }
}
