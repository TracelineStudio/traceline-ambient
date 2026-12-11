import XCTest

final class SoundPackageTests: XCTestCase {
    func testBuiltInPlaybackAndPackageCreditsNeedNoDownload() throws {
        // TRA-57 keeps built-in playback and full package credits available
        // without opting in to the download.
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launch()
        app.buttons["play"].tap()
        XCTAssertTrue(app.staticTexts["Playing"].waitForExistence(timeout: 10))
        app.buttons["sound-package"].tap()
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
        // TRA-57 requires the published package to survive a relaunch, and
        // removal to affect only a fresh Play, not Pause then Play.
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launch()
        XCTAssertTrue(app.buttons["sound-package"].waitForExistence(timeout: 5))
        keep("Player with Sound package by Sample credits")
        app.buttons["sound-package"].tap()
        app.buttons["package-download"].tap()
        XCTAssertTrue(app.buttons["package-remove"].waitForExistence(timeout: 120))
        keep("Package installed with no active run")
        app.terminate()
        app.launch()
        app.buttons["score-chapel"].tap()
        XCTAssertTrue(app.staticTexts["Playing"].waitForExistence(timeout: 20))
        app.buttons["pause"].tap()
        app.buttons["sound-package"].tap()
        assertValue("Sound package 0.1.0", in: "package-active", app: app)
        app.buttons["package-remove"].tap()
        app.buttons["Remove"].tap()
        XCTAssertTrue(app.buttons["package-download"].waitForExistence(timeout: 10))
        assertValue("Sound package 0.1.0", in: "package-active", app: app)
        keep("Package removed, same sampled run still paused")
        app.buttons["Done"].tap()
        app.buttons["play"].tap()
        XCTAssertTrue(app.staticTexts["Playing"].waitForExistence(timeout: 10))
        app.buttons["sound-package"].tap()
        assertValue("Sound package 0.1.0", in: "package-active", app: app)
        app.buttons["Done"].tap()
        app.buttons["stop"].tap()
        app.buttons["play"].tap()
        XCTAssertTrue(app.staticTexts["Playing"].waitForExistence(timeout: 10))
        app.buttons["sound-package"].tap()
        assertValue("Built-in sounds", in: "package-active", app: app)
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
