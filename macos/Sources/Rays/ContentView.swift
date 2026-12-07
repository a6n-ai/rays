import AppKit
import SwiftUI

struct ContentView: View {
    @Environment(EngineModel.self) private var model
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @State private var destination: Destination? = .home
    /// The last sidebar folder, restored on launch the way Apple's apps reopen where you left off.
    @AppStorage("lastFolder") private var lastFolder = ""
    @State private var isDropTargeted = false
    @State private var drafts = QueueDrafts()
    /// Links taken from the current drag. A browser drop can carry both a URL and a String for the same link.
    @State private var droppedLinks = Set<String>()
    @State private var query = ""
    @State private var nav = NavHistory()

    private var trimmedQuery: String { query.trimmingCharacters(in: .whitespacesAndNewlines) }

    var body: some View {
        @Bindable var bound = model
        return NavigationSplitView {
            SidebarView(selection: $destination)
                // On the sidebar column (not the split view) so the field doesn't take toolbar space.
                .searchable(text: $query, placement: .sidebar, prompt: "Search")
                .onAppear {
                    let path = lastFolder
                    if path == "sorter" {
                        destination = .sorter
                    } else if path == "cleaner" {
                        destination = .cleaner
                    } else if path == "cloud" {
                        destination = .cloud
                    } else if path == "schedules" {
                        destination = .schedules
                    } else if path == "queues" {
                        destination = .queues
                    } else if path == "speed" {
                        destination = .speed
                    } else if path == "stats" {
                        destination = .stats
                    } else if path == "shortcuts" {
                        destination = .shortcuts
                    } else if path == "general" {
                        destination = .general
                    } else if path == "ai" {
                        destination = .ai
                    } else if path == "browsers" {
                        destination = .browsers
                    } else if path == "home" {
                        destination = .home
                    } else if path == "models" {
                        destination = .models
                    } else if !path.isEmpty, FileManager.default.fileExists(atPath: path) {
                        destination = .folder(URL(filePath: path, directoryHint: .isDirectory))
                    }
                    if let requested = model.requestedDestination {
                        destination = requested
                        model.requestedDestination = nil
                    }
                    nav.visit(destination)
                }
                .onChange(of: model.pendingAdd) { _, new in if new != nil { destination = .downloads } }
                .onChange(of: model.requestedDestination) { _, new in
                    guard let new else { return }
                    destination = new
                    model.requestedDestination = nil
                }
                .onChange(of: destination) { _, new in
                    nav.visit(new)
                    switch new {
                    case .folder(let url)?: lastFolder = url.path(percentEncoded: false)
                    case .sorter?: lastFolder = "sorter"
                    case .cleaner?: lastFolder = "cleaner"
                    case .cloud?: lastFolder = "cloud"
                    case .models?: lastFolder = "models"
                    case .queues?: lastFolder = "queues"
                    case .schedules?: lastFolder = "schedules"
                    case .speed?: lastFolder = "speed"
                    case .stats?: lastFolder = "stats"
                    case .shortcuts?: lastFolder = "shortcuts"
                    case .home?: lastFolder = "home"
                    case .general?: lastFolder = "general"
                    case .ai?: lastFolder = "ai"
                    case .browsers?: lastFolder = "browsers"
                    default: lastFolder = ""
                    }
                }
        } detail: {
            detail
                .toolbar {
                    ToolbarItem(placement: .navigation) {
                        NavButtons { destination = $0.destination }
                    }
                    .sharedBackgroundVisibility(.hidden)
                }
                // Animations stay on the overlays: on `detail` they would animate the Lists' row diffs, which crashed
                // inside AppKit's table updates (NSGestureRecognizer detach on a torn-down row, 0.1.24).
                .overlay(alignment: .top) {
                    VStack(spacing: 0) { UpdatePill(); RemovalPillView() }
                        .animation(reduceMotion ? nil : .smooth, value: Updater.shared.showsPill)
                        .animation(reduceMotion ? nil : .smooth, value: model.removalPill)
                }
                .overlay(alignment: .top) {
                    CountdownBanner()
                        .animation(reduceMotion ? nil : .smooth, value: QueueActions.shared.countdown != nil)
                }
        }
        .environment(nav)
        .frame(minWidth: 640, idealWidth: 760, minHeight: 560, idealHeight: 720)
        .overlay {
            if isDropTargeted {
                DropPanel()
                    .transition(.opacity.combined(with: .scale(scale: 0.9)))
            }
        }
        .animation(reduceMotion ? nil : .smooth, value: isDropTargeted)
        .dropDestination(for: URL.self) { urls, _ in
            accept(urls.compactMap(Links.fromFile))
        } isTargeted: { setTargeted($0) }
        .dropDestination(for: String.self) { texts, _ in
            accept(texts.flatMap(Links.inText))
        } isTargeted: { setTargeted($0) }
        .task(id: model.generation) { await model.run() }
        .task(id: model.generation) {
            while !Task.isCancelled {
                model.refreshSpeed()
                try? await Task.sleep(for: .seconds(30 * 60))
            }
        }
        .confirmationDialog(model.confirmTestTitle,
                            isPresented: $bound.confirmHotspot, titleVisibility: .visible) {
            Button("Run test") { Task { await model.runSpeedTest(force: true) } }
            Button("Cancel", role: .cancel) {}
        }
        .alert("Let Rays test your speed a few times each night for a week? About 1 GB in total.",
               isPresented: $bound.nightPromptShown) {
            Button("Allow") { model.answerNightPrompt(allow: true) }
            Button("Not now", role: .cancel) { model.answerNightPrompt(allow: false) }
        }
        .onChange(of: model.queues.map(\.config)) { drafts.reconcile(model.queues) }
        .onReceive(NotificationCenter.default.publisher(for: .openSorter)) { _ in destination = .sorter }
        .onReceive(NotificationCenter.default.publisher(for: .openCloud)) { _ in destination = .cloud }
        .onReceive(NotificationCenter.default.publisher(for: .openDownloads)) { _ in destination = .downloads }
    }

    @ViewBuilder private var detail: some View {
        if !trimmedQuery.isEmpty {
            SearchView(query: trimmedQuery) { folder in
                destination = .folder(folder)
                query = ""
            }
        } else {
            Group {
                switch destination {
                case .folder(let folder)?:
                    FolderView(root: EngineModel.downloadsURL, folder: folder) { destination = .downloads }
                case .sorter?:
                    SorterView()
                case .cleaner?:
                    CleanerPage()
                case .cloud?:
                    CloudView()
                case .models?:
                    ModelsView()
                case .speed?:
                    SpeedPage()
                case .stats?:
                    StatsPage()
                case .shortcuts?:
                    ShortcutsPage()
                case .home?:
                    HomePage(selection: $destination)
                case .general?:
                    GeneralPage()
                case .ai?:
                    AIPage()
                case .browsers?:
                    BrowsersPage()
                case .schedules?:
                    SchedulesPage(isDropTargeted: isDropTargeted, drafts: drafts)
                case .queues?:
                    QueuesPage(isDropTargeted: isDropTargeted, drafts: drafts)
                default:
                    DownloadsView(isDropTargeted: isDropTargeted)
                }
            }
            .scrollContentBackground(.hidden)
            .background(Color.pageBackground)
            .id(destination)
            .transition(.opacity)
            .animation(reduceMotion ? nil : .easeInOut(duration: 0.18), value: destination)
        }
    }

    private func setTargeted(_ targeted: Bool) {
        if targeted { droppedLinks = [] }
        isDropTargeted = targeted
    }

    private func accept(_ links: [String]) -> Bool {
        guard !links.isEmpty else { return false }
        let fresh = links.filter { droppedLinks.insert($0).inserted }
        if !fresh.isEmpty { model.add(fresh.joined(separator: "\n")) }
        return true
    }
}

/// The Downloads hero's buttons: Clear Finished, and a ••• menu with the speed limit and the folder.
struct DownloadsHeroActions: View {
    @Environment(EngineModel.self) private var model
    @AppStorage(SettingsKey.speedLimit) private var speedLimit = 0

    private var hasFinished: Bool { model.jobs.contains(where: \.isDone) }

    var body: some View {
        HeroActions {
            Button("Clear finished", action: clearFinished)
                .disabled(!hasFinished)
                .help("Remove finished downloads from the list. Files stay on disk.")
            HeroMenu {
                Menu(speedLimit > 0 ? "Speed limited to \(SpeedPreset.text(speedLimit))" : "Speed limit") {
                    ForEach(SpeedPreset.all) { preset in
                        Button {
                            model.setSpeedLimit(preset.bytes)
                        } label: {
                            if preset.bytes == speedLimit {
                                Label(preset.title, systemImage: "checkmark")
                            } else {
                                Text(preset.title)
                            }
                        }
                    }
                }
                Button("Show latest download in Finder") { model.revealLatest() }
                    .disabled(!hasFinished)
                Button("Last 7 days of downloads in Finder") { model.openLatestSearch() }
                Button("Open Downloads folder in Finder") { NSWorkspace.shared.open(EngineModel.downloadsURL) }
            }
        }
    }

    private func clearFinished() {
        for job in model.jobs where job.isDone { model.remove(job.id, deletePartial: false) }
    }
}

/// One glass capsule holding equal-width icon buttons; both toolbar groups use it so they match.
struct ToolbarIconGroup<Content: View>: View {
    @ViewBuilder var content: Content

    var body: some View {
        HStack(spacing: 2) { content }
            .padding(3)
            .glassEffect(.regular, in: .capsule)
    }
}

/// Every toolbar glyph: same point size, weight, frame and hover effect, so the two groups line up.
struct ToolbarIcon: View {
    let symbol: String
    let title: String
    var tint: Color = .primary
    var selected = false
    @State private var hovering = false
    @Environment(\.isEnabled) private var isEnabled
    @Environment(\.accessibilityReduceMotion) private var reduceMotion

    var body: some View {
        Image(systemName: symbol)
            .font(.system(size: 15, weight: .medium))
            .symbolRenderingMode(.hierarchical)
            .foregroundStyle(selected ? Color.accentColor : tint)
            .frame(width: 34, height: 28)
            .background {
                Capsule()
                    .fill(selected ? AnyShapeStyle(.tint.opacity(0.2)) : AnyShapeStyle(.primary.opacity(hovering && isEnabled ? 0.08 : 0)))
            }
            .contentShape(Capsule())
            .onHover { hovering = $0 }
            .animation(reduceMotion ? nil : .smooth(duration: 0.15), value: hovering)
            .accessibilityLabel(title)
            .accessibilityAddTraits(selected ? .isSelected : [])
    }
}

struct GlassSymbol: View {
    let systemName: String

    var body: some View {
        Image(systemName: systemName)
            .font(.system(size: 36))
            .frame(width: 88, height: 88)
            .glassEffect(.regular, in: .circle)
    }
}

struct EmptyState: View {
    let symbol: String
    let title: String
    var message: String?

    var body: some View {
        VStack(spacing: LayoutMetrics.gap) {
            GlassSymbol(systemName: symbol)
            Text(title)
                .font(.headline)
                .foregroundStyle(.primary)
            if let message {
                Text(message)
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.center)
                    .frame(maxWidth: 320)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        // Sits a little above the true centre of the area above the bar, which reads as centred.
        .padding(.bottom, LayoutMetrics.margin)
    }
}

/// Non-blocking: no scrim, and it never takes hits from the drag.
private struct DropPanel: View {
    var body: some View {
        VStack(spacing: 12) {
            Image(systemName: "arrow.down.circle")
                .font(.system(size: 48))
            Text("Drop to download")
                .font(.headline)
        }
        .frame(width: 280, height: 160)
        .glassEffect(.regular, in: .rect(cornerRadius: 24))
        .allowsHitTesting(false)
    }
}


extension Notification.Name {
    static let focusAddBar = Notification.Name("ai.a6n.rays.focusAddBar")
    static let openDownloads = Notification.Name("ai.a6n.rays.openDownloads")
    static let openCloud = Notification.Name("ai.a6n.rays.openCloud")
    static let openMainWindow = Notification.Name("ai.a6n.rays.openMainWindow")
}

/// First-run / empty Downloads: the three ways to start a download, as glass tiles of equal size.
/// Glass sits only on things you can press; the background stays the window's material.
struct WelcomeEmpty: View {
    @Environment(EngineModel.self) private var model
    @Namespace private var glass

    var body: some View {
        VStack(spacing: 28) {
            VStack(spacing: LayoutMetrics.gap) {
                Image(nsImage: NSApp.applicationIconImage)
                    .resizable()
                    .frame(width: 96, height: 96)
                    .shadow(color: .black.opacity(0.18), radius: 12, y: 6)
                    .accessibilityHidden(true)
                Text("Ready when you are")
                    .font(.headline)
                Text("Add a link and Rays downloads it in parts, resumes if it stops, and files it when it's done.")
                    .foregroundStyle(.secondary)
                    .multilineTextAlignment(.center)
                    .frame(maxWidth: 380)
            }

            GlassEffectContainer(spacing: 12) {
                HStack(spacing: 12) {
                    tile("link", .blue, "Paste links", "Any format, ⌘L") {
                        NotificationCenter.default.post(name: .focusAddBar, object: nil)
                    }
                    tile("tray.and.arrow.down", .green, "Drop files", "Links or .webloc", action: nil)
                    tile("puzzlepiece.extension", .purple, "From your browser", "Right-click a link") {
                        model.requestedDestination = .browsers
                    }
                }
            }
        }
        .padding(.horizontal, LayoutMetrics.margin)
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .padding(.bottom, LayoutMetrics.margin)
    }

    @ViewBuilder
    private func tile(_ symbol: String, _ color: Color, _ title: String, _ hint: String,
                      action: (() -> Void)?) -> some View {
        let label = VStack(spacing: 8) {
            Image(systemName: symbol)
                .font(.system(size: 22, weight: .medium))
                .foregroundStyle(color)
                .frame(height: 26)
            Text(title)
                .font(.callout.weight(.semibold))
            Text(hint)
                .font(.subheadline)
                .foregroundStyle(.secondary)
        }
        .frame(width: 140, height: 104)
        .contentShape(RoundedRectangle(cornerRadius: 20))

        if let action {
            Button(action: action) { label }
                .buttonStyle(.plain)
                .glassEffect(.regular.interactive(), in: .rect(cornerRadius: 20))
                .glassEffectID(title, in: glass)
                .accessibilityLabel("\(title), \(hint)")
        } else {
            // Not a button: dropping works anywhere on the window, this only says so.
            label
                .glassEffect(.regular, in: .rect(cornerRadius: 20))
                .glassEffectID(title, in: glass)
                .accessibilityElement(children: .combine)
        }
    }
}

extension Color {
    /// A light gray page in light mode, so white cards stand out like System Settings; near black in dark mode so cards stay visible.
    static let pageBackground = Color(nsColor: NSColor(name: nil) { appearance in
        appearance.bestMatch(from: [.aqua, .darkAqua]) == .aqua ? NSColor(white: 0.93, alpha: 1) : NSColor(white: 0.08, alpha: 1)
    })
}
