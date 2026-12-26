"""Run isolated interaction tests on Windows with Python Playwright and Edge."""

import json
import os
import subprocess
import tempfile
import time
from pathlib import Path

from playwright.sync_api import sync_playwright

with tempfile.TemporaryDirectory(prefix="mica-release-check-") as test:
    os.environ["MICA_HOME"] = test
    exe = Path(os.environ.get("MICA_BIN", "target/release/mica.exe"))
    os.environ.pop("MICA_PORT", None)
    os.environ.pop("MICA_DEV_UI", None)
    pw = sync_playwright().start()
    browser = pw.chromium.launch(
        channel="msedge", headless=True, args=["--disable-gpu", "--no-first-run"]
    )
    page = browser.new_page(viewport={"width": 1440, "height": 900})
    page.set_default_timeout(35000)
    process = subprocess.Popen([exe, "studio"], stdout=subprocess.DEVNULL)
    try:
        for _ in range(300):
            try:
                session = json.loads(Path(test, "session.json").read_text())
                break
            except (PermissionError, FileNotFoundError):
                if process.poll() is not None:
                    raise RuntimeError("Test studio quit during startup")
                time.sleep(0.1)
        else:
            raise TimeoutError("Temporary editor did not start")
        target = f"http://127.0.0.1:{session['port']}/"
        page.goto(target)
        page.locator('.clip[data-id="shot1"]').wait_for()
        page.wait_for_timeout(500)

        def changed(rev):
            page.wait_for_function("r => state.rev>r", arg=rev)

        def rev():
            return page.evaluate("state.rev")

        def xy(id):
            return page.locator('.clip[data-id="' + id + '"]').bounding_box()

        def drag(x, y, dx, dy=0):
            page.mouse.move(x, y)
            page.mouse.down()
            page.mouse.move(x + dx, y + dy, steps=7)
            page.mouse.up()

        def undo():
            prev = rev()
            page.keyboard.press("Control+z")
            changed(prev)

        p = xy("shot1")
        x = p["x"] + p["width"] / 2
        y = p["y"] + p["height"] / 2
        page.mouse.click(x, y)
        page.locator('.clip[data-id="shot2"]').click(modifiers=["Shift"])
        assert page.evaluate("selection.length") == 2
        r = rev()
        drag(x, y, 16)
        changed(r)
        assert page.evaluate(
            "byId('shot1').start>0 && Math.abs(byId('shot2').start-byId('shot1').start-byId('shot1').duration)<0.0001"
        )
        print("Group move passed")
        undo()
        p = xy("shot1")
        r = rev()
        page.keyboard.down("Shift")
        drag(p["x"] + p["width"] - 3, y, -22)
        page.keyboard.up("Shift")
        changed(r)
        print("ripple", page.evaluate("[byId('shot1').duration,byId('shot2').start]"))
        assert page.evaluate(
            "Math.abs(byId('shot1').start+byId('shot1').duration-byId('shot2').start)<0.001"
        )
        undo()
        r = rev()
        d = page.locator('.clip[data-id="shot1"] .keydot').first.bounding_box()
        drag(d["x"] + 3, d["y"] + 3, 38)
        changed(r)
        print("retime", page.evaluate("JSON.stringify(byId('shot1').keys)")[:164])
        undo()
        movie = Path(test) / "Orbital.mp4"
        subprocess.run(
            [
                "ffmpeg",
                "-loglevel",
                "error",
                "-f",
                "lavfi",
                "-i",
                "testsrc2=size=320x180:rate=24",
                "-f",
                "lavfi",
                "-i",
                "sine=frequency=440",
                "-t",
                "2",
                "-c:v",
                "libx264",
                "-c:a",
                "aac",
                str(movie),
            ],
            check=True,
            timeout=40,
        )
        page.locator("#import").set_input_files(str(movie))
        page.wait_for_function(
            '()=>media.some(m=>m.src.includes("Orbital"))', timeout=18000
        )
        page.evaluate(
            'async()=>{await addMedia(media.find(m=>m.src.includes("Orbital")),0,null,true)}'
        )
        targetId = page.evaluate("current().id")
        print("Video on timeline", targetId)
        page.locator('.clip[data-id="' + targetId + '"]').click(button="right")
        r = rev()
        page.locator("#detach").click()
        changed(r)
        assert page.evaluate("current().type==='audio'") and page.evaluate(
            "id=>byId(id).volume===0", targetId
        )
        print("Audio detach passed")
        page.evaluate("async()=>{await mutate('open',{file:'nova.mica.json'}); seek(1); choose(['nova-title']); panel('Overlays')}")
        page.locator("#handles").click()
        assert page.locator(".frameHandle").count()==5
        d=page.locator(".frameHandle").nth(2).bounding_box()
        r=rev()
        drag(d["x"]+4,d["y"]+4,-48,-20)
        changed(r)
        assert page.evaluate("current().scale<1")
        undo()
        page.locator("#handles").click()
        page.locator("#symbols").click()
        page.locator("[data-design='0']").wait_for()
        assert "972" in page.locator("#hitCount").inner_text()
        page.locator("#myPresets").click()
        page.locator("#saveCustom").click()
        page.locator("#own0").wait_for()
        page.locator("#close").click()
        page.locator("#tabTemplates").click()
        page.locator("#fullScene").click()
        r=rev()
        page.locator("[data-design='1536']").click()
        changed(r)
        assert page.evaluate("p.tracks.length===14")
        undo()
        page.evaluate("async()=>{await mutate('open',{file:'wild-north.mica.json'});seek(1);choose(['shot0'])}")
        r=rev()
        page.locator("#quickMask").click()
        page.locator('[data-mask="heart"]').click()
        changed(r)
        assert page.evaluate("current().mask==='heart'")
        undo()
        r=rev()
        page.evaluate("roll(1)")
        changed(r)
        assert page.evaluate("Math.abs(byId('shot1').start-byId('shot0').duration)<0.001")
        undo()
        page.evaluate("seek(1);shuttle(-1)")
        page.wait_for_timeout(240)
        page.evaluate("pause()")
        assert page.evaluate("time<1")
        print("Handles, library, editable scenes, mask, roll and shuttle passed")
        page.goto("about:blank")
    finally:
        process.terminate()
        process.wait(timeout=5)
        browser.close()
        pw.stop()
