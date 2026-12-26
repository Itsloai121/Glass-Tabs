"""Runs one scenario in a hidden, muted Brave with a copy of the extension loaded, and writes
down everything that happened. Run it on two versions and compare the results:

    python tests/compare.py <extension folder> <result.json> [port] [bubbles|keys]

The scenario has two halves that can run at the same time. It uses its own empty browser profile and small made-up pages, and never touches the internet."""
import base64
import http.server
import json
import os
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import urllib.request

from cdp import WS

EXT, OUT = os.path.abspath(sys.argv[1]), os.path.abspath(sys.argv[2])
PORT = int(sys.argv[3]) if len(sys.argv) > 3 else 9450
HALF = sys.argv[4] if len(sys.argv) > 4 else ""
BRAVE = os.environ.get("BRAVE", r"C:\Program Files\BraveSoftware\Brave-Browser\Application\brave.exe")

HEARS = "window.heard=[];for(const t of ['keydown','keyup','keypress'])addEventListener(t,e=>heard.push(t+' '+e.key),true);"
PAGES = {
    "/quiet": ("", f"<title>Quiet page</title><style>body{{background:#eef;height:3000px}}</style><h1>Just text</h1><input id=box><script>{HEARS}</script>"),
    "/rust": ("", "<title>Learn Rust today</title>Rust"),
    "/music": ("", "<title>Rusty music</title>Music"),
    # like an AI chat: grabs every key, and pulls the cursor back into its own box
    "/chat": ("", f"""<title>Chat page</title><textarea id=box></textarea><script>{HEARS}
        addEventListener('keydown', () => box.focus(), true);
        document.addEventListener('focusout', () => setTimeout(() => box.focus(), 0)); box.focus();</script>"""),
    "/strict": ("default-src 'none'; require-trusted-types-for 'script'; trusted-types 'none'", "<title>Strict page</title>Strict"),
    "/outer": ("", "<title>Frame page</title><iframe src=/inner width=400 height=300></iframe>"),
    "/inner": ("", f"<title>Inner page</title><input id=box><script>{HEARS}</script>"),
    "/close": ("", "<title>Close me</title>"),
    "/middle": ("", "<title>Middle click me</title>"),
}


class Site(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        csp, html = PAGES.get(self.path.split("?")[0], ("", "<title>Nothing</title>"))
        body = b"<!doctype html><meta charset=utf-8>" + html.encode()
        self.send_response(200)
        for k, v in {"Content-Type": "text/html", "Content-Length": str(len(body)), **({"Content-Security-Policy": csp} if csp else {})}.items():
            self.send_header(k, v)
        self.end_headers()
        self.wfile.write(body)

    def log_message(self, *a):
        pass


class Page(WS):
    def run(self, code, gesture=False):
        r = self.call("Runtime.evaluate", {"expression": code, "awaitPromise": True, "returnByValue": True, "userGesture": gesture})
        r = r.get("result", {})
        if "exceptionDetails" in r:
            raise RuntimeError(r["exceptionDetails"].get("exception", {}).get("description", str(r)))
        return r.get("result", {}).get("value")

    # The button lives in a closed shadow root; the browser's tools may look inside.
    def dock(self, code):
        def find(n):
            if n["nodeName"].lower() == "glass-tabs-root":
                return n
            for c in n.get("children", []) + n.get("shadowRoots", []):
                if f := find(c):
                    return f
        host = find(self.call("DOM.getDocument", {"depth": -1, "pierce": True})["result"]["root"])
        if not host:
            return None
        node = self.call("DOM.resolveNode", {"backendNodeId": host["shadowRoots"][0]["backendNodeId"]})["result"]["object"]["objectId"]
        r = self.call("Runtime.callFunctionOn", {"objectId": node, "returnByValue": True,
                                                 "functionDeclaration": "function(){const root=this;" + LOOK + "return " + code + "}"})
        return r["result"]["result"].get("value")

    def front(self):
        self.call("Page.bringToFront")  # a tab in the back draws nothing
        time.sleep(0.4)

    def mouse(self, kind, x, y, **more):
        self.call("Input.dispatchMouseEvent", {"type": kind, "x": x, "y": y, "button": "left", "clickCount": 1, **more})

    def click(self, at, button="left"):
        self.mouse("mouseMoved", *at, button="none")
        self.mouse("mousePressed", *at, button=button)
        self.mouse("mouseReleased", *at, button=button)

    def key(self, key, code=None, vk=0, alt=False):
        code = code or (f"Key{key.upper()}" if key.isalpha() and len(key) == 1 else key)
        vk = vk or (ord(key.upper()) if len(key) == 1 else {"Escape": 27, "Enter": 13, "ArrowDown": 40, "ArrowUp": 38}.get(key, 0))
        info = {"key": key, "code": code, "windowsVirtualKeyCode": vk, "modifiers": 1 if alt else 0}
        text = {"text": "\r" if key == "Enter" else key} if not alt and (len(key) == 1 or key == "Enter") else {}
        self.call("Input.dispatchKeyEvent", {"type": "keyDown" if text else "rawKeyDown", **info, **text})
        self.call("Input.dispatchKeyEvent", {"type": "keyUp", **info})

    def type(self, text):
        for c in text:
            self.key(c, {".": "Period", " ": "Space", ":": "Semicolon", "/": "Slash", "?": "Slash"}.get(c), {".": 190, ":": 186, "/": 191, "?": 191}.get(c, 0))

    def picture(self, name):
        r = self.call("Page.captureScreenshot", {"format": "png"})
        with open(OUT.replace(".json", f"-{name}.png"), "wb") as f:
            f.write(base64.b64decode(r["result"]["data"]))


# Small functions to look at the bubbles. They float all the time, so places come from the layout.
LOOK = """
const $ = (s) => root.querySelector(s), all = (s) => [...root.querySelectorAll(s)];
const box = (s) => { const r = $(s).getBoundingClientRect(); return [r.x, r.y, r.width, r.height].map(Math.round); };
const place = (e) => [e.offsetLeft, e.offsetTop, e.offsetWidth, e.offsetHeight];
const middle = (e) => { const r = e.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; };
const inOrder = () => all('.bubble').filter((b) => !b.matches('.miss')).sort((a, b) => a.style.order - b.style.order);
const named = (t) => all('.bubble[data-id]').find((b) => b.textContent === t);
const row = (b) => ({ is: [...b.classList].sort().join(' '), text: b.querySelector('.title')?.textContent, tip: b.title.replace(/localhost:\\d+/, 'localhost'),
  hits: [...b.querySelectorAll('mark')].map((m) => m.textContent), order: b.style.order, place: place(b) });
const button = () => ({ at: box('.dots'), is: [...$('.wrap').classList].sort().join(' '), label: $('.dots').getAttribute('aria-label'), open: $('.dots').getAttribute('aria-expanded') });
const tray = () => ({ size: place($('.tray')), origin: $('.tray').style.transformOrigin, held: !!$('.tray').style.minHeight, scroll: $('.tray').scrollTop });
const bar = () => ({ is: [...$('.sb').classList].sort().join(' '), width: $('.sb').offsetWidth, text: $('.sb-in').value, drawn: $('.sb-track').textContent,
  cursor: root.activeElement === $('.sb-in'), tab: $('.sb-in').tabIndex, empty: !$('.sb-empty').hidden });
const everything = () => ({ button: button(), tray: tray(), bar: bar(), bubbles: inOrder().map(row) });
"""


def tool(path, method="GET"):
    with urllib.request.urlopen(urllib.request.Request(f"http://127.0.0.1:{PORT}{path}", method=method), timeout=10) as r:
        return json.load(r) if "close" not in path else None


def address():
    return next(t["url"] for t in tool("/json/list") if t["type"] == "service_worker" and "background.js" in t["url"]).rsplit("/", 1)[0]


def open_page(url):
    """Opens a tab and waits until its page is really there."""
    page = Page(tool("/json/new?about:blank", "PUT")["webSocketDebuggerUrl"])
    page.call("Page.navigate", {"url": url})
    until("loaded: " + url, lambda: page.run("location.href !== 'about:blank' && document.readyState === 'complete'"), 15)
    page.call("Emulation.setFocusEmulationEnabled", {"enabled": True})
    return page


def until(what, check, seconds=6):
    end = time.time() + seconds
    while time.time() < end:
        try:
            if v := check():
                return v
        except (RuntimeError, KeyError, TypeError, ValueError):
            pass
        time.sleep(0.05)
    results["never happened: " + what] = True
    explain(what)


def explain(what):
    """What the background knows about something that never happened."""
    for t in tool("/json/list"):
        if t["type"] == "service_worker" and "background.js" in t["url"]:
            w = Page(t["webSocketDebuggerUrl"])
            w.call("Runtime.enable")
            w.run("1")
            age = w.run("Math.round(performance.now() / 1000)")
            print(f"  {what}: the background is {age} s old, errors: {[e[:300] for e in w.errors()]}, tabs: {urls()}")
            return
    print(f"  {what}: no background is running")


results = {}
SHOWN = "$('.wrap').classList.contains('show')"


def background():
    """The extension's background. It sleeps now and then, so it is looked up every time."""
    def find():
        for t in tool("/json/list"):
            if t["type"] == "service_worker" and "background.js" in t["url"]:
                w = Page(t["webSocketDebuggerUrl"])
                if w.run("!!chrome.tabs"):
                    return w
    return until("background", find)


PATHS = ["/quiet", "/rust", "/music", "/chat", "/strict", "/outer", "/close", "/middle"]
FIND = "(async (t) => (await chrome.tabs.query({})).find((x) => (x.pendingUrl || x.url).includes(t)))"


def active():
    return background().run("chrome.tabs.query({active: true}).then((t) => t.map((x) => x.title))")


def urls():
    return background().run("chrome.tabs.query({}).then((t) => t.map((x) => (x.pendingUrl || x.url)))")


def bubbles(base, quiet, rust, music, chat, strict, outer, close, middle):

    # ---------- the button ----------
    for page in (rust, chat, outer, quiet):
        page.front()
    until("button on the page", lambda: quiet.dock("$('.dots').className === 'dots'"))
    results["button"] = quiet.dock("button()")
    results["one button per page"] = [p.run("document.querySelectorAll('glass-tabs-root').length") for p in (quiet, rust, chat, outer)]
    results["none in a frame"] = outer.run("frames[0].document.querySelectorAll('glass-tabs-root').length")
    strict.front()
    results["button on a strict page"] = until("strict button", lambda: strict.dock("button()"))
    quiet.front()
    dots = quiet.dock("middle($('.dots'))")
    quiet.click(dots)
    until("opens", lambda: quiet.dock(SHOWN + " && all('.bubble[data-id]').length > 7"))
    time.sleep(1.3)
    results["open"] = quiet.dock("everything()")
    quiet.picture("open")
    quiet.click(dots)
    results["the button closes"] = until("closes", lambda: quiet.dock("!" + SHOWN + " && button()"))
    quiet.click(dots)
    until("opens again", lambda: quiet.dock(SHOWN))
    quiet.key("Escape")
    results["Escape closes"] = until("Escape", lambda: quiet.dock("!" + SHOWN))
    quiet.click(dots)
    until("opens a third time", lambda: quiet.dock(SHOWN))
    quiet.click([30, 60])
    results["a click outside closes"] = until("outside", lambda: quiet.dock("!" + SHOWN))

    # ---------- the search bar ----------
    time.sleep(1)
    quiet.click(dots)
    until("opens for the search", lambda: quiet.dock(SHOWN))
    time.sleep(0.8)
    quiet.click(quiet.dock("middle($('.sb-ico'))"))
    time.sleep(1.2)
    results["search open"] = quiet.dock("everything()")
    results["search hint"] = quiet.dock("$('.sb-ph').textContent")
    quiet.type("rust")
    time.sleep(0.7)
    results["search: rust"] = quiet.dock("everything()")
    quiet.picture("search")
    for key in ["ArrowDown", "ArrowDown", "ArrowDown", "ArrowUp"]:
        quiet.key(key)
        results.setdefault("arrows", []).append(quiet.dock("all('.sel').map((b) => b.textContent)"))
    quiet.call("Input.insertText", {"text": "y"})
    results["search: rusty"] = quiet.dock("everything()")
    quiet.key("Escape")
    results["Escape empties the search"] = quiet.dock("({bar: bar(), left: inOrder().length})")
    quiet.type("Zebra 42")
    results["search: no tab"] = quiet.dock("everything()")
    quiet.key("Escape")
    for q in ["nothing.com", "brave://settings", "notes.txt", "localhost:99/a b", "192.168.1.1"]:
        quiet.type(q)
        results["web: " + q] = quiet.dock("({...row($('.web')), picture: $('.wico').innerHTML.length > 50, first: inOrder()[0].matches('.web'), sel: $('.web').matches('.sel')})")
        quiet.key("Escape")
    quiet.key("Escape")
    time.sleep(1.2)
    results["search closed"] = quiet.dock("everything()")
    quiet.type("m")  # just start typing
    results["typing opens the search"] = until("typing", lambda: quiet.dock("bar().text === 'm' && ({bar: bar(), left: inOrder().map((b) => b.textContent)})"))
    results["the website heard"] = quiet.run("heard")
    time.sleep(1)
    quiet.click(quiet.dock("middle($('.sb-x'))"))
    time.sleep(1.2)
    results["the × closes the search"] = quiet.dock("({bar: bar(), tray: tray()})")
    quiet.key("Escape")

    # ---------- what bubbles do ----------
    background().run(f"{FIND}('/music').then((t) => chrome.tabs.update(t.id, {{pinned: true, muted: true}}))")
    quiet.front()
    time.sleep(1)
    quiet.click(dots)
    until("opens for the tabs", lambda: quiet.dock(SHOWN))
    rust.run("document.title = 'A new title'")
    results["a title changes"] = until("new title", lambda: quiet.dock("!!named('A new title') && row(named('A new title')).tip"))
    results["pinned and muted"] = quiet.dock("row(named('Rusty music'))")
    time.sleep(0.9)
    quiet.mouse("mouseMoved", *quiet.dock("(()=>{const r=named('Close me').getBoundingClientRect();return [r.right-30,r.y+r.height/2]})()"), button="none")
    results["the × lights up"] = quiet.dock("all('.close-hover').map((b) => b.textContent)")
    quiet.click(quiet.dock("(()=>{const r=named('Close me').getBoundingClientRect();return [r.right-30,r.y+r.height/2]})()"))
    results["the × closes a tab"] = until("tab closed", lambda: quiet.dock("!named('Close me')") and not any("/close" in u for u in urls()))
    time.sleep(0.7)
    results["still open"] = quiet.dock("({button: button(), left: inOrder().map((b) => b.textContent)})")
    quiet.click(quiet.dock("(()=>{const r=named('Strict page').getBoundingClientRect();return [r.x+20,r.y+r.height/2]})()"))
    results["a click goes to the tab"] = until("tab activated", lambda: "Strict page" in active() and active())
    results["and the bubbles close"] = until("closed behind", lambda: quiet.dock("!" + SHOWN))
    quiet.front()
    quiet.click(dots)
    until("opens for a new tab", lambda: quiet.dock(SHOWN))
    time.sleep(0.9)
    before = len(urls())
    quiet.click(quiet.dock("middle($('.add'))"))
    results["+ opens a tab"] = until("new tab", lambda: len(urls()) == before + 1)
    results["+ opens"] = background().run("chrome.tabs.query({active: true}).then((t) => t.map((x) => x.pendingUrl || x.url))")

    rust.front()
    rust.click(rust.dock("middle($('.dots'))"))
    until("opens on a short page", lambda: rust.dock(SHOWN))
    time.sleep(1.2)
    rust.click(rust.dock("middle(named('Middle click me'))"), "middle")
    results["a middle click closes a tab"] = until("tab middle clicked", lambda: rust.dock("!named('Middle click me')") and not any("/middle" in u for u in urls()))
    quiet.front()
    quiet.key("Escape")
    time.sleep(0.6)
    quiet.click(dots)
    until("opens on a long page", lambda: quiet.dock(SHOWN))
    time.sleep(1.2)
    quiet.click(quiet.dock("middle(named('Frame page'))"), "middle")
    time.sleep(1)
    print("a middle click also works on a long page:", not any("/outer" in u for u in urls()))


def keys(base, quiet, rust, music, chat, strict, outer, close, middle):
    site = base.split("//")[1]
    alone = lambda t: t.replace(site, "SITE")
    quiet.front()
    until("button on the page", lambda: quiet.dock("$('.dots').className === 'dots'"))
    dots = quiet.dock("middle($('.dots'))")

    # ---------- Alt+S ----------
    time.sleep(0.3)
    quiet.run("heard.length = 0; box.focus()")
    quiet.key("Alt", "AltLeft", 18)
    quiet.key("s", alt=True)
    quiet.type("ru")  # at once, without waiting
    results["Alt+S"] = quiet.dock("({bar: bar(), button: button()})")
    time.sleep(0.9)
    results["Alt+S, settled"] = quiet.dock("everything()")
    results["the website heard of Alt+S"] = quiet.run("heard")
    quiet.key("s", alt=True)
    results["Alt+S closes"] = until("Alt+S closes", lambda: quiet.dock("!" + SHOWN))
    results["the cursor goes back"] = quiet.run("document.activeElement.id")
    time.sleep(1.4)
    results["and the search is empty"] = quiet.dock("bar()")
    quiet.key("س", "KeyS", 83, alt=True)
    results["Alt+S on an Arabic keyboard"] = until("arabic", lambda: quiet.dock(SHOWN + " && bar().cursor"))
    quiet.type(site + "/rust?opened")
    quiet.key("Enter")
    results["Enter opens a site"] = until("site opened", lambda: [alone(u) for u in urls()].index("http://SITE/rust?opened") - [alone(u) for u in urls()].index("http://SITE/quiet"))
    quiet.front()
    quiet.key("s", alt=True)
    quiet.type("two words")
    quiet.key("Enter")
    results["Enter searches the web"] = until("searched", lambda: [u.split("/search")[0] for u in urls() if "two" in u])
    results["the search is in front, next to it"] = background().run("chrome.tabs.query({}).then((t) => { const q = t.findIndex((x) => x.url.includes('/quiet')); return [t[q + 1].active, t[q + 1].id !== t[q].id]; })")

    chat.front()
    chat.run("heard.length = 0; box.focus()")
    chat.key("s", alt=True)
    chat.type("fram")
    until("the tabs are there", lambda: chat.dock("inOrder().length > 1"))
    results["on a chat site"] = chat.dock("({bar: bar(), left: inOrder().map((b) => b.textContent)})")
    results["the chat box"] = chat.run("[box.value, heard]")
    chat.key("Escape")
    chat.key("Escape")
    chat.key("Escape")
    chat.type("ok")
    results["typing in the chat again"] = chat.run("[box.value, document.activeElement.id]")
    outer.front()
    outer.run("frames[0].focus(); frames[0].box.focus()")
    outer.key("s", alt=True)
    results["Alt+S in a frame"] = until("Alt+S in a frame", lambda: outer.dock(SHOWN + " && bar().cursor"))
    outer.type("x")
    results["typing after that"] = [outer.dock("bar().text"), outer.run("frames[0].box.value"), outer.run("frames[0].heard")]
    outer.key("Escape")
    outer.key("Escape")
    outer.key("Escape")
    # printed, not compared: version 1 let a website that knew its address read which sites have an icon
    print("a website can reach the site icons:", quiet.run("fetch('" + address() + "/_favicon/?size=32&pageUrl=x').then(() => true, () => false)"))
    outer.run("postMessage({glassTabs: 'open-search'}, '*')")
    time.sleep(0.5)
    results["a page can't open it"] = outer.dock("button()")

    # ---------- the toolbar button, Alt+Q and settings ----------
    quiet.front()
    send = lambda event, args: background().run(f"{FIND}('/quiet').then((tab) => {{ chrome.{event}.dispatch({args}); }})")
    send("action.onClicked", "tab")
    results["the toolbar button opens"] = until("toolbar", lambda: quiet.dock(SHOWN + " && inOrder().map((b) => b.textContent)"))
    send("commands.onCommand", "'toggle-dock', tab")
    results["Alt+Q closes"] = until("Alt+Q", lambda: quiet.dock("!" + SHOWN))
    send("contextMenus.onClicked", "{menuItemId: 'gt-hide-site'}, tab")
    results["hidden on a site"] = until("hidden", lambda: quiet.dock("$('.wrap').matches('.site-hidden') && box('.dots')"))
    results["remembered"] = background().run("chrome.storage.local.get('gtHidden')")
    send("contextMenus.onClicked", "{menuItemId: 'gt-hide-site'}, tab")
    results["shown again"] = until("shown", lambda: quiet.dock("!$('.wrap').matches('.site-hidden')"))
    quiet.mouse("mousePressed", *dots)
    for step in range(1, 9):
        quiet.mouse("mouseMoved", dots[0] - step * 40, dots[1] - step * 70, buttons=1)
    results["held"] = quiet.dock("({at: box('.dots').slice(2), is: $('.dots').matches('.dragging')})")
    quiet.mouse("mouseReleased", dots[0] - 320, dots[1] - 560)
    time.sleep(1)
    results["dragged"] = quiet.dock("button()")
    results["dragged, remembered"] = background().run("chrome.storage.local.get('gtPos')")
    chat.front()
    time.sleep(0.8)
    results["dragged, on another page"] = chat.dock("box('.dots')")
    quiet.front()
    quiet.click(quiet.dock("middle($('.dots'))"))
    until("opens at the top", lambda: quiet.dock(SHOWN))
    time.sleep(1.2)
    results["opens below the button"] = quiet.dock("({button: button(), tray: tray()})")
    quiet.run("document.body.requestFullscreen()", gesture=True)
    results["full screen"] = until("full screen", lambda: quiet.dock("$('.wrap').matches('.fs') && !%s && box('.dots')" % SHOWN))
    quiet.run("document.exitFullscreen()")
    results["full screen ends"] = until("full screen ends", lambda: quiet.dock("!$('.wrap').matches('.fs') && box('.dots')"))

    # ---------- the dropdown ----------
    window = background().run(f"{FIND}('/quiet').then((t) => t.windowId)")
    ext = background().run("chrome.runtime.id")
    drop = open_page(f"chrome-extension://{ext}/popup.html?win={window}")
    look = lambda code: drop.run(f"(() => {{ const root = document; {LOOK} return {code}; }})()")
    until("dropdown", lambda: look("document.body.matches('.ready')"))
    time.sleep(0.8)
    mine = "inOrder().map(row).filter((r) => !/popup|Glass Tabs/.test(r.text + r.tip))"
    results["dropdown"] = look("({count: $('#count').textContent, body: document.body.className, bar: bar(), bubbles: %s})" % mine)
    drop.picture("dropdown")
    drop.type("rust")
    time.sleep(0.8)
    results["dropdown: search"] = look("({bar: bar(), header: $('header').className, held: !!document.body.style.minHeight, bubbles: %s})" % mine)
    drop.key("ArrowDown")
    results["dropdown: arrow"] = look("all('.sel').map((b) => b.textContent)")
    drop.key("Escape")
    drop.key("Escape")
    time.sleep(0.8)
    results["dropdown: closed search"] = look("({bar: bar(), header: $('header').className, held: !!document.body.style.minHeight})")
    drop.key("s", alt=True)
    time.sleep(0.8)
    results["dropdown: Alt+S"] = look("bar()")
    drop.key("s", alt=True)
    time.sleep(0.8)
    results["dropdown: Alt+S again"] = look("bar()")
    time.sleep(0.5)
    drop.click(look("(()=>{const r=named('Rusty music').getBoundingClientRect();return [r.right-20,r.y+r.height/2]})()"))
    results["dropdown: closes a tab"] = until("dropdown closes a tab", lambda: look("!named('Rusty music') && $('#count').textContent"))
    time.sleep(0.5)
    drop.click(look("(()=>{const r=named('Chat page').getBoundingClientRect();return [r.x+20,r.y+r.height/2]})()"))
    results["dropdown: goes to a tab"] = until("dropdown goes", lambda: "Chat page" in active() and not any("popup.html" in t["url"] for t in tool("/json/list")))

    # on the browser's own pages the toolbar button opens it
    settings = open_page("chrome://version")
    settings.front()
    background().run("chrome.tabs.query({active: true}).then(([tab]) => { chrome.action.onClicked.dispatch(tab); })")
    results["on the browser's pages"] = until("dropdown on the browser's page", lambda: [t["url"].split("?")[0].split("/")[-1] for t in tool("/json/list") if "popup.html" in t["url"]])

    # ---------- a new copy of the extension takes over ----------
    whole_browser = Page(tool("/json/version")["webSocketDebuggerUrl"])
    behind = whole_browser.call("Target.createTarget", {"url": base + "/quiet?behind", "background": True})["result"]["targetId"]
    behind = Page(f"ws://127.0.0.1:{PORT}/devtools/page/{behind}")
    until("a tab in the back", lambda: behind.run("document.hidden && document.readyState === 'complete' && location.search === '?behind'"))
    time.sleep(1)
    print("buttons in a tab nobody has looked at yet:", behind.run("document.querySelectorAll('glass-tabs-root').length"))
    behind.front()
    results["a tab opened in the back, once you look at it"] = until("button when looked at", lambda: behind.dock("button()"))
    whole_browser.call("Extensions.loadUnpacked", {"path": EXT})
    time.sleep(2.5)
    quiet.front()
    results["after a reload: one button"] = until("one button", lambda: quiet.run("document.querySelectorAll('glass-tabs-root').length") == 1)
    quiet.click(until("button after a reload", lambda: quiet.dock("middle($('.dots'))")))
    results["after a reload: opens"] = until("opens after a reload", lambda: quiet.dock(SHOWN + " && inOrder().length > 4"))
    quiet.key("s", alt=True)
    quiet.type("q")
    results["after a reload: search"] = until("search after a reload", lambda: quiet.dock("bar().text === 'q'"))


def main():
    server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Site)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    profile = tempfile.mkdtemp(prefix="gt-probe-")
    brave = subprocess.Popen([BRAVE, f"--user-data-dir={profile}", f"--remote-debugging-port={PORT}", "--headless=new", "--no-first-run",
                              "--mute-audio", "--enable-unsafe-extension-debugging", "--window-size=1200,800", "--disable-features=DisableLoadExtensionCommandLineSwitch",
                              "--host-resolver-rules=MAP * ~NOTFOUND , EXCLUDE localhost , EXCLUDE 127.0.0.1",
                              f"--load-extension={EXT}", "about:blank"], stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    try:
        for _ in range(80):
            try:
                if any(t["type"] == "service_worker" for t in tool("/json/list")):
                    break
            except OSError:
                pass
            time.sleep(0.25)
        base = f"http://localhost:{server.server_port}"
        for half in [bubbles, keys]:
            if HALF in ("", half.__name__):
                for t in tool("/json/list"):  # the other half's pages, or there would be two of each
                    if t["url"].startswith(base):
                        urllib.request.urlopen(f"http://127.0.0.1:{PORT}/json/close/{t['id']}").read()
                half(base, *(open_page(base + p) for p in PATHS))
    finally:
        with open(OUT, "w", encoding="utf-8") as f:
            json.dump(results, f, indent=1)
        subprocess.run(["taskkill", "/PID", str(brave.pid), "/T", "/F"], capture_output=True)
        time.sleep(1)
        shutil.rmtree(profile, ignore_errors=True)


if __name__ == "__main__":
    main()
