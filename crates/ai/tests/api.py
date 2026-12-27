#!/usr/bin/env python3
"""Stands in for the Claude API. Writes down each request and answers by simple rules.

Usage: api.py <folder> [port]. The file `mode` in the folder says what goes wrong. To try the
app without a real key, start it with CHO_API_URL=http://127.0.0.1:<port> and save "good-key".
"""
import json, pathlib, re, sys, time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

home = pathlib.Path(sys.argv[1])
ERRORS = {
    "billing": (402, "billing_error"), "limit": (429, "rate_limit_error"),
    "busy_once": (529, "overloaded_error"), "refused_once": (400, "invalid_request_error"),
}


def fill(schema, name, sentence):
    """An answer that fits the schema, with quotes that are in the text."""
    kind = schema["type"]
    if kind == "object":
        return {k: fill(v, k, sentence) for k, v in schema["properties"].items()}
    if kind == "array":
        items = [fill(schema["items"], name, sentence) for _ in range(4)]
        if name == "options":
            items[0]["correct"] = True
        return items
    if "enum" in schema:
        return schema["enum"][0]
    if "quote" in name:
        return sentence
    return {"boolean": False, "integer": 5}.get(kind, f"A stand-in {name}")


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def log(self, kind, value):
        with open(home / "log", "a") as f:
            f.write(json.dumps({"kind": kind, "value": value}) + "\n")

    def mode(self):
        path = home / "mode"
        mode = path.read_text().strip() if path.exists() else "ok"
        if mode.endswith("_once"):
            path.write_text("ok")
        return mode

    def reply(self, status, value, **headers):
        body = json.dumps(value).encode()
        self.send_response(status)
        for name, text in {"content-type": "application/json", "content-length": len(body), **headers}.items():
            self.send_header(name.replace("_", "-"), str(text))
        self.end_headers()
        self.wfile.write(body)

    def fail(self, status, kind):
        self.reply(status, {"type": "error", "error": {"type": kind, "message": "No."}}, retry_after=0)

    def welcome(self):
        if self.headers["x-api-key"] != "good-key" or not self.headers["anthropic-version"]:
            self.fail(401, "authentication_error")
            return False
        return True

    def do_GET(self):
        if self.welcome():
            self.reply(200, {"type": "model", "id": self.path.rsplit("/", 1)[-1]})

    def do_POST(self):
        body = json.loads(self.rfile.read(int(self.headers["content-length"])))
        if not self.welcome():
            return
        self.log("request", body)
        mode = self.mode()
        if mode in ERRORS:
            return self.fail(*ERRORS[mode])
        self.send_response(200)
        self.send_header("content-type", "text/event-stream")
        self.end_headers()

        question = body["messages"][-1]["content"]
        schema = body["output_config"].get("format", {}).get("schema")
        chapter = re.search(r"<chapter[^>]*>\s*(.+?[.!?])\s", question, re.S)
        if schema:
            answer = json.dumps(fill(schema, "", chapter[1] if chapter else ""))
        else:
            answer = "It comes later.\n[[later: last words]]" if "What is last" in question else "An answer."
        reason = {"schema_once": "schema_enforcement_failed", "refusal": "refusal"}.get(mode, "end_turn")
        if mode == "schema_once":
            answer = answer[:9]

        self.event("message_start", message={"usage": {"input_tokens": 10, "output_tokens": 1}})
        self.event("content_block_start", index=0, content_block={"type": "thinking", "thinking": "", "signature": ""})
        self.event("content_block_delta", index=0, delta={"type": "signature_delta", "signature": "signed"})
        self.event("content_block_stop", index=0)
        self.event("content_block_start", index=1, content_block={"type": "text", "text": ""})
        self.event("content_block_delta", index=1, delta={"type": "text_delta", "text": answer[:4]})
        if mode == "stream_error":
            return self.event("error", error={"type": "overloaded_error", "message": "No."})
        if mode == "cut_off":
            return
        while mode == "slow":
            time.sleep(0.05)
            self.event("ping")
        self.event("content_block_delta", index=1, delta={"type": "text_delta", "text": answer[4:]})
        self.event("content_block_stop", index=1)
        self.event("message_delta", delta={"stop_reason": reason}, usage={"output_tokens": 7})
        self.event("message_stop")

    def event(self, kind, **data):
        try:
            self.wfile.write(f"event: {kind}\ndata: {json.dumps({'type': kind, **data})}\n\n".encode())
            self.wfile.flush()
        except OSError:
            self.log("hung_up", True)
            sys.exit()


server = ThreadingHTTPServer(("127.0.0.1", int(sys.argv[2]) if len(sys.argv) > 2 else 0), Handler)
print(server.server_port, flush=True)
server.serve_forever()
