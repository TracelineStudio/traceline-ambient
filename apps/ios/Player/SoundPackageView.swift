import SwiftUI

struct SoundPackageView: View {
    @ObservedObject var player: PlayerModel
    @ObservedObject var package: SoundPackage
    @Environment(\.dismiss) private var dismiss
    @State private var confirmsRemoval = false

    var body: some View {
        NavigationStack {
            List {
                Section {
                    Text("Built-in sounds work offline without a download. The optional sound package adds recorded instruments for scores that ask for them.")
                    if let release = package.release {
                        LabeledContent("Version", value: release.version)
                        let size = "\(release.soundfont.bytes.formatted()) bytes"
                        LabeledContent("Download size", value: size)
                            .accessibilityElement(children: .ignore)
                            .accessibilityLabel("Download size")
                            .accessibilityValue(size)
                            .accessibilityIdentifier("package-size")
                    }
                }
                Section {
                    LabeledContent("On this iPhone", value: installedText)
                        .accessibilityElement(children: .ignore)
                        .accessibilityLabel("On this iPhone")
                        .accessibilityValue(installedText)
                        .accessibilityIdentifier("package-installed")
                    LabeledContent("Current run", value: activeText)
                        .accessibilityElement(children: .ignore)
                        .accessibilityLabel("Current run")
                        .accessibilityValue(activeText)
                        .accessibilityIdentifier("package-active")
                } footer: {
                    Text("Installing or removing the package does not change a playing or paused run. A fresh Play uses what’s installed then.")
                }
                Section {
                    actions
                } footer: {
                    Text("Downloads only on Wi-Fi while the app is open. An installed package works offline.")
                }
                Section {
                    NavigationLink("Sound package credits") { SoundPackageCredits() }
                        .accessibilityIdentifier("package-credits")
                }
            }
            .navigationTitle("Sound package")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar { Button("Done") { dismiss() } }
            .task { await package.refresh() }
            .confirmationDialog("Remove the sound package?", isPresented: $confirmsRemoval,
                                titleVisibility: .visible) {
                Button("Remove", role: .destructive, action: package.remove)
                Button("Cancel", role: .cancel) {}
            } message: {
                Text("This frees up storage. It doesn’t change your current run.")
            }
        }
    }

    private var installedText: String {
        switch package.installed {
        case .installed: "Installed"
        case .unusable: "Can’t use saved file"
        case .absent: "Not installed"
        case nil: "Checking…"
        }
    }

    private var activeText: String {
        switch player.activeSounds {
        case .builtIn: "Built-in sounds"
        case .package(let version): "Sound package \(version)"
        case .packageUnavailable: "Built-in sounds (package unavailable)"
        case nil: player.preparing ? "Preparing…" : "No active run"
        }
    }

    @ViewBuilder private var actions: some View {
        switch package.phase {
        case .checking: ProgressView("Checking storage…")
        case .downloading(let completed):
            if let bytes = package.release?.soundfont.bytes {
                ProgressView(value: Double(completed), total: Double(bytes)) {
                    Text("Downloading sound package")
                } currentValueLabel: {
                    Text((Double(completed) / Double(bytes)).formatted(.percent.precision(.fractionLength(0))))
                        .monospacedDigit()
                }
                .accessibilityIdentifier("package-progress")
            }
        case .verifying: ProgressView("Verifying sound package…")
        case .installing: ProgressView("Installing sound package…")
        case .cancelling: ProgressView("Cancelling…")
        case .removing: ProgressView("Removing sound package…")
        case .failed(let reason): Text(reason).foregroundStyle(.secondary)
        case .cancelled: Text("Download cancelled.").foregroundStyle(.secondary)
        case .idle: EmptyView()
        }
        if package.phase.canCancel {
            Button("Cancel", action: package.cancel)
                .accessibilityIdentifier("package-cancel")
        }
        if package.phase.canChangeInstall {
            if package.release == nil {
                Text("The sound package is unavailable in this build.")
            } else if let status = package.installed {
                if status != .installed {
                    Button(package.phase == .idle ? "Download sound package" : "Retry", action: package.download)
                        .accessibilityIdentifier("package-download")
                }
                if status != .absent {
                    Button("Remove sound package", role: .destructive) { confirmsRemoval = true }
                        .accessibilityIdentifier("package-remove")
                }
            }
        }
    }
}

private struct SoundPackageCredits: View {
    private var licence: String {
        guard let url = Bundle.main.url(forResource: "MuseScore_General_License", withExtension: "md"),
              let text = try? String(contentsOf: url, encoding: .utf8) else { return "Credits are unavailable." }
        return text
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 16) {
                Text("\(TracelineAmbientApp.productName) SoundFont")
                    .font(.headline)
                Text("The general sound package uses instruments selected from MuseScore_General. It does not include the separate detailed piano bank.")
                Text(licence)
                    .textSelection(.enabled)
                    .accessibilityIdentifier("package-attributions")
            }
            .frame(maxWidth: 560, alignment: .leading)
            .padding(20)
        }
        .navigationTitle("Sound package credits")
        .navigationBarTitleDisplayMode(.inline)
    }
}
