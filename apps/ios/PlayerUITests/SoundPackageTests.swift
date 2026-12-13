import XCTest

final class SoundPackageTests: XCTestCase {
    func testBuiltInPlaybackAndPackageCreditsNeedNoDownload() throws {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launch()
        app.buttons["play"].tap()
        XCTAssertTrue(app.staticTexts["Playing"].waitForExistence(timeout: 10))
        openPackage(app, captureSettings: true)
        assertValue("Built-in sounds", in: "package-active", app: app)
        assertValue(in: "package-size", app: app) { value in
            value.hasSuffix(" bytes") && value.filter(\.isNumber) == "144473860"
        }
        XCTAssertTrue(app.buttons["package-download"].waitForExistence(timeout: 5))
        XCTAssertFalse(app.buttons["package-cancel"].exists)
        keep("Optional package and built-in run")
        app.buttons["package-credits"].tap()
        let credits = app.staticTexts["package-attributions"]
        XCTAssertTrue(credits.waitForExistence(timeout: 5))
        XCTAssertTrue(credits.label.contains("Frank Wen"))
        XCTAssertTrue(credits.label.contains("Permission is hereby granted"))
        keep("Bundled Sound package credits")
    }

    func testPublishedPackageSurvivesRelaunchAndRemovalDoesNotChangePausedRun() throws {
        try XCTSkipUnless(ProcessInfo.processInfo.environment["LIVE_SOUND_PACKAGE"] == "1",
                          "Run explicitly on a clean Simulator to download the published 145 MB asset.")
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments += ["--observe-mixer"]
        app.launch()
        app.buttons["score-chapel"].tap()
        waitUntil("Chapel is already playing before Download") { self.seconds(app) > 0 }
        let playingAt = seconds(app)
        openPackage(app)
        assertValue("Built-in sounds", in: "package-active", app: app)
        app.buttons["package-download"].tap()
        XCTAssertTrue(app.buttons["package-remove"].waitForExistence(timeout: 120))
        assertValue("Built-in sounds", in: "package-active", app: app)
        keep("Package installed while Chapel still uses built-in sounds")
        closePackage(app)
        XCTAssertEqual(app.staticTexts["playback-state"].label, "Playing")
        XCTAssertGreaterThan(seconds(app), playingAt)
        app.terminate()
        app.launch()
        app.buttons["score-chapel"].tap()
        waitUntil("Chapel advances on the saved package") { self.seconds(app) >= 3 }
        let previousDrain = try XCTUnwrap(mixerDrain(app))
        app.buttons["pause"].tap()
        XCTAssertTrue(app.staticTexts["Paused"].waitForExistence(timeout: 5))
        waitUntil("The sampled run presents its Pause fade before reading the held clock") {
            self.mixerDrain(app) == previousDrain + 1
        }
        let heldAt = seconds(app)
        XCTAssertGreaterThan(heldAt, 0)
        openPackage(app)
        assertValue("Sound package 0.1.0", in: "package-active", app: app)
        app.buttons["package-remove"].tap()
        app.buttons["Remove"].tap()
        XCTAssertTrue(app.buttons["package-download"].waitForExistence(timeout: 10))
        assertValue("Sound package 0.1.0", in: "package-active", app: app)
        keep("Package removed, same sampled run still paused")
        closePackage(app)
        XCTAssertEqual(app.staticTexts["playback-state"].label, "Paused")
        XCTAssertEqual(seconds(app), heldAt)
        app.buttons["play"].tap()
        XCTAssertTrue(app.staticTexts["Playing"].waitForExistence(timeout: 10))
        XCTAssertGreaterThanOrEqual(seconds(app), heldAt)
        waitUntil("Resume advances from the held clock") { self.seconds(app) > heldAt }
        openPackage(app)
        assertValue("Sound package 0.1.0", in: "package-active", app: app)
        closePackage(app)
        app.buttons["stop"].tap()
        app.buttons["play"].tap()
        XCTAssertTrue(app.staticTexts["Playing"].waitForExistence(timeout: 10))
        openPackage(app)
        assertValue("Built-in sounds", in: "package-active", app: app)
    }

    private func openPackage(_ app: XCUIApplication, captureSettings: Bool = false) {
        app.buttons["settings"].tap()
        XCTAssertTrue(app.buttons["credits"].waitForExistence(timeout: 5))
        if captureSettings { keep("Settings with Sound package by Sample credits") }
        app.buttons["sound-package"].tap()
    }

    private func closePackage(_ app: XCUIApplication) {
        app.buttons["Done"].tap()
        app.navigationBars["Settings"].buttons.firstMatch.tap()
    }

    private func mixerDrain(_ app: XCUIApplication) -> Int? {
        let mixer = app.descendants(matching: .any)["mixer-output"].firstMatch
        guard let report = mixer.value as? String else { return nil }
        return report.split(separator: ",").last.flatMap { Int($0) }
    }

    private func seconds(_ app: XCUIApplication) -> Int {
        let element = app.descendants(matching: .any)["elapsed-time"].firstMatch
        let fields = (element.value as? String ?? "").split(separator: ":").compactMap { Int($0) }
        return fields.count == 2 ? fields[0] * 60 + fields[1] : -1
    }

    private func waitUntil(_ description: String, _ check: @escaping () -> Bool) {
        let predicate = NSPredicate { _, _ in check() }
        XCTAssertEqual(XCTWaiter.wait(for: [XCTNSPredicateExpectation(predicate: predicate, object: nil)],
                                     timeout: 15), .completed, description)
    }

    private func assertValue(_ value: String, in id: String, app: XCUIApplication,
                             file: StaticString = #filePath, line: UInt = #line) {
        assertValue(in: id, app: app, file: file, line: line) { $0 == value }
    }

    private func assertValue(in id: String, app: XCUIApplication,
                             file: StaticString = #filePath, line: UInt = #line,
                             matching: @escaping (String) -> Bool) {
        let element = app.descendants(matching: .any)[id]
        let predicate = NSPredicate { object, _ in
            guard let element = object as? XCUIElement, element.exists,
                  let value = element.value as? String else { return false }
            return matching(value)
        }
        XCTAssertEqual(XCTWaiter.wait(for: [XCTNSPredicateExpectation(predicate: predicate, object: element)],
                                     timeout: 5), .completed,
                       "Unexpected value in \(id): \(String(describing: element.value))", file: file, line: line)
    }

    private func keep(_ name: String) {
        let screenshot = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        screenshot.name = name
        screenshot.lifetime = .keepAlways
        add(screenshot)
    }
}
