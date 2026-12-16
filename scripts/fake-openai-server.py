#!/usr/bin/env python3
"""A stand-in OpenAI-compatible endpoint (chat completions, streamed or not)
that answers without a model: a made-up meeting summary as JSON when the
request asks for a JSON schema, else a fixed title. Each request goes to
the log file. For testing a real CLI end to end without an account, e.g.
GitHub Copilot CLI through its own-provider variables:

    python3 -I scripts/fake-openai-server.py 18734 /tmp/requests.log &
    COPILOT_PROVIDER_BASE_URL=http://127.0.0.1:18734/v1 \
    COPILOT_PROVIDER_API_KEY=x COPILOT_MODEL=fake-model \
    COPILOT_REAL_BIN=$(command -v copilot) \
    cargo test -p meeting-core --test cli_fake -- --ignored real_copilot

Usage: fake-openai-server.py PORT LOGFILE
"""

import json
import sys
import time
from http.server import BaseHTTPRequestHandler, HTTPServer

PORT, LOG = int(sys.argv[1]), sys.argv[2]
SUMMARY = {
    "title": "Fake meeting about the test",
    "tldr": "The team tested the fake server and keeps it.",
    "summary": [{"text": "The team tested the fake server.", "cites": [1]}],
    "decisions": [{"text": "Keep the fake server for tests.", "cites": [1]}],
    "action_items": [{"owner": None, "text": "Write more tests.", "cites": [1]}],
}


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def _json(self, obj):
        body = json.dumps(obj).encode()
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self):
        with open(LOG, "a") as f:
            f.write(json.dumps({"GET": self.path}) + "\n")
        self._json({"object": "list", "data": [{"id": "fake-model", "object": "model"}]})

    def do_POST(self):
        n = int(self.headers.get("Content-Length", "0"))
        req = json.loads(self.rfile.read(n) or b"{}")
        with open(LOG, "a") as f:
            f.write(json.dumps({"POST": self.path, "body": req}) + "\n")
        text = json.dumps(req.get("messages", req.get("input", "")))
        answer = json.dumps(SUMMARY) if "JSON schema" in text else "Fake meeting about the test"
        now = int(time.time())
        usage = {"prompt_tokens": 10, "completion_tokens": 5, "total_tokens": 15}
        if not req.get("stream"):
            self._json({"id": "c1", "object": "chat.completion", "created": now, "model": "fake-model",
                        "choices": [{"index": 0, "message": {"role": "assistant", "content": answer},
                                     "finish_reason": "stop"}], "usage": usage})
            return
        self.send_response(200)
        self.send_header("Content-Type", "text/event-stream")
        self.end_headers()
        for delta, finish in (({"role": "assistant", "content": answer}, None), ({}, "stop")):
            chunk = {"id": "c1", "object": "chat.completion.chunk", "created": now, "model": "fake-model",
                     "choices": [{"index": 0, "delta": delta, "finish_reason": finish}]}
            if finish:
                chunk["usage"] = usage
            self.wfile.write(b"data: " + json.dumps(chunk).encode() + b"\n\n")
            self.wfile.flush()
        self.wfile.write(b"data: [DONE]\n\n")
        self.wfile.flush()


HTTPServer(("127.0.0.1", PORT), Handler).serve_forever()
