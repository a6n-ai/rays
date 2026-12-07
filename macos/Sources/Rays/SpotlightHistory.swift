import CoreSpotlight
import Foundation
import UniformTypeIdentifiers

/// Puts finished downloads in Spotlight, so a download can be found by name or site even after its file is gone.
/// Only the site's name goes in, never the full link: signed links carry tokens.
enum SpotlightHistory {
    static let domain = "ai.a6n.rays.downloads"
    static let activity = CSSearchableItemActionType

    static func identifier(_ id: UInt64) -> String { "rays.job.\(id)" }

    /// The job id inside a Spotlight item's identifier, or nil for one that is not ours.
    static func jobID(_ identifier: String) -> UInt64? {
        identifier.hasPrefix("rays.job.") ? UInt64(identifier.dropFirst("rays.job.".count)) : nil
    }

    static func item(for job: JobView) -> CSSearchableItem {
        let set = CSSearchableItemAttributeSet(contentType: .item)
        set.displayName = job.name
        let host = URL(string: job.url)?.host()
        set.contentDescription = ["Downloaded with Rays", host.map { "from \($0)" }].compactMap { $0 }.joined(separator: " ")
        set.keywords = ["download", host].compactMap { $0 }
        return CSSearchableItem(uniqueIdentifier: identifier(job.id), domainIdentifier: domain, attributeSet: set)
    }

    static func add(_ jobs: [JobView]) {
        let items = jobs.filter(\.isDone).map { item(for: $0) }
        guard !items.isEmpty else { return }
        CSSearchableIndex.default().indexSearchableItems(items) { _ in }
    }

    static func remove(_ ids: [UInt64]) {
        guard !ids.isEmpty else { return }
        CSSearchableIndex.default().deleteSearchableItems(withIdentifiers: ids.map(identifier)) { _ in }
    }

    static func removeAll() {
        CSSearchableIndex.default().deleteSearchableItems(withDomainIdentifiers: [domain]) { _ in }
    }
}
