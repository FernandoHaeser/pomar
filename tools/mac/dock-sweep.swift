import Cocoa
import ApplicationServices

struct Tile: Codable { var x: Double; var y: Double; var w: Double; var h: Double; var sub: String; var top: Double? }
struct Reading: Codable { var pointer_x: Double; var tiles: [Tile] }

func attr(_ e: AXUIElement, _ n: String) -> CFTypeRef? { var v: CFTypeRef?; AXUIElementCopyAttributeValue(e, n as CFString, &v); return v }

func readTiles() -> [Tile] {
    guard let dock = NSRunningApplication.runningApplications(withBundleIdentifier: "com.apple.dock").first else { return [] }
    let app = AXUIElementCreateApplication(dock.processIdentifier)
    var out: [Tile] = []
    for k in (attr(app, "AXChildren") as? [AXUIElement] ?? []) {
        for t in (attr(k, "AXChildren") as? [AXUIElement] ?? []) {
            var p = CGPoint.zero; var s = CGSize.zero
            guard let pv = attr(t, "AXPosition"), let sv = attr(t, "AXSize") else { continue }
            AXValueGetValue(pv as! AXValue, .cgPoint, &p)
            AXValueGetValue(sv as! AXValue, .cgSize, &s)
            out.append(Tile(x: p.x, y: p.y, w: s.width, h: s.height, sub: attr(t, "AXSubrole") as? String ?? "-", top: nil))
        }
    }
    return out
}

let source = CGEventSource(stateID: .hidSystemState)
let screen = NSScreen.main!.frame
let centerX = Double(screen.midX)
var cursor = CGPoint(x: centerX, y: 400)

func moveTo(_ target: CGPoint, deltaX: Double, deltaY: Double) {
    let e = CGEvent(mouseEventSource: source, mouseType: .mouseMoved, mouseCursorPosition: target, mouseButton: .left)!
    e.setIntegerValueField(.mouseEventDeltaX, value: Int64(deltaX))
    e.setIntegerValueField(.mouseEventDeltaY, value: Int64(deltaY))
    e.post(tap: .cghidEventTap)
    cursor = target
}

func glide(to target: CGPoint) {
    let dx = target.x - cursor.x, dy = target.y - cursor.y
    let steps = max(1, Int(max(abs(dx), abs(dy)) / 8))
    let start = cursor
    for i in 1...steps {
        let f = Double(i) / Double(steps)
        let next = CGPoint(x: start.x + dx * f, y: start.y + dy * f)
        moveTo(next, deltaX: (next.x - cursor.x).rounded(), deltaY: (next.y - cursor.y).rounded())
        usleep(6000)
    }
}

func revealDock() {
    glide(to: CGPoint(x: centerX, y: Double(screen.height) - 22))
    for _ in 0..<150 {
        moveTo(CGPoint(x: centerX, y: Double(screen.height) - 1), deltaX: 0, deltaY: 6)
        usleep(10000)
    }
    usleep(600000)
}

func capture(region: CGRect, path: String) {
    let p = Process()
    p.executableURL = URL(fileURLWithPath: "/usr/sbin/screencapture")
    p.arguments = ["-x", "-t", "png", "-R", "\(Int(region.minX)),\(Int(region.minY)),\(Int(region.width)),\(Int(region.height))", path]
    try? p.run(); p.waitUntilExit()
}

func bitmap(_ path: String) -> NSBitmapImageRep? {
    guard let d = NSData(contentsOfFile: path) else { return nil }
    return NSBitmapImageRep(data: d as Data)
}

func pixel(_ b: NSBitmapImageRep, _ x: Int, _ y: Int) -> (Int, Int, Int) {
    guard let c = b.colorAt(x: x, y: y)?.usingColorSpace(.sRGB) else { return (0, 0, 0) }
    return (Int(c.redComponent * 255), Int(c.greenComponent * 255), Int(c.blueComponent * 255))
}

let args = CommandLine.arguments
let mode = args[1]
let enc = JSONEncoder()

if mode == "rest" {
    let tiles = readTiles()
    print(String(data: try! enc.encode(tiles), encoding: .utf8)!)
    exit(0)
}

let region = CGRect(x: 0, y: Double(screen.height) - 140, width: Double(screen.width), height: 140)
let scale = Double(NSScreen.main!.backingScaleFactor)
let scratch = NSTemporaryDirectory()
let basePath = scratch + "pomar-dock-base.png"
let curPath = scratch + "pomar-dock-cur.png"
capture(region: region, path: basePath)
guard let base = bitmap(basePath) else { fputs("no baseline\n", stderr); exit(3) }
revealDock()
let probe = readTiles()
let midY = (probe.first(where: { $0.sub == "AXApplicationDockItem" })?.y ?? Double(screen.height) - 62) + 30
glide(to: CGPoint(x: cursor.x, y: midY))
usleep(500000)

let from = Double(args[2])!, to = Double(args[3])!, stepX = Double(args[4])!
var readings: [Reading] = []
var x = from
while x <= to {
    glide(to: CGPoint(x: x, y: midY))
    usleep(900000)
    var tiles = readTiles()
    capture(region: region, path: curPath)
    if let cur = bitmap(curPath) {
        for i in tiles.indices where tiles[i].sub == "AXApplicationDockItem" || tiles[i].sub == "AXTrashDockItem" {
            let t = tiles[i]
            if abs((t.x + t.w / 2) - x) < t.w / 2 + 8 { continue }
            let col = Int(((t.x + t.w / 2)) * scale)
            var row = Int((t.y + t.h - region.minY) * scale) - 1
            var top: Int? = nil
            var gap = 0
            while row >= 0 {
                let a = pixel(cur, col, row), b = pixel(base, col, row)
                let diff = max(abs(a.0 - b.0), abs(a.1 - b.1), abs(a.2 - b.2))
                if diff > 28 { top = row; gap = 0 } else { gap += 1; if Double(gap) > 20 * scale { break } }
                row -= 1
            }
            if let top = top { tiles[i].top = Double(top) / scale + region.minY }
        }
    }
    readings.append(Reading(pointer_x: x, tiles: tiles))
    x += stepX
}
glide(to: CGPoint(x: centerX, y: 400))
print(String(data: try! enc.encode(readings), encoding: .utf8)!)

try? FileManager.default.removeItem(atPath: basePath)
try? FileManager.default.removeItem(atPath: curPath)
