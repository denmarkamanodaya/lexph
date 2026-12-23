#!/usr/bin/python3 -I
"""Stand-in for the `claude` program (see claude.rs). Reads its plan from its own folder."""
import json, os, socket, subprocess, sys, time

HERE = os.path.dirname(os.path.abspath(__file__))


def load(name):
    with open(os.path.join(HERE, name)) as f:
        return json.load(f)


def save(name, value):
    path = os.path.join(HERE, name)
    with open(path + ".new", "w") as f:
        json.dump(value, f)
    os.replace(path + ".new", path)


def emit(line):
    print(json.dumps(line), flush=True)


class Tools:
    """One MCP client: through the configured program when it exists, else straight to its socket."""

    def __init__(self, config):
        server = json.loads(config)["mcpServers"]["lexph"]
        self.id = 0
        self.replies = []
        if os.path.exists(server["command"]):
            pipe = subprocess.PIPE
            child = subprocess.Popen([server["command"], *server["args"]], stdin=pipe, stdout=pipe)
            self.out, self.input = child.stdin, child.stdout
        else:
            app = socket.socket(socket.AF_UNIX)
            app.connect(server["args"][1])
            self.out = self.input = app.makefile("rwb")
        self.request("initialize", {"protocolVersion": "2025-06-18"})
        self.send({"jsonrpc": "2.0", "method": "notifications/initialized"})
        self.request("tools/list", {})

    def send(self, message):
        self.out.write(json.dumps(message).encode() + b"\n")
        self.out.flush()

    def request(self, method, params):
        self.id += 1
        self.send({"jsonrpc": "2.0", "id": self.id, "method": method, "params": params})
        self.replies.append(json.loads(self.input.readline()))
        save("replies", self.replies)


def answer(argv, stdin):
    save("started", {"argv": argv, "env": dict(os.environ), "cwd": os.getcwd(),
                     "pid": os.getpid(), "stdin": stdin})
    tools = None
    emit_message = True
    for step in load("lines"):
        if emit_message and "text" in step:
            emit({"type": "stream_event", "event": {"type": "message_start"}})
            emit_message = False
        if "line" in step:
            emit(step["line"])
        elif "text" in step:
            delta = {"type": "text_delta", "text": step["text"]}
            emit({"type": "stream_event", "event": {"type": "content_block_delta", "delta": delta}})
        elif "sleep" in step:
            time.sleep(step["sleep"])
        elif "call" in step:
            time.sleep(0.2)  # the text printed before a call arrives before the call
            tools = tools or Tools(argv[argv.index("--mcp-config") + 1])
            tools.request("tools/call", step["call"])
            emit_message = True


argv = sys.argv[1:]
if argv == ["auth", "status"]:
    emit(load("auth"))
else:
    answer(argv, sys.stdin.read())
