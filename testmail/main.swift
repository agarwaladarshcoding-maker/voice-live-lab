// A pretend mail app for testing: made-up mails in a web page, nothing leaves this window. Prints what happened to it.
import AppKit
import WebKit
class D: NSObject, NSApplicationDelegate, WKScriptMessageHandler {
  var w: NSWindow!
  func userContentController(_ c: WKUserContentController, didReceive m: WKScriptMessage) { print("MAIL \(m.body)"); fflush(stdout) }
  func applicationDidFinishLaunching(_ n: Notification) {
    let c = WKWebViewConfiguration(); c.userContentController.add(self, name: "log")
    let v = WKWebView(frame: .zero, configuration: c); w = NSWindow(contentRect: NSRect(x: 220, y: 160, width: 900, height: 560), styleMask: [.titled, .closable, .resizable], backing: .buffered, defer: false)
    w.title = "TestMail"; w.contentView = v; w.makeKeyAndOrderFront(nil); NSApp.activate(ignoringOtherApps: true)
    let f = URL(fileURLWithPath: CommandLine.arguments[1]); v.load(URLRequest(url: URL(string: f.absoluteString + "#" + (CommandLine.arguments.count > 2 ? CommandLine.arguments[2] : "0"))!)); w.makeFirstResponder(v)
  }
}
let d = D(); NSApplication.shared.setActivationPolicy(.regular); NSApp.delegate = d; NSApp.run()
