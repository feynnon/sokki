// Taps as quick as a person types. XCUIElement.tap() waits for the app after
// every tap, so a keyboard that iOS tells about the text a moment late looks
// fine with it. XCTest has no public call for a series of taps; this is the
// one it uses itself. Tests only.
// SPDX-License-Identifier: GPL-3.0-only

import XCTest

enum FastTaps {
    private static func method<T>(_ c: AnyClass, _ name: String, as _: T.Type) throws -> (Selector, T) {
        let s = NSSelectorFromString(name)
        guard let m = class_getInstanceMethod(c, s) else { throw XCTSkip("this Xcode has no \(name)") }
        return (s, unsafeBitCast(method_getImplementation(m), to: T.self))
    }

    /// One tap after another, `every` seconds apart, each half that long.
    static func tap(_ points: [CGPoint], every: Double) throws {
        guard let recordClass = NSClassFromString("XCSynthesizedEventRecord"),
              let pathClass = NSClassFromString("XCPointerEventPath") else { throw XCTSkip("no event records in this Xcode") }
        typealias InitRecord = @convention(c) (AnyObject, Selector, NSString) -> Unmanaged<AnyObject>
        typealias InitPath = @convention(c) (AnyObject, Selector, CGPoint, Double) -> Unmanaged<AnyObject>
        typealias Lift = @convention(c) (AnyObject, Selector, Double) -> Void
        typealias Add = @convention(c) (AnyObject, Selector, AnyObject) -> Void
        typealias Send = @convention(c) (AnyObject, Selector, AutoreleasingUnsafeMutablePointer<NSError?>?) -> Bool
        let (initRecord, makeRecord) = try method(recordClass, "initWithName:", as: InitRecord.self)
        let (initPath, makePath) = try method(pathClass, "initForTouchAtPoint:offset:", as: InitPath.self)
        let (lift, liftUp) = try method(pathClass, "liftUpAtOffset:", as: Lift.self)
        let (add, addPath) = try method(recordClass, "addPointerEventPath:", as: Add.self)
        let (send, synthesize) = try method(recordClass, "synthesizeWithError:", as: Send.self)
        func new(_ c: AnyClass) -> AnyObject {
            (c as AnyObject).perform(NSSelectorFromString("alloc")).takeUnretainedValue()
        }
        let record = makeRecord(new(recordClass), initRecord, "fast taps").takeUnretainedValue()
        for (i, p) in points.enumerated() {
            let at = Double(i) * every
            let path = makePath(new(pathClass), initPath, p, at).takeUnretainedValue()
            liftUp(path, lift, at + every / 2)
            addPath(record, add, path)
        }
        var error: NSError?
        XCTAssert(synthesize(record, send, &error), "taps not sent: \(String(describing: error))")
    }
}
