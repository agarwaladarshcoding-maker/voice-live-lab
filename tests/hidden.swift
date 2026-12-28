// A small browser whose window stands outside the screen, so tests can use real pages while the user works. It never comes to the front and takes no real mouse or keyboard.
// hidden URL FIFO: keys, typing and scrolling come as lines through FIFO and are played inside the page.
import AppKit
import WebKit
class W: NSWindow { override var canBecomeKey: Bool { true }; override func constrainFrameRect(_ r: NSRect, to s: NSScreen?) -> NSRect { r } }
class D: NSObject, NSApplicationDelegate, WKNavigationDelegate {
  var w: W!; var v: WKWebView!; var o: [NSKeyValueObservation] = []
  func js(_ s: String) { v.evaluateJavaScript(s) { _, e in if let e = e { print("HIDDEN js: \(e)"); fflush(stdout) } } }
  func applicationDidFinishLaunching(_ n: Notification) {
    let c = WKWebViewConfiguration(); c.websiteDataStore = .nonPersistent(); c.preferences.inactiveSchedulingPolicy = .none
    v = WKWebView(frame: .zero, configuration: c)
    w = W(contentRect: NSRect(x: -4000, y: -3000, width: 1100, height: 760), styleMask: [.borderless], backing: .buffered, defer: false)
    w.contentView = v; w.orderBack(nil); w.makeFirstResponder(v)
    if v.responds(to: Selector(("_setWindowOcclusionDetectionEnabled:"))) { v.perform(Selector(("_setWindowOcclusionDetectionEnabled:")), with: nil) }
    o = [v.observe(\.title) { v, _ in self.w.title = (v.title ?? "") + " - Test Browser" }, v.observe(\.url) { v, _ in self.w.setAccessibilityDocument(v.url?.absoluteString) }]
    v.load(URLRequest(url: URL(string: CommandLine.arguments[1])!))
    Thread.detachNewThread { while let f = fopen(CommandLine.arguments[2], "r") { while let l = self.readLine(from: f) { DispatchQueue.main.async { self.run(l) } }; fclose(f) } }
    print("HIDDEN ready \(getpid())"); fflush(stdout)
  }
  func readLine(from f: UnsafeMutablePointer<FILE>) -> String? { var b = [CChar](repeating: 0, count: 65536); return fgets(&b, 65536, f) == nil ? nil : String(cString: b).trimmingCharacters(in: .newlines) }
  func run(_ l: String) {
    let p = l.split(separator: " ", maxSplits: 1).map(String.init); let a = p.count > 1 ? p[1] : ""
    switch p.first ?? "" {
    case "go": if let u = URL(string: a), u.host == "127.0.0.1" { v.load(URLRequest(url: u)) }
    case "back": v.goBack()
    case "reload": v.reload()
    case "type": js("document.execCommand('insertText',false,\(a))") // a = a JSON string
    case "all": js("document.activeElement?.select?.()")
    case "return": js("(()=>{const e=document.activeElement;if(!e||e===document.body)return;if(e.form&&e.tagName=='INPUT')e.form.requestSubmit();else e.click()})()")
    case "escape": js("document.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape',bubbles:true}))")
    case "scroll": js("scrollBy(0,innerHeight*0.8*\(a == "up" ? -1 : 1))")
    case "click": let q = a.split(separator: " ").compactMap { Double($0) }; if q.count == 2, let s = NSScreen.screens.first { let x = q[0] - w.frame.minX, y = q[1] - (s.frame.height - w.frame.maxY); js("document.elementFromPoint(\(x),\(y))?.click()") }
    default: break }
  }
}
let d = D(); NSApplication.shared.setActivationPolicy(.accessory); NSApp.delegate = d; NSApp.run()
