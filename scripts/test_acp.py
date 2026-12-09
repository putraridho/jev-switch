#!/usr/bin/env python3
"""Drive the real `jev-acp` binary as an editor would, with the PTY suite's fake claude and
fake Jev (no network, no quota).

Run:  cargo build --bin jev-acp && python3 -I scripts/test_acp.py
"""

import json
import os
import queue
import subprocess
import sys
import threading

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from pty_ux.fakes import ROOT, World, start_jev  # noqa: E402

BIN = os.path.join(ROOT, "target", "debug", "jev-acp")
WAIT = 30


class Editor:
    def __init__(self, world):
        self.log = open(os.path.join(world.tmp, "stderr.log"), "w+")
        self.proc = subprocess.Popen(
            [BIN], cwd=world.tmp, env=world.env(), stdin=subprocess.PIPE, stdout=subprocess.PIPE,
            stderr=self.log, text=True,
        )
        self.lines = queue.Queue()
        threading.Thread(target=self._read, daemon=True).start()
        self.next = 100

    def _read(self):
        for line in self.proc.stdout:
            self.lines.put(line)

    def send(self, message):
        self.proc.stdin.write(json.dumps({"jsonrpc": "2.0", **message}) + "\n")
        self.proc.stdin.flush()

    def call(self, method, params):
        self.next += 1
        self.send({"id": self.next, "method": method, "params": params})
        return self.next

    def until(self, wanted, choose=None):
        """Read until the reply to `wanted`; answer permission questions with `choose`.
        Returns (reply, updates, questions). Every stdout line must be JSON-RPC."""
        updates, questions = [], []
        while True:
            message = json.loads(self.lines.get(timeout=WAIT))
            assert message["jsonrpc"] == "2.0", message
            if message.get("method") == "session/update":
                updates.append(message["params"]["update"])
            elif message.get("method") == "session/request_permission":
                questions.append(message["params"])
                outcome = {"outcome": "cancelled"} if choose is None else {"outcome": "selected", "optionId": choose}
                self.send({"id": message["id"], "result": {"outcome": outcome}})
            elif message.get("id") == wanted:
                return message, updates, questions

    def prompt(self, session, text, choose=None):
        call = self.call("session/prompt", {"sessionId": session, "prompt": [{"type": "text", "text": text}]})
        return self.until(call, choose)

    def close(self):
        self.proc.stdin.close()
        return self.proc.wait(timeout=WAIT)


def said(updates):
    return "".join(u["content"]["text"] for u in updates if u["sessionUpdate"] == "agent_message_chunk")


def cli_args(world):
    with open(os.path.join(world.pids, "args.txt")) as f:
        return f.read().split()


def pid_file(world, name):
    path = os.path.join(world.pids, name)
    if not os.path.exists(path):
        return ""
    with open(path) as f:
        return f.read()


def thoughts(updates):
    return "".join(u["content"]["text"] for u in updates if u["sessionUpdate"] == "agent_thought_chunk")


def acceptance(url):
    """NEXT.md P1.3: handoff and rollback, permission honesty, side-effect failover, visible
    routing, quota visibility; with a fake codex next to the fake claude."""
    world = World(url, "acp-accept")
    world.add_codex()
    editor = Editor(world)
    try:
        editor.until(editor.call("initialize", {"protocolVersion": 1, "clientCapabilities": {}}))
        reply, _, _ = editor.until(editor.call("session/new", {"cwd": world.repo, "mcpServers": []}))
        session = reply["result"]["sessionId"]

        made = os.path.join(world.repo, "new.txt")
        _, updates, _ = editor.prompt(session, "use claude. please edit", choose="allow")
        assert "[jev] claude " in said(updates) and os.path.exists(made), said(updates)
        _, updates, _ = editor.prompt(session, "use codex. explain this file")
        assert "[jev] codex " in said(updates), "the provider is named: " + said(updates)
        assert "codex sends the editor no approval questions: in ask mode" in said(updates), "Ask mode cannot gate codex, and says so: " + said(updates)
        _, updates, _ = editor.prompt(session, "use claude. explain this file")
        assert "[jev] claude " in said(updates), said(updates)
        assert "no approval questions" not in said(updates), "claude asks the editor itself"
        assert "--resume" in cli_args(world), "claude keeps its session across a codex turn"
        assert "FAKE CODEX ANSWER" in pid_file(world, "prompt.txt"), "claude is told what codex did"
        _, updates, _ = editor.prompt(session, "use codex. explain this file")
        assert "resume" in pid_file(world, "codex-args.txt").split(), "codex keeps its session too"
        os.remove(made)
        _, updates, _ = editor.prompt(session, "use codex. explain this file")
        assert "rolled back since the last turn: new.txt" in said(updates), said(updates)
        assert "resume" not in pid_file(world, "codex-args.txt").split(), "codex starts fresh after the rollback"
        assert "rolled back outside" in pid_file(world, "codex-prompt.txt"), "and is told about it"
        _, updates, _ = editor.prompt(session, "use claude. explain this file")
        assert "--resume" not in cli_args(world), "the returning claude does not resume its stale session"
        assert "rolled back outside" in pid_file(world, "prompt.txt"), "and is told about it"
        assert "3 out" in thoughts(updates), "the turn's usage is shown: " + thoughts(updates)

        _, updates, _ = editor.prompt(session, "use claude. editfail")
        text = said(updates)
        assert "partial.txt" in text and "not asked to start over" in text, text
        assert "[jev] claude " in text and "[jev] codex " in text, "both attempts are named: " + text
        handed = pid_file(world, "codex-prompt.txt")
        assert "FAILED" in handed and "partial.txt" in handed, "codex is told what already ran"

        _, updates, questions = editor.prompt(session, "use claude. please approve", choose="allow")
        assert questions and "too fast for a person" in said(updates), said(updates)
        editor.until(editor.call("session/set_mode", {"sessionId": session, "modeId": "auto"}))
        _, updates, questions = editor.prompt(session, "use claude. please approve")
        assert not questions and "auto mode: tool requests run without asking" in said(updates), said(updates)
        assert "FAKE ALLOWED" in said(updates), said(updates)
        assert editor.close() == 0
    finally:
        if editor.proc.poll() is None:
            editor.proc.kill()
        editor.log.seek(0)
        sys.stderr.write(editor.log.read())


def basics(url):
    world = World(url, "acp")
    editor = Editor(world)
    try:
        reply, _, _ = editor.until(editor.call("initialize", {"protocolVersion": 1, "clientCapabilities": {}}))
        assert reply["result"]["protocolVersion"] == 1, reply

        reply, _, _ = editor.until(editor.call("session/new", {"cwd": "relative", "mcpServers": []}))
        assert reply["error"]["code"] == -32602, reply
        reply, _, _ = editor.until(editor.call("session/new", {"cwd": world.repo, "mcpServers": []}))
        session = reply["result"]["sessionId"]
        assert reply["result"]["modes"]["currentModeId"] == "ask", reply

        reply, updates, _ = editor.prompt(session, "explain this file")
        text = said(updates)
        assert reply["result"]["stopReason"] == "end_turn", (reply, updates)
        assert "[jev] claude " in text, "the route is visible: " + text
        assert text.count("FAKE ANSWER hello") == 1, "the answer is shown once: " + text
        assert any(u["sessionUpdate"] == "tool_call" for u in updates), updates

        reply, updates, questions = editor.prompt(session, "please approve", choose="allow")
        assert len(questions) == 1 and questions[0]["sessionId"] == session, questions
        assert "cargo test" in questions[0]["toolCall"]["title"], questions
        assert "FAKE ALLOWED" in said(updates), said(updates)

        reply, updates, questions = editor.prompt(session, "please approve", choose="reject")
        assert questions and "FAKE DENIED" in said(updates), (questions, said(updates))

        reply, _, questions = editor.prompt(session, "please approve", choose=None)
        assert questions and reply["result"]["stopReason"] == "cancelled", reply

        call = editor.call("session/prompt", {"sessionId": session, "prompt": [{"type": "text", "text": "be slow"}]})
        first = json.loads(editor.lines.get(timeout=WAIT))
        assert first["method"] == "session/update", first
        editor.send({"method": "session/cancel", "params": {"sessionId": session}})
        reply, _, _ = editor.until(call)
        assert reply["result"]["stopReason"] == "cancelled", reply

        made = os.path.join(world.repo, "new.txt")
        editor.prompt(session, "please edit", choose="allow")
        assert os.path.exists(made), "the fake turn creates a file"
        _, updates, _ = editor.prompt(session, "explain this file")
        assert "rolled back" not in said(updates), said(updates)
        assert "--resume" in cli_args(world), cli_args(world)
        os.remove(made)
        _, updates, _ = editor.prompt(session, "explain this file")
        assert "rolled back since the last turn: new.txt" in said(updates), said(updates)
        assert "--resume" not in cli_args(world), "a stale provider session is not resumed"
        _, updates, _ = editor.prompt(session, "explain this file")
        assert "rolled back" not in said(updates), "said once"

        reply, _, _ = editor.until(editor.call("session/set_mode", {"sessionId": session, "modeId": "plan"}))
        assert reply["result"] == {}, reply

        editor.proc.stdin.buffer.write(b"\xff not utf-8\n")
        reply, _, _ = editor.until(editor.call("initialize", {"protocolVersion": 1}))
        assert reply["result"]["protocolVersion"] == 1, "a bad line does not end the server"

        assert editor.close() == 0
    finally:
        if editor.proc.poll() is None:
            editor.proc.kill()
        editor.log.seek(0)
        sys.stderr.write(editor.log.read())


def main():
    server, url = start_jev()
    try:
        basics(url)
        acceptance(url)
    finally:
        server.shutdown()
    print("test_acp.py ok")


if __name__ == "__main__":
    main()
