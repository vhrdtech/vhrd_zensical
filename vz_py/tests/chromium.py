"""A headless Chromium driven over the DevTools protocol on a pipe (`--remote-debugging-pipe`), standard library only,
for the tests that use a page as a reader does: real mouse and keys, waits on the page's state, never on time alone.
"""

from __future__ import annotations

import fcntl
import json
import os
import queue
import shutil
import subprocess
import tempfile
import threading
import time

# how long a wait for the page's state lasts before the test fails
WAIT_S_MAX = 15.0
# how long the browser may take to start: the first start on a fresh CI runner reads all of Chrome from a cold disk
START_S_MAX = 60.0


def find() -> str | None:
    """The Chromium on PATH, or None"""
    for name in ("chromium", "chromium-browser", "google-chrome-stable", "google-chrome"):
        path = shutil.which(name)
        if path:
            return path
    return None


class Chromium:
    """One browser with one page; `call` sends a command to the page, `events` collects what the page reports"""

    def __init__(self, exe: str, profile: str):
        to_browser_r, to_browser_w = os.pipe()
        from_browser_r, from_browser_w = os.pipe()
        # above 4, so placing them at 3 and 4 in the child overwrites neither
        high_r = fcntl.fcntl(to_browser_r, fcntl.F_DUPFD_CLOEXEC, 10)
        high_w = fcntl.fcntl(from_browser_w, fcntl.F_DUPFD_CLOEXEC, 10)
        os.close(to_browser_r)
        os.close(from_browser_w)

        def pipes():
            os.dup2(high_r, 3)
            os.dup2(high_w, 4)

        self._log = tempfile.TemporaryFile()
        self.proc = subprocess.Popen(
            [
                exe,
                "--headless=new",
                "--remote-debugging-pipe",
                f"--user-data-dir={profile}",
                "--no-first-run",
                "--no-default-browser-check",
                "--disable-gpu",
                "--disable-extensions",
                "--window-size=1200,900",
                "about:blank",
            ],
            stdin=subprocess.DEVNULL,
            stdout=subprocess.DEVNULL,
            stderr=self._log,
            close_fds=False,
            preexec_fn=pipes,
        )
        os.close(high_r)
        os.close(high_w)
        self._out = os.fdopen(to_browser_w, "wb", buffering=0)
        self._in = os.fdopen(from_browser_r, "rb", buffering=0)
        self._next = 0
        self._replies: dict[int, queue.Queue] = {}
        self._lock = threading.Lock()
        self.events: queue.Queue = queue.Queue()
        threading.Thread(target=self._read, daemon=True).start()
        try:
            targets = self.send("Target.getTargets", wait_s=START_S_MAX)["targetInfos"]
        except (RuntimeError, OSError) as e:
            code = self.proc.poll()
            self.proc.kill()
            self.proc.wait()
            self._log.seek(0)
            said = self._log.read().decode(errors="replace")[-2000:]
            raise RuntimeError(f"the browser did not start (exit code {code}): {e}\n{said}") from e
        page = next(t for t in targets if t["type"] == "page")
        self.session = self.send("Target.attachToTarget", targetId=page["targetId"], flatten=True)["sessionId"]
        for domain in ("Page", "Runtime"):
            self.call(f"{domain}.enable")

    def _read(self):
        buf = b""
        while True:
            chunk = self._in.read(65536)
            if not chunk:
                return
            buf += chunk
            while b"\0" in buf:
                raw, buf = buf.split(b"\0", 1)
                msg = json.loads(raw)
                if "id" in msg:
                    # a posted command's reply has no queue
                    replies = self._replies.get(msg["id"])
                    if replies is not None:
                        replies.put(msg)
                else:
                    self.events.put(msg)

    def send(self, method: str, session: str | None = None, wait_s: float = WAIT_S_MAX, **params):
        """One command and its result; a protocol error raises"""
        with self._lock:
            self._next += 1
            n = self._next
            replies = self._replies[n] = queue.Queue()
        msg = {"id": n, "method": method, "params": params}
        if session:
            msg["sessionId"] = session
        self._out.write(json.dumps(msg).encode() + b"\0")
        try:
            reply = replies.get(timeout=wait_s)
        except queue.Empty:
            reply = None
        finally:
            self._replies.pop(n, None)
        if reply is None or "error" in reply:
            raise RuntimeError(f"{method}: {reply}")
        return reply.get("result", {})

    def post(self, method: str, **params):
        """A command to the page whose reply is not awaited: one that a dialog it opens holds up"""
        with self._lock:
            self._next += 1
            n = self._next
        msg = {"id": n, "method": method, "params": params, "sessionId": self.session}
        self._out.write(json.dumps(msg).encode() + b"\0")

    def event(self, method: str):
        """Waits for the next event `method`; earlier events of other kinds are dropped"""
        deadline = time.monotonic() + WAIT_S_MAX
        while True:
            left = deadline - time.monotonic()
            if left <= 0:
                raise AssertionError(f"timed out waiting for {method}")
            try:
                msg = self.events.get(timeout=left)
            except queue.Empty:
                continue
            if msg.get("method") == method:
                return msg["params"]

    def call(self, method: str, **params):
        """A command to the page"""
        return self.send(method, self.session, **params)

    def js(self, expression: str):
        """The value of `expression` in the page; a thrown error raises"""
        r = self.call("Runtime.evaluate", expression=expression, returnByValue=True, awaitPromise=True)
        if "exceptionDetails" in r:
            raise RuntimeError(f"{expression}: {r['exceptionDetails']}")
        return r["result"].get("value")

    def wait(self, expression: str, what: str):
        """Waits until `expression` is truthy in the page and returns its value"""
        deadline = time.monotonic() + WAIT_S_MAX
        while time.monotonic() < deadline:
            try:
                value = self.js(expression)
            except RuntimeError:
                value = None
            if value:
                return value
            time.sleep(0.05)
        raise AssertionError(f"timed out waiting for {what}: {expression}")

    def open(self, url: str):
        """Opens `url` and waits until it has loaded"""
        self.call("Page.navigate", url=url)
        self.wait(f"location.href === {json.dumps(url)} && document.readyState === 'complete'", url)

    def mouse(self, kind: str, x: float, y: float, clicks: int = 1):
        self.call("Input.dispatchMouseEvent", type=kind, x=x, y=y, button="left", clickCount=clicks)

    def drag(self, start: tuple[float, float], end: tuple[float, float]):
        """Presses the left button at `start`, moves to `end` in steps and lets go, as a hand selecting text"""
        self.mouse("mousePressed", *start)
        for i in range(1, 6):
            x = start[0] + (end[0] - start[0]) * i / 5
            y = start[1] + (end[1] - start[1]) * i / 5
            self.call("Input.dispatchMouseEvent", type="mouseMoved", x=x, y=y, button="left", buttons=1)
        self.mouse("mouseReleased", *end)

    def click(self, selector: str, *, opens_dialog: bool = False):
        """A click in the middle of the element `selector` matches, scrolled into view first"""
        x, y = self.wait(
            f"(() => {{ const e = document.querySelector({json.dumps(selector)}); if (!e) return null;"
            " e.scrollIntoView({block: 'nearest'});"
            " const r = e.getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()",
            selector,
        )
        self.mouse("mousePressed", x, y)
        if opens_dialog:
            self.post("Input.dispatchMouseEvent", type="mouseReleased", x=x, y=y, button="left", clickCount=1)
        else:
            self.mouse("mouseReleased", x, y)

    def key(self, key: str, code: str, keycode: int, text: str = "", modifiers: int = 0):
        """A key pressed and released where the focus is"""
        down = {"type": "keyDown", "key": key, "code": code, "windowsVirtualKeyCode": keycode, "modifiers": modifiers}
        if text:
            down["text"] = text
        self.call("Input.dispatchKeyEvent", **down)
        self.call("Input.dispatchKeyEvent", type="keyUp", key=key, code=code, windowsVirtualKeyCode=keycode)

    def type(self, text: str):
        """Text typed where the focus is"""
        self.call("Input.insertText", text=text)

    def close(self):
        try:
            self.send("Browser.close")
        except (RuntimeError, OSError, queue.Empty):
            pass
        try:
            self.proc.wait(timeout=WAIT_S_MAX)
        except subprocess.TimeoutExpired:
            self.proc.kill()
            self.proc.wait()
