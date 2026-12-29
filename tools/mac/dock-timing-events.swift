import Cocoa
import ApplicationServices

func nowMs() -> Double {
    var ts = timespec()
    clock_gettime(CLOCK_REALTIME, &ts)
    return Double(ts.tv_sec) * 1000 + Double(ts.tv_nsec) / 1e6
}

func firstTileTop() -> Double? {
    guard let dock = NSRunningApplication.runningApplications(withBundleIdentifier: "com.apple.dock").first else { return nil }
    let app = AXUIElementCreateApplication(dock.processIdentifier)
    var children: CFTypeRef?
    AXUIElementCopyAttributeValue(app, "AXChildren" as CFString, &children)
    guard let lists = children as? [AXUIElement], let list = lists.first else { return nil }
    var tiles: CFTypeRef?
    AXUIElementCopyAttributeValue(list, "AXChildren" as CFString, &tiles)
    guard let first = (tiles as? [AXUIElement])?.first else { return nil }
    var position: CFTypeRef?
    AXUIElementCopyAttributeValue(first, "AXPosition" as CFString, &position)
    guard let value = position else { return nil }
    var point = CGPoint.zero
    AXValueGetValue(value as! AXValue, .cgPoint, &point)
    return Double(point.y)
}

let sampleLock = NSLock()
var samples: [[Double]] = []
var polling = false

func startPolling() {
    polling = true
    Thread.detachNewThread {
        while polling {
            if let y = firstTileTop() {
                sampleLock.lock()
                samples.append([nowMs(), y])
                sampleLock.unlock()
            }
        }
    }
}

var marks: [String: Double] = [:]

let source = CGEventSource(stateID: .hidSystemState)
var cursor = CGPoint(x: 200, y: 400)
let screen = NSScreen.main!.frame
let height = Double(screen.height)
let idleX = 200.0

func moveTo(_ target: CGPoint) {
    let e = CGEvent(mouseEventSource: source, mouseType: .mouseMoved, mouseCursorPosition: target, mouseButton: .left)!
    e.setIntegerValueField(.mouseEventDeltaX, value: Int64((target.x - cursor.x).rounded()))
    e.setIntegerValueField(.mouseEventDeltaY, value: Int64((target.y - cursor.y).rounded()))
    e.post(tap: .cghidEventTap)
    cursor = target
}

func push(edgeY: Double, direction: Double, seconds: Double) {
    let end = Date().addingTimeInterval(seconds)
    while Date() < end {
        let e = CGEvent(mouseEventSource: source, mouseType: .mouseMoved, mouseCursorPosition: CGPoint(x: idleX, y: edgeY), mouseButton: .left)!
        e.setIntegerValueField(.mouseEventDeltaX, value: 0)
        e.setIntegerValueField(.mouseEventDeltaY, value: Int64(6 * direction))
        e.post(tap: .cghidEventTap)
        cursor = CGPoint(x: idleX, y: edgeY)
        usleep(10000)
    }
}

let scenario = CommandLine.arguments[1]
let idleBottom = CGPoint(x: idleX, y: height - 122)
let idleTop = CGPoint(x: idleX, y: 122)

switch scenario {
case "park-bottom":
    moveTo(idleBottom)
    sleep(1)
case "park-top":
    moveTo(idleTop)
    sleep(1)
case "edge-bottom":
    startPolling()
    sleep(2)
    marks["jump"] = nowMs()
    moveTo(CGPoint(x: idleX, y: height - 1))
    push(edgeY: height - 1, direction: 1, seconds: 3.0)
    marks["back"] = nowMs()
    moveTo(idleBottom)
    sleep(4)
    polling = false
    usleep(50000)
    sampleLock.lock()
    let payload: [String: Any] = ["marks": marks, "samples": samples]
    sampleLock.unlock()
    let data = try! JSONSerialization.data(withJSONObject: payload)
    print(String(data: data, encoding: .utf8)!)
case "edge-top":
    sleep(2)
    moveTo(CGPoint(x: idleX, y: 0))
    push(edgeY: 0, direction: -1, seconds: 3.0)
    moveTo(idleTop)
    sleep(4)
default:
    exit(2)
}
