import Cocoa
import WebKit
// Like shop.swift, but a web page. Loads nothing from the network.
setbuf(stdout, nil)
let html = """
<style>body{font:14px -apple-system;margin:10px} .b{position:absolute;width:130px;height:26px;border:1px solid #888}</style>
<button class=b id=buy style="left:10px;top:10px" onclick="hit(this)">Buy now</button>
<button class=b id=icon style="left:150px;top:10px" aria-label="Send message" onclick="hit(this)">➤</button>
<div class=b id=fake style="left:10px;top:45px" onclick="hit(this)">Delete</div>
<button class=b id=nameless style="left:150px;top:45px" onclick="hit(this)"><svg width=10 height=10></svg></button>
<a class=b id=news href="#" style="left:10px;top:80px;width:270px" onclick="hit(this)">Senate votes to delete the rule on how apps send mail to people</a>
<textarea class=b id=message aria-label="Message Sara" style="left:10px;top:115px"></textarea>
<button class=b id=find style="left:150px;top:115px" onclick="hit(this)">Search</button>
<div role=alertdialog aria-modal=true aria-label="Erase everything?" style="position:absolute;left:0;top:150px;width:300px;height:50px">
<p style="margin:2px 10px">This will permanently erase your photos.</p><button class=b id=ok style="left:10px;top:20px" onclick="hit(this)">OK</button></div>
<script>function hit(e){webkit.messageHandlers.hit.postMessage(e.id)}</script>
"""
class Page: NSObject, NSApplicationDelegate, WKScriptMessageHandler, WKNavigationDelegate {
    var panel: NSPanel!, web: WKWebView!
    func applicationDidFinishLaunching(_ n: Notification) {
        let c = WKWebViewConfiguration(); c.userContentController.add(self, name: "hit")
        panel = NSPanel(contentRect: NSRect(x: 20, y: 110, width: 300, height: 220), styleMask: [.titled, .nonactivatingPanel], backing: .buffered, defer: false)
        panel.title = "Test Page"; panel.level = .floating; panel.hidesOnDeactivate = false
        web = WKWebView(frame: panel.contentView!.bounds, configuration: c); web.navigationDelegate = self
        panel.contentView!.addSubview(web); panel.orderFrontRegardless(); web.loadHTMLString(html, baseURL: nil)
    }
    func webView(_ w: WKWebView, didFinish n: WKNavigation!) {
        web.evaluateJavaScript("[...document.querySelectorAll('.b')].map(e=>{let r=e.getBoundingClientRect();return e.id+'='+Math.round(r.x+r.width/2)+','+Math.round(r.y+r.height/2)}).join(' ')") { s, _ in
            let r = self.panel.convertToScreen(self.web.convert(self.web.bounds, to: nil)), H = NSScreen.screens[0].frame.height
            let at = (s as! String).split(separator: " ").map { p -> String in let k = p.split(separator: "="), v = k[1].split(separator: ",").map { Int($0)! }
                return "\(k[0])=\(Int(r.minX) + v[0]),\(Int(H - r.maxY) + v[1])" }
            print("READY pid=\(getpid()) \(at.joined(separator: " "))") }
    }
    func userContentController(_ u: WKUserContentController, didReceive m: WKScriptMessage) { print("PRESSED \(m.body)") }
}
let app = NSApplication.shared; app.setActivationPolicy(.accessory); let page = Page(); app.delegate = page; app.run()
