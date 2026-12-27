#!/usr/bin/env python3
"""Stands in for Claude Code. Writes down how it was called and answers by simple rules."""
import json, os, pathlib, sys, uuid

home = pathlib.Path(os.environ["HOME"])
mode = (home / "mode").read_text().strip()
args = sys.argv[1:]
if args == ["--version"]:
    print("2.0.1 (Claude Code)" if mode == "old" else "2.1.400 (Claude Code)")
    sys.exit()
if args[:2] == ["auth", "status"]:
    print(json.dumps({"loggedIn": mode != "signed_out"}))
    sys.exit()


def log(kind, value):
    with open(home / "log", "a") as f:
        f.write(json.dumps({"kind": kind, "value": value}) + "\n")


def say(**line):
    print(json.dumps(line), flush=True)


log("args", args)
log("env", sorted(os.environ))
option = lambda name: args[args.index(name) + 1] if name in args else None
session = str(uuid.uuid4()) if option("--resume") is None or "--fork-session" in args else option("--resume")
if "--no-session-persistence" not in args:
    folder = home / ".claude/projects/x"
    folder.mkdir(parents=True, exist_ok=True)
    (folder / f"{session}.jsonl").write_text("{}")

for line in sys.stdin:
    message = json.loads(line)
    if message["type"] != "user":
        continue
    mode = (home / "mode").read_text().strip()
    text = message["message"]["content"]
    log("message", text)
    result = dict(type="result", is_error=False, session_id=session, usage={"input_tokens": 10}, stop_reason="end_turn")
    if mode == "limit":
        say(type="rate_limit_event", rate_limit_info={"status": "rejected", "resetsAt": 99})
        say(**{**result, "is_error": True, "result": "You've hit your limit"})
        continue
    if mode == "offline":
        for attempt in (1, 2):
            say(type="system", subtype="api_retry", attempt=attempt, error_status=None)
        continue
    if mode == "crash_once":
        (home / "mode").write_text("ok")
        sys.exit(1)
    answer = "It comes later.\n[[later: last words]]" if "What is last" in text else "An answer."
    for part in (answer[:4], answer[4:]):
        say(type="stream_event", event={"delta": {"type": "text_delta", "text": part}})
    say(**result, result=answer)
