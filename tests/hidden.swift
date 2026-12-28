// A small browser whose window stands outside the screen, so tests can use real pages while the user works. It never comes to the front and takes no real mouse or keyboard.
// hidden URL FIFO: keys, typing and scrolling come as lines through FIFO and are played inside the page.
// Mouse lines take screen coordinates: click X Y, hover X Y, drag X1 Y1 X2 Y2, select X Y option words. For self-checks: origin, eval JS.
import AppKit
import WebKit
class W: NSWindow { override var canBecomeKey: Bool { true }; override func constrainFrameRect(_ r: NSRect, to s: NSScreen?) -> NSRect { r } }
// Hover, drag and select as events inside the page. CSS :hover cannot be set by an event, so every :hover rule gets a copy for the class __hover.
let helpers = """
window.__h = (() => {
  let over = null; const done = new WeakSet();
  const chain = e => { const a = []; for (; e && e.nodeType === 1; e = e.parentElement) a.push(e); return a };
  const at = (x, y) => document.elementFromPoint(x, y) || document.body;
  const fire = (e, type, x, y, o = {}) => { const P = type.startsWith('pointer') ? PointerEvent : MouseEvent, flat = /enter|leave/.test(type);
    return e.dispatchEvent(new P(type, {bubbles: !flat, cancelable: !flat, composed: true, view: window, clientX: x, clientY: y, screenX: x, screenY: y, pointerId: 1, pointerType: 'mouse', isPrimary: true, ...o})) };
  const css = () => { for (const s of document.styleSheets) { let r; try { r = s.cssRules } catch (_) { continue }
    for (let i = r.length - 1; i >= 0; i--) { const x = r[i]; if (done.has(x) || !x.selectorText || !x.selectorText.includes(':hover')) continue; done.add(x); s.insertRule(x.cssText.replace(/:hover/g, '.__hover'), i + 1) } } };
  function hover(x, y, buttons = 0) {
    css(); const t = at(x, y), was = over && over.isConnected ? over : null, o = {buttons};
    if (was !== t) { const a = chain(was), b = chain(t);
      if (was) { fire(was, 'pointerout', x, y, {...o, relatedTarget: t}); fire(was, 'mouseout', x, y, {...o, relatedTarget: t}) }
      for (const e of a.filter(e => !b.includes(e))) { e.classList.remove('__hover'); fire(e, 'pointerleave', x, y, o); fire(e, 'mouseleave', x, y, o) }
      fire(t, 'pointerover', x, y, {...o, relatedTarget: was}); fire(t, 'mouseover', x, y, {...o, relatedTarget: was});
      for (const e of b.filter(e => !a.includes(e)).reverse()) { e.classList.add('__hover'); fire(e, 'pointerenter', x, y, o); fire(e, 'mouseenter', x, y, o) }
      over = t }
    fire(t, 'pointermove', x, y, o); fire(t, 'mousemove', x, y, o);
  }
  function drag(x1, y1, x2, y2) {
    hover(x1, y1); const from = at(x1, y1), source = from.closest('[draggable=true]'), down = {button: 0, buttons: 1};
    fire(from, 'pointerdown', x1, y1, down); fire(from, 'mousedown', x1, y1, down);
    const data = source ? new DataTransfer() : null, d = (e, type, x, y) => e.dispatchEvent(new DragEvent(type, {bubbles: true, cancelable: true, composed: true, clientX: x, clientY: y, dataTransfer: data}));
    if (source) d(source, 'dragstart', x1, y1);
    let last = null;
    for (let i = 1; i <= 8; i++) { const x = x1 + (x2 - x1) * i / 8, y = y1 + (y2 - y1) * i / 8; hover(x, y, 1);
      if (source) { const t = at(x, y); if (t !== last) { if (last) d(last, 'dragleave', x, y); d(t, 'dragenter', x, y); last = t } d(t, 'dragover', x, y) } }
    const to = at(x2, y2);
    if (source) { d(to, 'drop', x2, y2); d(source, 'dragend', x2, y2) }
    else { const a = document.caretRangeFromPoint(x1, y1), b = document.caretRangeFromPoint(x2, y2); if (a && b) getSelection().setBaseAndExtent(a.startContainer, a.startOffset, b.startContainer, b.startOffset) }
    fire(to, 'pointerup', x2, y2, {button: 0}); fire(to, 'mouseup', x2, y2, {button: 0});
  }
  function select(x, y, words) {
    const e = at(x, y), s = e.closest('select') || e.closest('label')?.control;
    if (!s || s.tagName !== 'SELECT' || s.disabled) throw new Error('no drop-down there');
    const w = words.trim().toLowerCase(), all = [...s.options].filter(o => !o.disabled), name = o => o.text.trim().toLowerCase();
    const part = all.filter(o => name(o).includes(w)), o = all.find(o => name(o) === w) || (w && part.length === 1 ? part[0] : null);
    if (!o) throw new Error('no option called ' + words);
    s.focus(); o.selected = true; s.dispatchEvent(new Event('input', {bubbles: true})); s.dispatchEvent(new Event('change', {bubbles: true}));
  }
  return {hover, drag, select};
})();
"""
class D: NSObject, NSApplicationDelegate, WKNavigationDelegate {
  var w: W!; var v: WKWebView!; var o: [NSKeyValueObservation] = []
  func js(_ s: String) { v.evaluateJavaScript("\(s);void 0") { _, e in if let e = e as NSError? { print("HIDDEN js: \(e.userInfo["WKJavaScriptExceptionMessage"] ?? e)"); fflush(stdout) } } }
  func applicationDidFinishLaunching(_ n: Notification) {
    let c = WKWebViewConfiguration(); c.websiteDataStore = .nonPersistent(); c.preferences.inactiveSchedulingPolicy = .none
    c.userContentController.addUserScript(WKUserScript(source: helpers, injectionTime: .atDocumentEnd, forMainFrameOnly: true))
    v = WKWebView(frame: .zero, configuration: c)
    w = W(contentRect: NSRect(x: -4000, y: -3000, width: 1100, height: 760), styleMask: [.borderless], backing: .buffered, defer: false)
    w.contentView = v; w.orderBack(nil); w.makeFirstResponder(v)
    if v.responds(to: Selector(("_setWindowOcclusionDetectionEnabled:"))) { v.perform(Selector(("_setWindowOcclusionDetectionEnabled:")), with: nil) }
    o = [v.observe(\.title) { v, _ in self.w.title = (v.title ?? "") + " - Test Browser" }, v.observe(\.url) { v, _ in self.w.setAccessibilityDocument(v.url?.absoluteString) }]
    v.load(URLRequest(url: URL(string: CommandLine.arguments[1])!))
    Thread.detachNewThread { if let f = fopen(CommandLine.arguments[2], "r+") { while let l = self.readLine(from: f) { DispatchQueue.main.async { self.run(l) } } } } // "r+": the pipe never ends between two writers, so no line is lost
    print("HIDDEN ready \(getpid())"); fflush(stdout)
  }
  func readLine(from f: UnsafeMutablePointer<FILE>) -> String? { var b = [CChar](repeating: 0, count: 65536); return fgets(&b, 65536, f) == nil ? nil : String(cString: b).trimmingCharacters(in: .newlines) }
  /// What must be taken from a screen point to get a point in the page.
  func origin() -> (Double, Double)? { NSScreen.screens.first.map { (w.frame.minX, $0.frame.height - w.frame.maxY) } }
  /// The first `n` numbers of a mouse line as page coordinates, and the words after them.
  func points(_ a: String, _ n: Int) -> ([Double], String)? {
    let p = a.split(separator: " ", maxSplits: n, omittingEmptySubsequences: true).map(String.init); let q = p.prefix(n).compactMap { Double($0) }
    guard q.count == n, let o = origin() else { return nil }
    return (q.enumerated().map { $0.element - ($0.offset % 2 == 0 ? o.0 : o.1) }, p.count > n ? p[n] : "")
  }
  func quoted(_ s: String) -> String { String(data: try! JSONSerialization.data(withJSONObject: s, options: .fragmentsAllowed), encoding: .utf8)! }
  func run(_ l: String) {
    let p = l.split(separator: " ", maxSplits: 1).map(String.init); let a = p.count > 1 ? p[1] : ""
    switch p.first ?? "" {
    case "go": if let u = URL(string: a), u.host == "127.0.0.1" || (u.scheme == "https" && v.url?.scheme == "https") { v.load(URLRequest(url: u)) }
    case "back": v.goBack()
    case "reload": v.reload()
    case "type": js("document.execCommand('insertText',false,\(a))") // a = a JSON string
    case "all": js("document.activeElement?.select?.()")
    case "return": js("(()=>{const e=document.activeElement;if(!e||e===document.body)return;if(e.form&&e.tagName=='INPUT')e.form.requestSubmit();else e.click()})()")
    case "escape": js("document.dispatchEvent(new KeyboardEvent('keydown',{key:'Escape',bubbles:true}))")
    case "scroll":
      if a == "top" { js("scrollTo(scrollX,0)") } else if a == "bottom" { js("scrollTo(scrollX,document.documentElement.scrollHeight)") }
      else { js("scrollBy(0,innerHeight*0.8*\(a == "up" ? -1 : 1))") }
    case "click": if let (q, _) = points(a, 2) { js("document.elementFromPoint(\(q[0]),\(q[1]))?.click()") }
    case "hover": if let (q, _) = points(a, 2) { js("__h.hover(\(q[0]),\(q[1]))") }
    case "drag": if let (q, _) = points(a, 4) { js("__h.drag(\(q[0]),\(q[1]),\(q[2]),\(q[3]))") }
    case "select": if let (q, words) = points(a, 2) { js("__h.select(\(q[0]),\(q[1]),\(quoted(words)))") }
    case "origin": if let o = origin() { print("HIDDEN origin \(o.0) \(o.1)"); fflush(stdout) }
    case "eval": v.evaluateJavaScript(a) { r, e in print("HIDDEN value \(e != nil ? "error" : r.map { "\($0)".replacingOccurrences(of: "\n", with: " ") } ?? "null")"); fflush(stdout) }
    default: break }
  }
}
let d = D(); NSApplication.shared.setActivationPolicy(.accessory); NSApp.delegate = d; NSApp.run()
