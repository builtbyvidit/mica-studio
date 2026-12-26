"""Smoke-test the release in a new data directory. Requires Python 3.9+ and FFmpeg."""

import json
import os
import subprocess as sp
import tempfile
import time
from pathlib import Path

exe = Path(os.environ.get("MICA_BIN", "target/release/mica.exe"))


def call(proc, tool, **params):
    req = {
        "method": "tools/call",
        "jsonrpc": "2.0",
        "id": 11,
        "params": {"name": tool, "arguments": params},
    }
    proc.stdin.write(json.dumps(req) + "\n")
    proc.stdin.flush()
    r = json.loads(proc.stdout.readline())["result"]
    if r.get("isError"):
        raise RuntimeError(str(r))
    c = r["content"][0]
    print("OK", tool)
    if c["type"] == "image":
        assert len(c["data"]) > 500
        return None
    return json.loads(c["text"])


def cli(*args):
    return json.loads(sp.check_output([exe, *args], stderr=sp.PIPE))


def test_mcp(project):
    with sp.Popen(
        [exe, "mcp", project], stdin=sp.PIPE, stdout=sp.PIPE, text=True, encoding="utf8"
    ) as client:
        client.stdin.write(
            json.dumps(
                {
                    "jsonrpc": "2.0",
                    "id": 1,
                    "method": "initialize",
                    "params": {
                        "protocolVersion": "2025-03-26",
                        "capabilities": {},
                        "clientInfo": {"name": "mica-check", "version": "1.0"},
                    },
                }
            )
            + "\n"
        )
        client.stdin.flush()
        assert (
            json.loads(client.stdout.readline())["result"]["serverInfo"]["name"]
            == "mica"
        )
        client.stdin.write(
            json.dumps({"jsonrpc": "2.0", "method": "notifications/initialized"}) + "\n"
        )
        client.stdin.write(
            json.dumps({"jsonrpc": "2.0", "method": "tools/list", "id": 2}) + "\n"
        )
        client.stdin.flush()
        assert len(json.loads(client.stdout.readline())["result"]["tools"]) == 19
        calltool = lambda tool, **params: call(client, tool, **params)
        j = calltool("inspect")
        caption = calltool("presets", kind="captions", start=766)
        assert len(caption["items"]) == 2
        scene = calltool("scene", id=768, title="Orbit", t=1)
        assert calltool("validate", ops=scene["ops"])["valid"]
        assert len(scene["ops"]) >= 10
        q = calltool("plan", id="mono", t=1)
        assert calltool("validate", ops=q["ops"])["valid"]
        updated = calltool("apply", rev=q["rev"], ops=q["ops"])
        calltool("preview_frame", t=1, width=400)
        calltool("undo", rev=updated["rev"])
        assert j["project"] == calltool("inspect")["project"]
        assert calltool(
            "subtitles", text="1\n00:00:00,000 --> 00:00:01,000\nHello World\n"
        )["words"]
        assert calltool("presets",kind="select-transitions",start=0)["total"]==16
        assert calltool("presets",kind="symbols",start=970)["total"]==972
        assert len(calltool("scene",id=1536,title="Lunar",t=1)["ops"])>=8
        if project == "--live" and os.getenv("MICA_TEST_SYNTH"):
            assert (
                calltool("music", mood="glass", seconds=2, seed=99)["kind"] == "audio"
            )
            assert calltool("effect", id="whoosh", seed=42)["kind"] == "audio"
        client.stdin.close()
        client.wait(timeout=6)


def run(base):
    test_mcp("--live")
    p = base / "wild-north.mica.json"
    tmp = base / "ops-test.json"
    print("Ops", cli("edit", p, "slow zoom", tmp)["label"])
    test_mcp(tmp)
    cli("preset", tmp, "effects", "688", "shot1", tmp)
    cli("preset", tmp, "effects", "915", "shot1", tmp)
    cli("preset", tmp, "transitions", "1499", "shot2", tmp)
    cli("preset", tmp, "effects", "1541", "shot1", tmp)
    cli("preset", tmp, "transitions", "1546", "shot2", tmp)
    assert len(cli("profiles"))==755
    cli("render",base/"nova.mica.json",base/"title.png","draft","1.5","1.75")
    assert cli("probe",base/"title.png")["width"]==1280
    cli("render",p,base/"excerpt.mp4","draft","0.5","1.0")
    assert abs(cli("probe",base/"excerpt.mp4")["duration"]-0.5)<0.06
    cli("render",p,base/"excerpt.wav","draft","0.5","1.0")
    assert abs(cli("probe",base/"excerpt.wav")["duration"]-0.5)<0.04
    cli("scene", tmp, "880", "Sky", "After dark", "7", tmp)
    examples = Path(__file__).resolve().parents[1] / "examples"
    cli("apply", tmp, examples / "edits.json", tmp)
    assert cli("subtitles", tmp, examples / "titles.srt", tmp, "45")["words"] == 8
    plan = cli("live", "plan", examples / "cinema.json")
    assert plan["ops"]
    print("valid", cli("validate", tmp))
    print("CLI and MCP checks passed")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory(prefix="mica-test-") as folder:
        os.environ["MICA_HOME"] = folder
        base = Path(folder)
        server = sp.Popen([exe, "studio"], stdout=sp.DEVNULL)
        try:
            deadline = time.monotonic() + 35
            while not (base / "session.json").exists():
                if server.poll() is not None or time.monotonic() > deadline:
                    raise RuntimeError("Test editor did not start")
                time.sleep(0.1)
            run(base)
        finally:
            if server.poll() is None:
                server.terminate()
            server.wait(timeout=8)
