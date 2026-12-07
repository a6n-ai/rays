import SwiftUI

/// The user's own rules: a file name pattern and the folder it goes to. They work without Apple's model.
struct SorterRulesSection: View {
    @Bindable var sorter: SorterModel
    @FocusState private var folderFocused: Bool

    private var rules: [SorterRule] { sorter.status?.rules ?? [] }
    private var canAdd: Bool {
        !sorter.busy && !sorter.loadFailed && !sorter.ruleDraft.pattern.trimmingCharacters(in: .whitespaces).isEmpty
            && !sorter.ruleDraft.folder.trimmingCharacters(in: .whitespaces).isEmpty
    }

    var body: some View {
        Section {
            ForEach(Array(rules.enumerated()), id: \.element.pattern) { index, rule in
                CardRow(title: rule.pattern, subtitle: "Goes to \(rule.folder)") {
                    Image(systemName: "arrow.turn.down.right").foregroundStyle(.secondary).accessibilityHidden(true)
                } trailing: {
                    RowIcon("minus.circle", "Remove rule \(rule.pattern)", tint: .secondary) {
                        Task { await sorter.removeRule(rule.pattern) }
                    }
                    .disabled(sorter.busy)
                }
                .cardRow(index == 0 ? .first : .middle)
            }
            HStack(spacing: 8) {
                TextField("File name pattern", text: $sorter.ruleDraft.pattern, prompt: Text("report_*.csv"))
                Image(systemName: "arrow.right").foregroundStyle(.secondary).accessibilityHidden(true)
                TextField("Folder", text: $sorter.ruleDraft.folder, prompt: Text("Work/Billing"))
                    .focused($folderFocused)
                Button("Add rule", action: add).disabled(!canAdd)
            }
            .labelsHidden()
            .textFieldStyle(.roundedBorder)
            .controlSize(.small)
            .onSubmit(add)
            .onChange(of: sorter.ruleDraft.filled) { folderFocused = true }
            .frame(minHeight: LayoutMetrics.cardRowMinHeight)
            .cardRow(rules.isEmpty ? .only : .last)
        } header: {
            VStack(alignment: .leading, spacing: 2) {
                Text("Your rules").font(.headline).foregroundStyle(.primary)
                Text("* matches anything. Write from:github.com to match files that came from a site. These run first and need no AI.")
                    .font(.callout).foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
    }

    private func add() {
        guard canAdd else { return }
        Task {
            if await sorter.addRule(pattern: sorter.ruleDraft.pattern, folder: sorter.ruleDraft.folder) {
                sorter.ruleDraft.pattern = ""
                sorter.ruleDraft.folder = ""
            }
        }
    }
}
