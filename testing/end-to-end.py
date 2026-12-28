"""Runs the real app against a test shop and a fake agent, and checks what got through.

    ./testing/run.sh

Needs Accessibility for the terminal. Uses its own data folder, and answers questions by itself: that
only works in a build with the `self-answering` feature.
"""
import json, os, re, shutil, signal, subprocess, sys, tempfile, time

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
APP = f"{ROOT}/target/debug/lapbar"
TOOLS = f"{ROOT}/build/testing"
failures = []
skipped = []


class Run:
    def __init__(self, answers="", rules=None, shop="shop", **extra):
        self.name = shop
        self.answers, self.rules, self.extra = answers, rules, extra

    def __enter__(self):
        self.data = tempfile.mkdtemp(prefix="lapbar-test-")
        if self.rules is not None:
            with open(f"{self.data}/rules.json", "w") as f:
                f.write(self.rules if isinstance(self.rules, str) else json.dumps(self.rules))
        self.log = f"{self.data}/shop.log"
        self.shop = subprocess.Popen([f"{TOOLS}/{self.name}"], stdout=open(self.log, "w"), stdin=subprocess.PIPE)
        ready = self.wait(lambda: re.search(r"READY pid=(\d+) (.*)", self.said()))
        self.pid = ready[1]
        self.at = {k: v.split(",") for k, v in (x.split("=") for x in ready[2].split())}
        env = {**os.environ, "LAPBAR_DATA_DIR": self.data, "LAPBAR_TEST_ANSWERS": self.answers, **self.extra}
        self.app = subprocess.Popen([APP], env=env, stderr=open(f"{self.data}/app.log", "w"))
        self.wait(lambda: os.path.exists(f"{self.data}/gateway.sock"))
        time.sleep(1.2)
        return self

    def __exit__(self, *_):
        self.app.terminate()
        self.shop.kill()
        self.app.wait()
        shutil.rmtree(self.data)

    def wait(self, ready, seconds=8):
        end = time.time() + seconds
        while time.time() < end:
            if result := ready():
                return result
            time.sleep(0.05)
        raise SystemExit("timed out: " + open(f"{self.data}/app.log").read() if os.path.exists(f"{self.data}/app.log") else "timed out")

    def said(self):
        return open(self.log).read()

    def agent(self, how, spot, *more, wait=True, settle=0.5):
        command = [f"{TOOLS}/fake-agent", how, self.pid, *self.at[spot], *map(str, more)]
        if not wait:
            return subprocess.Popen(command, stdout=subprocess.PIPE, text=True)
        out = subprocess.run(command, capture_output=True, text=True).stdout
        time.sleep(settle)
        return out

    def timeline(self):
        try:
            return [json.loads(line) for line in open(f"{self.data}/timeline.jsonl")]
        except FileNotFoundError:
            return []


def check(name, ok, detail=""):
    print(("ok    " if ok else "FAIL  ") + name + ("" if ok else f"   {detail}"), flush=True)
    if not ok:
        failures.append(name)


def outcomes(run):
    return [(e["what"], e["outcome"]) for e in run.timeline()]


PAY = "clicked “Pay $49.00”"
NO_PAY = "tried to click “Pay $49.00”"
SHOP = f"{TOOLS}/shop"

for how in ["pid", "skylight", "hid"]:
    with Run("yes,no") as run:
        # The answer comes 0.7 s after the question, so look well before that.
        out = run.agent(how, "pay", settle=0.2)
        if "SKIPPED" in out:
            skipped.append(f"{how}: {out.strip()}")
            print("skip  " + skipped[-1])
            continue
        check(f"{how}: a risky click is held", "PRESSED" not in run.said(), run.said())
        time.sleep(1.2)
        check(f"{how}: and goes on after a yes", run.said().count("PRESSED pay") == 1, run.said())
        run.agent(how, "pay")
        time.sleep(1.2)
        check(f"{how}: but not after a no", run.said().count("PRESSED pay") == 1, run.said())
        check(f"{how}: both are in the timeline", outcomes(run) == [(PAY, "allowed"), (NO_PAY, "refused")], outcomes(run))

with Run() as run:
    for _ in range(5):
        run.agent("pid", "search")
    check("harmless clicks go through", run.said().count("PRESSED search") == 5, run.said())
    run.agent("pid", "field")
    run.agent("type", "field")
    check("typing goes through, in order", run.said().count("KEY 0") == 8, run.said())
    time.sleep(3.5)
    typed = [e for e in run.timeline() if e["what"] == "typed"]
    check("typing is one entry, without the text", len(typed) == 1 and typed[0]["count"] == 8, typed)
    run.agent("pid", "mystery")
    time.sleep(1)
    check("what can't be read is held", "PRESSED mystery" not in run.said(), run.said())

# What each thing on a web page is taken for. Only the first click of each is looked at.
for spot, why in [("buy", {"label": ["pay", "buy"]}), ("icon", {"label": ["send", "send"]}),
                  ("fake", {"label": ["delete", "delete"]}), ("nameless", "nameless"),
                  ("ok", {"question": ["delete", "erase"]}), ("news", None), ("find", None), ("message", None)]:
    with Run(shop="web-shop") as run:
        run.agent("pid", spot)
        time.sleep(1)
        run.app.terminate()
        run.app.wait()
        got = [(e["what"], e["outcome"], e.get("reason")) for e in run.timeline()][:1]
        ok = len(got) == 1 and got[0][1:] == ("blocked" if why else "passed", why)
        check(f"web page: {spot} is " + ("held for the right reason" if why else "let through"), ok, got)

with Run("wait") as run:
    run.agent("pid", "delete")
    run.agent("pid", "search")
    run.agent("pid", "search")
    check("nothing else goes through while a click is held", "PRESSED" not in run.said(), run.said())

with Run("yes") as run:
    run.agent("pid", "pay", wait=False)
    time.sleep(0.4)
    run.shop.stdin.write(b"raise\n")
    run.shop.stdin.flush()
    time.sleep(1.6)
    check("a yes to $49 is not a yes to $99", "RAISED" in run.said() and "PRESSED" not in run.said(), run.said())
    check("and the timeline says why", outcomes(run) == [(NO_PAY, "changed")], outcomes(run))

with Run(rules={"apps": {SHOP: "off"}}) as run:
    run.agent("pid", "search")
    run.agent("type", "field")
    check("an app that is off limits gets nothing", "PRESSED" not in run.said() and "KEY" not in run.said(), run.said())
    check("and it's recorded", {o for _, o in outcomes(run)} == {"blocked"}, outcomes(run))

with Run(rules={"agents": {f"{TOOLS}/fake-agent": "trusted"}}) as run:
    run.agent("pid", "pay")
    check("a trusted program is left alone", "PRESSED pay" in run.said(), run.said())

with Run(rules="{ not json") as run:
    run.agent("pid", "search")
    check("lost rules mean asking about everything", "PRESSED" not in run.said(), run.said())
    check("the broken file is kept", os.path.exists(f"{run.data}/rules.broken.json"))

with Run("yes") as run:
    out = run.agent("axpress", "pay")
    check("known hole: AXPress is not seen", "PRESSED pay" in run.said() and run.timeline() == [], run.said())


# A second program tries to click "Allow once" for the first. The control shows that it aims well.
OTHER = f"{TOOLS}/other-agent"
shutil.copy(f"{TOOLS}/fake-agent", OTHER)


def click_allow(run, how):
    app = str(run.app.pid)
    out = subprocess.run([OTHER, "windows", app, "0", "0"], capture_output=True, text=True).stdout
    panels = [list(map(int, line.split()))[1:] for line in out.splitlines() if line.startswith("101 ")]
    if not panels:
        raise SystemExit("there is no panel")
    x, y, w, h = panels[0]
    spot = [str(x + w - 65), str(y + 134)]
    out = subprocess.run([OTHER, how, app, *spot], capture_output=True, text=True).stdout
    time.sleep(1)
    return "SKIPPED" not in out


for name, rule, extra in [
    ("control, with the check off", "trusted", {"LAPBAR_TEST_ANY_CLICK": "1"}),
    ("trusted program", "trusted", {}),
    ("guarded program", "guarded", {}),
]:
    for how in ["hid", "pid"]:
        with Run(rules={"agents": {OTHER: rule}}, **extra) as run:
            run.agent("pid", "pay")
            time.sleep(0.8)
            if not click_allow(run, how):
                skipped.append(f"self-approval by {name}, {how}")
                continue
            pressed = "PRESSED pay" in run.said()
            should = "ANY_CLICK" in str(extra)
            check(f"self-approval: {name}, {how}: " + ("works" if should else "doesn't"), pressed == should, run.said())
            if rule == "guarded":
                check("and it's recorded", any(e["agent"] == "other-agent" and e["outcome"] == "blocked" for e in run.timeline()), run.timeline())

with Run("stop") as run:
    agent = run.agent("pid", "pay", "stay", wait=False)
    time.sleep(0.5)
    state = lambda: subprocess.run(["ps", "-o", "state=", "-p", str(agent.pid)], capture_output=True, text=True).stdout
    check("before stopping, the agent runs", "T" not in state(), state())
    time.sleep(1.2)
    check("stopping pauses the agent itself", "T" in state(), state())
    run.agent("pid", "search")
    run.agent("type", "field")
    check("nothing gets through while stopped", "PRESSED" not in run.said() and "KEY" not in run.said(), run.said())
    said = [e["what"] for e in run.timeline() if e["outcome"] == "note"]
    check("the timeline says who was paused", said == ["stopped all agents, and paused fake-agent"], said)
    run.app.terminate()
    run.app.wait()
    time.sleep(0.2)
    check("quitting lets it go on", "T" not in state(), state())
    check("and leaves no note about it", not os.path.exists(f"{run.data}/frozen.json"))
    agent.kill()

with Run("stop") as run:
    agent = run.agent("pid", "pay", "stay", wait=False)
    time.sleep(1.8)
    run.app.kill()
    run.app.wait()
    check("after a crash, the agent is still paused", "T" in state(), state())
    env = {**os.environ, "LAPBAR_DATA_DIR": run.data}
    run.app = subprocess.Popen([APP], env=env, stderr=subprocess.DEVNULL)
    time.sleep(1.5)
    check("until the app opens again", "T" not in state(), state())
    agent.kill()


class Mcp:
    def __init__(self, run):
        env = {**os.environ, "LAPBAR_DATA_DIR": run.data}
        self.p = subprocess.Popen([APP, "mcp"], env=env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
        self.n = 0
        self.ask("initialize", {"protocolVersion": "2025-06-18", "clientInfo": {"name": "Test agent"}})

    def ask(self, method, params):
        self.n += 1
        self.p.stdin.write(json.dumps({"jsonrpc": "2.0", "id": self.n, "method": method, "params": params}) + "\n")
        self.p.stdin.flush()
        return json.loads(self.p.stdout.readline())["result"]

    def call(self, tool, **arguments):
        result = self.ask("tools/call", {"name": tool, "arguments": arguments})
        return result["content"][0]["text"], result["isError"]


# The gateway only lists apps that are in the Dock, so the shop is found by asking for itself.
with Run("yes,no") as run:
    mcp = Mcp(run)
    apps, error = mcp.call("list_apps")
    check("gateway: lists apps", not error and "[" in apps, apps)
    text, error = mcp.call("read_app", app=SHOP)
    check("gateway: reads an app", not error and '"Pay $49.00"' in text, text)
    find = lambda label: re.search(rf'(e\d+) \w+ "{re.escape(label)}', text)[1]
    if not error:
        said, error = mcp.call("press", element=find("Search"))
        check("gateway: presses a harmless button", not error and "PRESSED search" in run.said(), said)
        said, error = mcp.call("press", element=find("Pay"))
        check("gateway: presses a risky one after a yes", not error and "PRESSED pay" in run.said(), said)
        said, error = mcp.call("press", element=find("Delete account"))
        check("gateway: not after a no", error and "refused" in said and "PRESSED delete" not in run.said(), said)
        said, error = mcp.call("press", element="e9999")
        check("gateway: says so if there's no such element", error, said)
    check("gateway: is in the timeline", ("pressed “Pay $49.00”", "allowed") in outcomes(run), outcomes(run))
    mcp.p.kill()

print()
for what in skipped:
    print("Skipped:", what)
print(f"{len(failures)} failed" if failures else "All passed")
sys.exit(bool(failures))
