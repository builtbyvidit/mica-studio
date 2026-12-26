"use strict";
const $ = (id) => document.getElementById(id),
  all = (s, el = document) => [...el.querySelectorAll(s)];
const esc = (v) =>
  String(v ?? "").replace(
    /[&<>"']/g,
    (c) => ({ "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;" })[c],
  );
function icon(n) {
  return (
    '<svg aria-hidden="true" class="ico" viewBox="0 0 24 24">' + (icons[n] || icons.Circle) + "</svg>"
  );
}
const btn = (id, i, title, text = "", cl = "") =>
  '<button id="' +
  id +
  '" title="' +
  esc(title) +
  '" aria-label="' +
  esc(title) +
  '" class="' +
  cl +
  '">' +
  (i ? icon(i) : "") +
  esc(text) +
  "</button>";
const on = (id, fn) => {
  if ($(id)) $(id).onclick = fn;
};
const round = (v, d = 3) => Number(v.toFixed(d)),
  num = (v, lo, hi) => Math.min(hi, Math.max(lo, v)),
  uid = () => crypto.randomUUID().slice(0, 12);
const token = document.querySelector("meta[name=mica-token]").content;
function url(path, values) {
  return path + "?" + new URLSearchParams({ ...values, token });
}
async function api(path, body, raw = false) {
  const h = { "x-mica-token": token };
  const r = await fetch(
    "/api/" + path,
    body === undefined
      ? { headers: h }
      : { method: "POST", headers: h, body: raw ? body : JSON.stringify(body) },
  );
  const v = await r.json();
  if (!r.ok) throw Error(v.error || "Action failed");
  return v;
}
let noticeTimer;
function say(text, ms = 3600) {
  if ($("dialog").open && $("modalError")) {
    $("modalError").textContent = text;
    return;
  }
  $("notice").textContent = text;
  $("notice").hidden = false;
  clearTimeout(noticeTimer);
  noticeTimer = setTimeout(() => ($("notice").hidden = true), ms);
}
window.onunhandledrejection = (e) => {
  say(e.reason.message || String(e.reason), 6500);
  console.error(e.reason);
};
function modal(title, content) {
  $("dialog").innerHTML =
    '<div class="flex"><h1>' +
    esc(title) +
    "</h1>" +
    btn("close", "X", "Close") +
    "</div>" +
    content +
    '<div id="modalError"></div>';
  on("close", closeDialog);
  if (!$("dialog").open) $("dialog").showModal();
}
function closeDialog() {
  $("dialog").close();
  $("dialog").innerHTML = "";
}
$("dialog").onclose = () => {
  if (!$("dialog").open) $("dialog").innerHTML = "";
};
const option = (v, name, selected) =>
  '<option value="' + esc(v) + '"' + (v === selected ? " selected" : "") + ">" + esc(name) + "</option>";
const choices = (values, val) => values.map((v) => option(v, v, val)).join("");
const label = (name, html) => "<label>" + esc(name) + html + "</label>";
const input = (id, val, kind = "text", attrs = "") =>
  '<input id="' + id + '" type="' + kind + '" value="' + esc(val) + '" ' + attrs + ">";
const pair = (a, b) => '<div class="pair">' + a + b + "</div>";
const select = (id, items) => '<select id="' + id + '">' + items + "</select>";
const hint = (s) => '<div class="hint">' + esc(s) + "</div>";
const clean = (s) =>
  s
    .split("/")
    .pop()
    .replace(/-\d{13}-\d+-\d+(?=\.)/, "")
    .replace(/^\d{2} - /, "")
    .replace(/\.[^.]+$/, "");
const clock = (t, detail = true) =>
  [Math.floor(t / 60), Math.floor(t % 60)].map((x) => String(x).padStart(2, "0")).join(":") +
  (detail ? "." + String(Math.floor((t % 1) * 100)).padStart(2, "0") : "");
let state,
  p,
  schema,
  media = [],
  skills = [],
  agents = [],
  music,
  speech,
  providers;
let selection = [],
  time = 1.7,
  playing = false,
  muted = false,
  repeat = false,
  zoom = 1,
  snap = true,
  tab = "Media",
  sidebar = "ai",
  timelineWidth = 1,
  scale = 1,
  step = 2;
let activeFilter = "All",
  query = "",
  looks = {},
  lastFrame = "",
  requesting = false,
  pending = false,
  busy = false;
const clips = () => p.tracks.flatMap((t) => t.clips),
  byId = (id) => clips().find((c) => c.id === id),
  current = () => byId(selection[0]),
  trackOf = (id) => p.tracks.find((t) => t.clips.some((c) => c.id === id));
const title = (c) =>
  c.name ||
  c.lettering ||
  c.text ||
  (c.src ? clean(c.src) : c.type === "captions" ? c.words.map((w) => w.w).join(" ") : c.shape || c.type);
const kindIcon = {
  audio: "Music2",
  video: "Video",
  image: "Image",
  text: "Type",
  captions: "Captions",
  shape: "Shapes",
  chart: "ChartColumn",
  number: "Timer",
};
const tabIcons = {
  Media: "Images",
  Stock: "Globe",
  Audio: "Music2",
  Text: "Type",
  Captions: "Captions",
  Overlays: "Layers",
  Effects: "WandSparkles",
  Transitions: "Blend",
  Color: "Palette",
  Templates: "LayoutGrid",
  Skills: "Sparkles",
};
const cutpoints = () =>
  [...new Set([0, state.length, ...clips().flatMap((c) => [c.start, c.start + c.duration])])].sort(
    (a, b) => a - b,
  );
function initData(v) {
  const changed = state && v.file !== state.file;
  hoverRev++;
  hoverJob = null;
  state = v;
  p = v.project;
  if (changed) {
    selection = [];
    time = 0;
    zoom = 1;
    loopIn = loopOut = clipboard = null;
    $("conversation").innerHTML = "";
    welcome();
  }
  selection = selection.filter(byId);
  if (tab === "Color") grading();
  time = num(time, 0, state.length);
  document.title = (p.name || "Untitled") + " · Mica Studio";
  $("projectName").textContent = p.name || "Untitled";
  $("undo").disabled = !v.canUndo;
  $("redo").disabled = !v.canRedo;
  const gcd = (a, b) => (b ? gcd(b, a % b) : a),
    d = gcd(p.width, p.height);
  $("format").querySelector("span").textContent = p.width / d + ":" + p.height / d;
  $("canvasInfo").textContent = p.width + " × " + p.height;
  $("total").textContent = "/ " + clock(v.length);
  $("saved").innerHTML = icon("CheckCheck") + "Saved";
  trackView();
  inspect();
  resize();
  seek(time);
  if (changed) panel(tab);
}
async function mutate(route, body = {}, rev = state.rev) {
  if (busy) throw Error("Please wait for the current edit.");
  pause();
  busy = true;
  try {
    initData(await api(route, { ...body, rev }));
  } catch (e) {
    initData(await api("project"));
    throw e;
  } finally {
    busy = false;
  }
}
const edit = (ops, rev) => mutate("ops", { ops }, rev);
const set = (id, props) => edit([{ op: "set", id, props }]);
const setProject = (props) => edit([{ op: "setProject", props }]);
function choose(ids, properties = true) {
  selection = ids.filter(byId);
  all(".clip").forEach((el) => el.classList.toggle("selected", selection.includes(el.dataset.id)));
  updateHandles();
  if (properties) show("properties");
  else inspect();
  updateTools();
  if (tab === "Color") grading();
}
function show(which) {
  document.body.classList.remove("collapsed");
  sidebar = which;
  $("assistant").hidden = which !== "ai";
  $("inspector").hidden = which === "ai";
  $("assistTab").classList.toggle("active", which === "ai");
  $("inspectTab").classList.toggle("active", which !== "ai");
  inspect();
}
async function addClip(clip, track, force = false) {
  const ops = [],
    id = uid();
  clip = { start: round(time), duration: 3, ...clip, id };
  let tr = p.tracks.find((t) => t.id === track || t.name === track);
  if (!force && tr?.locked) throw Error("Unlock this track first.");
  if (force || !tr) {
    tr = { id: uid() };
    ops.push({
      op: "addTrack",
      id: tr.id,
      name: track === "titles" ? "Titles" : track === "footage" ? "Footage" : track,
    });
  }
  const item = media.find((m) => m.src === clip.src);
  if (item?.credit)
    ops.push({
      op: "setProject",
      props: { credits: { ...(p.credits || {}), [clip.src]: item.credit } },
    });
  ops.push({ op: "add", track: tr.id, clip });
  await edit(ops);
  seek(clip.start + Math.min(0.8, clip.duration * 0.25));
  choose([id]);
  reveal();
}
function addMedia(m, at, track, overlay = false) {
  const sound = m.kind === "audio";
  const id = track || (overlay ? "Overlay" : sound ? "Music" : "footage");
  const lane = p.tracks.find((t) => t.id === id || t.name === id);
  const start =
    at ??
    (overlay || sound ? time : Math.max(0, ...(lane?.clips || []).map((c) => c.start + c.duration)));
  return addClip(
    {
      type: m.kind,
      src: m.src,
      name: clean(m.src),
      start: round(start),
      duration: round(m.duration || 4),
      ...(overlay && !sound
        ? { w: "38%", h: "38%", x: "73%", y: "29%", radius: 12, enter: { type: "grow" } }
        : {}),
    },
    id,
    overlay,
  );
}
async function importFiles(files) {
  if (!files.length) return;
  let failure = "";
  for (let f of files) {
    say("Importing " + f.name + "…", 60000);
    try {
      let m = await api("media?name=" + encodeURIComponent(f.name), f, true);
      media.unshift(m);
    } catch (e) {
      failure = f.name + " — " + e.message;
      break;
    }
  }
  query = "";
  activeFilter = "All";
  panel("Media");
  $("import").value = "";
  $("notice").hidden = true;
  if (failure) say(failure);
}
function resize() {
  if (!p) return;
  const r = $("workspace").getBoundingClientRect(),
    w = Math.min(r.width, (r.height * p.width) / p.height);
  $("screen").style.width = w + "px";
  $("screen").style.height = (w * p.height) / p.width + "px";
  frame();
}
async function frame() {
  if (!p) return;
  if (requesting) {
    pending = true;
    return;
  }
  const auditionAtStart = hoverRev;
  const w =
    Number($("quality").value) ||
    Math.max(160, Math.min(1120, Math.round($("screen").clientWidth * (playing ? 1 : 1.28))));
  const t = Math.max(0, Math.min(time, state.length - 1 / p.fps));
  const stamp = state.rev + ":" + w + ":" + Math.floor(t * p.fps);
  if (stamp === lastFrame) return;
  requesting = true;
  lastFrame = stamp;
  try {
    const r = await fetch("/api/frame?" + new URLSearchParams({ w, t }), {
      headers: { "x-mica-token": token },
    });
    if (!r.ok) throw Error((await r.json()).error);
    const data = new Uint8ClampedArray(await r.arrayBuffer());
    if (+r.headers.get("x-rev") !== state.rev || (hoverRev !== auditionAtStart && hoverBusy)) return;
    const c = $("preview"),
      width = +r.headers.get("x-width"),
      height = +r.headers.get("x-height");
    if (c.width !== width || c.height !== height) {
      c.width = width;
      c.height = height;
    }
    c.getContext("2d").putImageData(new ImageData(data, width, height), 0, 0);
    scope();
  } catch (e) {
    pause();
    say(e.message);
  } finally {
    requesting = false;
    if (pending) {
      pending = false;
      frame();
    }
  }
}
let epoch = 0,
  raf,
  players = new Map();
function soundSync() {
  const active = new Set();
  const speechActive =
    playing &&
    !muted &&
    p.tracks.some(
      (tr) =>
        !tr.hidden &&
        !tr.muted &&
        tr.clips.some(
          (c) =>
            !c.hidden &&
            !c.duck &&
            c.start <= time &&
            time < c.start + c.duration &&
            ((c.type === "video" && media.some((m) => m.src === c.src && m.hasAudio)) ||
              (c.type === "audio" && tr.name.toLowerCase() === "voice")),
        ),
    );
  if (playing && !muted && shuttleRate > 0)
    for (const tr of p.tracks.filter((t) => !t.muted && !t.hidden))
      for (const c of tr.clips) {
        if (
          c.hidden ||
          !["video", "audio"].includes(c.type) ||
          c.start > time ||
          c.start + c.duration <= time ||
          (c.volume === 0 && !c.keys?.volume)
        )
          continue;
        if (c.type === "video" && !media.find((m) => m.src === c.src)?.hasAudio) continue;
        const d = time - c.start;
        active.add(c.id);
        let a = players.get(c.id);
        if (!a) {
          a = new Audio(url("/media", { src: c.src }));
          players.set(c.id, a);
          a.playbackRate = num((c.speed || 1) * shuttleRate, 0.25, 4);
          a.loop = !!c.loop;
          a.play().catch(() => {});
        }
        const t = ((c.trim || 0) + d * (c.speed || 1)) % (c.loop && a.duration ? a.duration : Infinity);
        if (Math.abs(a.currentTime - t) > 0.18 && a.readyState && t < a.duration) a.currentTime = t;
        a.volume = num(
          valueAt(c, "volume", 1) *
            (c.duck && speechActive ? 0.26 : 1) *
            Math.min(1, c.fadeIn ? d / c.fadeIn : 1, c.fadeOut ? (c.duration - d) / c.fadeOut : 1),
          0,
          1,
        );
      }
  for (const [k, a] of players)
    if (!active.has(k)) {
      a.pause();
      a.removeAttribute("src");
      players.delete(k);
    }
}
function seek(t) {
  hoverRev++;
  hoverJob = null;
  time = num(t, 0, state.length);
  $("position").textContent = clock(time);
  const needle = $("needle");
  if (needle) needle.style.left = $("ticks").offsetLeft + time * scale + "px";
  frame();
  soundSync();
  updateHandles();
  for (const mark of all(".wordMark"))
    mark.classList.toggle("spoken", time >= +mark.dataset.t && time < +mark.dataset.e);
  if (playing) reveal();
}
function reveal() {
  const l = $("scroll"),
    s = time * scale,
    visible = l.clientWidth - $("ticks").offsetLeft;
  if (s - l.scrollLeft > visible - 10 || s < l.scrollLeft)
    l.scrollLeft = Math.max(0, s - visible * 0.24);
}
function pause() {
  playing = false;
  shuttleRate = 1;
  if ($("shuttle")) $("shuttle").hidden = true;
  updateHandles();
  cancelAnimationFrame(raf);
  $("play").innerHTML = icon("Play");
  soundSync();
}
let shuttleRate = 1;
function shuttle(sign) {
  const speed = playing && Math.sign(shuttleRate) === sign ? Math.min(4, Math.abs(shuttleRate) * 2) : 1;
  if (playing) pause();
  return play(speed * sign);
}
function play(rate = 1) {
  if (playing) return pause();
  shuttleRate = typeof rate === "number" ? rate : 1;
  if (!state.length) return say("Add media or a title first.");
  const [inPt, outPt] = getRange();
  if (shuttleRate < 0) {
    if (time <= inPt || time > outPt) time = outPt;
  } else if (time >= outPt || time < inPt) time = inPt;
  if ($("shuttle")) {
    $("shuttle").textContent = (shuttleRate < 0 ? "◀ " : "") + Math.abs(shuttleRate) + "×";
    $("shuttle").hidden = shuttleRate === 1;
  }
  playing = true;
  $("play").innerHTML = icon("Pause");
  epoch = performance.now();
  let origin = time;
  function tick() {
    if (!playing) return;
    let t = origin + ((performance.now() - epoch) * shuttleRate) / 1000;
    if ((t >= outPt && shuttleRate > 0) || (t <= inPt && shuttleRate < 0)) {
      if (!repeat) {
        seek(shuttleRate > 0 ? outPt : inPt);
        pause();
        return;
      }
      epoch = performance.now();
      t = origin = shuttleRate > 0 ? inPt : outPt;
    }
    seek(t);
    raf = requestAnimationFrame(tick);
  }
  tick();
}
const jump = (dir) => {
  pause();
  let list = cutpoints();
  seek(
    dir > 0
      ? (list.find((x) => x > time + 0.02) ?? state.length)
      : (list.reverse().find((x) => x < time - 0.02) ?? 0),
  );
  reveal();
};
function commands() {
  const actions = [
    ["Import media", "Upload", () => $("import").click()],
    ["Export video", "FileVideo", exportMenu],
    ["Open or create project", "FolderOpen", projects],
    ["New timeline marker", "Bookmark", () => editMarker()],
    ["New track", "Plus", () => $("newTrack").click()],
    ["Import subtitles (SRT / VTT)", "Captions", () => $("subs").click()],
    [
      "Import Wavefront OBJ",
      "Component",
      () => {
        panel("Overlays");
        $("objFile").click();
      },
    ],
    ["Split at playhead", "Scissors", split],
    ["Blade tool", "Slice", () => $("blade").click()],
    ["Ripple delete", "Trash2", () => removeClips(true)],
    ["Paste at playhead", "Clipboard", pasteSelection],
    ["Fit timeline", "ScanLine", () => setZoom(1)],
    ["Compact tracks", "List", () => $("compact").click()],
    ["Clear playback range", "Timer", () => rangePoint("clear")],
    ["Keyboard shortcuts", "Keyboard", shortcuts],
    ...Object.entries(tabIcons).map(([key, ic]) => ["Open " + key, ic, () => panel(key)]),
    ...markers().map((m) => [
      "Marker · " + m.label,
      "Bookmark",
      () => {
        pause();
        seek(m.t);
        reveal();
      },
    ]),
    ...clips().map((c) => [
      "Clip · " + title(c),
      kindIcon[c.type],
      () => {
        pause();
        seek(c.start);
        choose([c.id]);
        reveal();
      },
    ]),
  ];
  modal(
    "Find commands and clips",
    '<div class="field">' +
      icon("Search") +
      input("commandQuery", "", "search", 'placeholder="Search or jump to a clip"') +
      '</div><div id="commandList"></div>',
  );
  const box = $("commandQuery"),
    list = $("commandList");
  let pos = 0,
    filtered = [];
  function refresh() {
    filtered = actions
      .filter((a) => a[0].toLowerCase().includes(box.value.toLowerCase().trim()))
      .slice(0, 64);
    list.innerHTML = filtered.length
      ? filtered
          .map(([name, ic], i) => btn("cmd" + i, ic, name, name, i === pos ? "current" : ""))
          .join("")
      : hint("No matching commands");
    filtered.forEach((row, i) =>
      on("cmd" + i, () => {
        closeDialog();
        return row[2]();
      }),
    );
    list.querySelector(".current")?.scrollIntoView({ block: "nearest" });
  }
  box.oninput = () => {
    pos = 0;
    refresh();
  };
  box.onkeydown = (e) => {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      closeDialog();
      return;
    }
    if (e.key === "Enter") $("cmd" + pos)?.click();
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      pos = num(pos + (e.key === "ArrowDown" ? 1 : -1), 0, Math.max(0, filtered.length - 1));
      refresh();
    }
  };
  refresh();
  box.focus();
}
function setup() {
  all("[data-icon]").forEach((el) => {
    el.innerHTML = icon(el.dataset.icon);
    if (el.title) el.setAttribute("aria-label", el.title);
  });
  if (innerWidth <= 1050) document.body.classList.add("collapsed");
  $("rail").innerHTML = Object.entries(tabIcons)
    .map(([id, n]) => btn("tab" + id, n, id, id))
    .join("");
  Object.keys(tabIcons).forEach((k) => on("tab" + k, () => panel(k)));
  on("undo", () => mutate("undo"));
  on("redo", () => mutate("redo"));
  on("play", play);
  on("prev", () => jump(-1));
  on("next", () => jump(1));
  on("sound", () => {
    muted = !muted;
    $("sound").innerHTML = icon(muted ? "VolumeX" : "Volume2");
    soundSync();
  });
  on("repeat", () => {
    repeat = !repeat;
    $("repeat").classList.toggle("on", repeat);
  });
  $("guide").insertAdjacentHTML("beforebegin", btn("handles", "Maximize2", "Transform handles (H)"));
  $("position").insertAdjacentHTML("beforebegin", '<span id="shuttle" hidden></span>');
  on("handles", toggleHandles);
  on("guide", () => {
    $("guides").hidden = !$("guides").hidden;
    $("guide").classList.toggle("on", !$("guides").hidden);
  });
  on("full", () =>
    document.fullscreenElement ? document.exitFullscreen() : $("stage").requestFullscreen(),
  );
  on("showSide", () => document.body.classList.toggle("collapsed"));
  on("inspectTab", () => show("properties"));
  on("assistTab", () => show("ai"));
  on("keys", shortcuts);
  on("findAction", commands);
  on("motionView", () => {
    panel("Overlays");
    show("properties");
  });
  on("editView", () => {
    panel("Media");
    document.body.classList.remove("wideBin");
  });
  on("gradeView", () => panel("Color"));
  on("format", () => settings(false));
  on("projects", projects);
  on("export", exportMenu);
  $("quality").onchange = frame;
  $("import").onchange = (e) => importFiles([...e.target.files]);
  $("subs").onchange = async (e) => {
    const f = e.target.files[0];
    if (f) {
      e.target.value = "";
      await captionClip((await api("subtitles/import", { text: await f.text() })).words, 0);
    }
  };
  $("projectFile").onchange = async (e) => {
    const f = e.target.files[0];
    if (f) {
      e.target.value = "";
      await mutate("new", { project: JSON.parse(await f.text()) });
      closeDialog();
    }
  };
  document.ondragover = (e) => {
    e.preventDefault();
    if (e.dataTransfer.types.includes("Files")) $("drop").hidden = false;
  };
  document.ondragleave = (e) => {
    if (!e.relatedTarget) $("drop").hidden = true;
  };
  document.ondrop = (e) => {
    e.preventDefault();
    $("drop").hidden = true;
    if (e.dataTransfer.files.length) importFiles([...e.dataTransfer.files]);
  };
  document.onkeydown = keyboard;
  $("preview").onpointerdown = canvasPress;
  $("trackGrip").onpointerdown = (e) => {
    e.preventDefault();
  };
  $("prompt").onkeydown = (e) => {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      chat();
    }
  };
  on("send", () => chat());
  new ResizeObserver(() => {
    resize();
    trackView();
  }).observe($("workspace"));
}
async function init() {
  const [s, j, m, k, a] = await Promise.all(
    ["schema", "project", "media", "skills", "agents"].map((x) => api(x)),
  );
  schema = s;
  media = m;
  skills = k;
  agents = a;
  favorites = new Set(await api("favorites"));
  setup();
  welcome();
  initData(j);
  const nova = state.file === "nova.mica.json" && !!byId("nova-title");
  const showcase = nova || (state.file === "orbital.mica.json" && !!byId("art0-3"));
  if (p.tracks.length > 4) {
    $("lanes").classList.add("dense");
    compact = true;
    updateTools();
  }
  panel(showcase ? "Overlays" : "Media");
  if (showcase && innerWidth > 1050) choose([nova ? "nova-title" : "art0-3"]);
  api("fonts").then((list) => {
    schema.fonts = [...new Set([...schema.fonts, ...list])];
    if (!document.activeElement.closest("#inspector")) inspect();
  });
  $("timeline").addEventListener("pointerdown", (ev) => {
    if (ev.target.id !== "trackGrip") return;
    const h = $("timeline").offsetHeight;
    moveUntilUp(
      (e) => {
        document.body.style.setProperty(
          "--timeline",
          num(h + ev.clientY - e.clientY, 160, Math.max(220, innerHeight - 340)) + "px",
        );
      },
      () => {},
    );
  });
  $("scroll").addEventListener(
    "wheel",
    (e) => {
      if (e.ctrlKey) {
        e.preventDefault();
        setZoom(zoom * (e.deltaY < 0 ? 1.1 : 0.91));
      }
    },
    { passive: false },
  );

  setInterval(async () => {
    if (!busy && !document.hidden) {
      try {
        let rev = await api("rev");
        if (rev !== state.rev && !busy) {
          pause();
          initData(await api("project"));
          media = await api("media");
          panel(tab);
          say("Timeline updated by another editor.");
        }
      } catch {}
    }
  }, 2400);
}

// Timeline. The playhead is in seconds. Dragging commits a single undo record on release.
const waves = new Map();
let blade = false,
  compact = false,
  loopIn = null,
  loopOut = null,
  clipboard = null;
const frameAt = (t) => Math.round(t * p.fps) / p.fps;
function markers() {
  return p.markers || [];
}
function editMarker(i = -1) {
  pause();
  const entry = markers()[i],
    rev = state.rev;
  if (entry) seek(entry.t);
  modal(
    entry ? "Edit marker" : "Add marker",
    '<div class="stack">' +
      label(
        "Label",
        input("markLabel", entry?.label || "Marker " + (markers().length + 1), "text", 'maxlength="60"'),
      ) +
      label(
        "Position in seconds",
        input("markTime", round(entry?.t ?? time), "number", 'min="0" step="any"'),
      ) +
      (entry ? btn("deleteMark", "Trash2", "Delete marker", "Delete marker", "line") : "") +
      btn("confirmMark", "Bookmark", "Save marker", "Save marker", "primary") +
      "</div>",
  );
  const commit = async (remove) => {
    const marks = markers().slice();
    if (entry) marks.splice(i, 1);
    if (!remove) {
      const t = +$("markTime").value;
      if (!Number.isFinite(t) || t < 0 || t > state.length)
        throw Error("Place the marker within the timeline.");
      marks.push({ t, label: $("markLabel").value.trim() || "Marker" });
    }
    await edit([{ op: "setProject", props: { markers: marks } }], rev);
    closeDialog();
  };
  on("deleteMark", () => commit(true));
  on("confirmMark", () => commit(false));
  $("markLabel").select();
  $("markLabel").onkeydown = (e) => {
    if (e.key === "Enter") commit(false);
  };
}
function rangePoint(where) {
  pause();
  if (where === "in") {
    loopIn = time;
    if (loopOut <= time) loopOut = null;
  } else if (where === "out") {
    loopOut = time;
    if (loopIn >= time) loopIn = null;
  } else {
    loopIn = loopOut = null;
  }
  trackView();
}
function getRange() {
  const a = num(loopIn ?? 0, 0, state.length),
    b = num(loopOut ?? state.length, 0, state.length);
  return b - a < 1 / p.fps ? [0, state.length] : [a, b];
}
function copySelection() {
  if (!selection.length) return say("Select clips to copy.");
  clipboard = selection.map((id) => ({ track: trackOf(id).id, c: structuredClone(byId(id)) }));
  say(clipboard.length + " copied. Place the playhead and press Ctrl+V.");
}
async function pasteSelection() {
  if (!clipboard) return say("Copy a clip first.");
  const first = Math.min(...clipboard.map((v) => v.c.start));
  const ops = clipboard.map(({ track, c }) => ({
    op: "add",
    track,
    clip: { ...c, id: uid(), start: round(time + c.start - first, 6) },
  }));
  await edit(ops);
  choose(
    ops.map((v) => v.clip.id),
    false,
  );
  reveal();
}
function nudge(direction, units = 1) {
  if (!selection.length) return;
  const delta = Math.max(-Math.min(...selection.map((k) => byId(k).start)), (direction * units) / p.fps);
  return edit(
    selection.map((id) => ({ op: "move", id, start: round(Math.max(0, byId(id).start + delta), 6) })),
  );
}
function arrangeTrack(id, delta) {
  const index = p.tracks.findIndex((t) => t.id === id) + delta;
  if (index < 0 || index >= p.tracks.length) return;
  return edit([{ op: "moveTrack", id, index }]);
}
function clipMenu(e, c) {
  e.preventDefault();
  e.stopPropagation();
  pause();
  if (!selection.includes(c.id)) choose([c.id], false);
  const tr = trackOf(c.id);
  modal(
    "Clip actions",
    '<div class="stack">' +
      pair(
        btn("doSplit", "Scissors", "Split", "Split", "line"),
        btn("doCopy", "Copy", "Copy", "Copy", "line"),
      ) +
      pair(
        btn("doDuplicate", "CopyPlus", "Duplicate", "Duplicate", "line"),
        btn("doPaste", "Clipboard", "Paste", "Paste", "line"),
      ) +
      pair(
        btn("trimIn", "AlignLeft", "Trim to playhead", "Trim start", "line"),
        btn("trimOut", "AlignRight", "Trim to playhead", "Trim end", "line"),
      ) +
      pair(
        btn("muteItem", "EyeOff", "Hide or show", c.hidden ? "Show clip" : "Hide clip", "line"),
        btn("doRipple", "Trash2", "Ripple delete", "Ripple delete", "line"),
      ) +
      (c.type === "video" ? btn("detach", "AudioLines", "Detach audio", "Detach audio", "line") : "") +
      btn("copyLook", "Copy", "Copy visual settings", "Copy style", "line") +
      btn("applyLook", "Clipboard", "Paste copied settings", "Paste style", "line") +
      btn("clipProperties", "SlidersHorizontal", "Inspect", "Properties", "primary") +
      "</div>",
  );
  const run = (id, action) =>
    on(id, () => {
      closeDialog();
      return action();
    });
  run("copyLook", () => copyStyle(c));
  run("applyLook", pasteStyle);
  run("doSplit", split);
  run("doCopy", copySelection);
  run("doDuplicate", duplicate);
  run("doPaste", pasteSelection);
  run("clipProperties", () => show("properties"));
  run("doRipple", () => removeClips(true));
  run("muteItem", () => set(c.id, { hidden: !c.hidden }));
  const trim = (left) => {
    if (time <= c.start || time >= c.start + c.duration)
      return say("Place the playhead within the selected clip.");
    return edit([
      { op: "trim", id: c.id, start: left ? time : c.start, end: left ? c.start + c.duration : time },
    ]);
  };
  run("trimIn", () => trim(true));
  run("trimOut", () => trim(false));
  run("detach", async () => {
    const track = uid(),
      id = uid(),
      audio = { id, type: "audio", name: title(c) + " · Audio" };
    for (const key of [
      "src",
      "start",
      "duration",
      "trim",
      "speed",
      "volume",
      "fadeIn",
      "fadeOut",
      "loop",
      "duck",
    ])
      if (c[key] != null) audio[key] = c[key];
    const keys = { ...c.keys };
    if (keys.volume) {
      audio.keys = { volume: keys.volume };
      delete keys.volume;
    }
    await edit([
      { op: "addTrack", id: track, index: p.tracks.indexOf(tr), name: "Detached audio" },
      { op: "add", track, clip: audio },
      { op: "set", id: c.id, props: { volume: 0, keys } },
    ]);
    choose([id]);
  });
}
function keyDots(c) {
  const times = new Set(Object.values(c.keys || {}).flatMap((a) => a.map((k) => k.t)));
  return [...times]
    .filter((t) => t >= 0 && t <= c.duration)
    .map(
      (t) =>
        '<b class="keydot" title="Keyframe · ' +
        clock(t) +
        '" data-kt="' +
        t +
        '" style="left:' +
        num((t / c.duration) * 100, 6, 94) +
        '%"></b>',
    )
    .join("");
}
function bindTimeline() {
  const [start, end] = getRange();
  if (loopIn != null || loopOut != null)
    $("ticks").insertAdjacentHTML(
      "beforeend",
      '<div class="rangeBand" style="left:' +
        start * scale +
        "px;width:" +
        (end - start) * scale +
        'px"></div>',
    );
  markers().forEach((m, i) => {
    const el = document.createElement("button");
    el.className = "marker";
    el.title = m.label + " · " + clock(m.t) + " · Double-click to edit";
    el.setAttribute("aria-label", el.title);
    el.style.left = m.t * scale + "px";
    el.onpointerdown = (e) => e.stopPropagation();
    el.onclick = () => {
      pause();
      seek(m.t);
    };
    el.ondblclick = () => editMarker(i);
    el.oncontextmenu = (e) => {
      e.preventDefault();
      editMarker(i);
    };
    $("ticks").append(el);
  });
  all(".keydot").forEach(
    (dot) =>
      (dot.onpointerdown = (e) => {
        e.stopPropagation();
        pause();
        const c = byId(dot.closest(".clip").dataset.id),
          t = +dot.dataset.kt;
        if (trackOf(c.id).locked) return;
        choose([c.id]);
        seek(c.start + t);
        let value = t;
        moveUntilUp(
          (ev) => {
            value = num(frameAt(t + (ev.clientX - e.clientX) / scale), 0, c.duration);
            dot.style.left = (100 * value) / c.duration + "%";
            seek(c.start + value);
          },
          (ev) => {
            if (ev.type === "pointercancel" || t === value) return trackView();
            const keys = structuredClone(c.keys);
            for (const [k, arr] of Object.entries(keys)) {
              if (!arr.some((x) => x.t === t)) continue;
              keys[k] = arr
                .filter((x) => x.t === t || Math.abs(x.t - value) > 0.00001)
                .map((x) => (x.t === t ? { ...x, t: value } : x))
                .sort((a, b) => a.t - b.t);
            }
            return set(c.id, { keys });
          },
        );
      }),
  );
}
function toolsExtra() {
  $("pointer").classList.toggle("on", !blade);
  $("pointer").insertAdjacentHTML(
    "afterend",
    btn("blade", "Slice", "Blade tool (B)", "", blade ? "on" : ""),
  );
  $("newTrack").insertAdjacentHTML(
    "afterend",
    "<i></i>" +
      btn("newMark", "Bookmark", "Add marker (M)") +
      btn("trackEdit", "SlidersHorizontal", "Trim, roll, close gaps and select forward") +
      btn("setIn", null, "Range in (I)", "[", loopIn == null ? "bracket" : "bracket on") +
      btn("setOut", null, "Range out (O)", "]", loopOut == null ? "bracket" : "bracket on") +
      (loopIn != null || loopOut != null
        ? btn(
            "clearRange",
            "X",
            "Clear preview range (Alt+X)",
            clock(getRange()[1] - getRange()[0]),
            "timeRange",
          )
        : "") +
      '<span class="timelineStats">' +
      (selection.length
        ? selection.length +
          " selected · " +
          round(
            selection.reduce((s, id) => s + byId(id).duration, 0),
            2,
          ) +
          " s"
        : clips().length + " clips · " + round(p.fps, 2) + " fps") +
      "</span>",
  );
  $("fit").insertAdjacentHTML(
    "beforebegin",
    btn("compact", "List", "Compact tracks", "", compact ? "on" : ""),
  );
  on("trackEdit", trackEditMenu);
  on("pointer", () => {
    blade = false;
    choose([], false);
  });
  on("blade", () => {
    blade = !blade;
    updateTools();
  });
  $("lanes").classList.toggle("cutting", blade);
  on("compact", () => {
    $("lanes").classList.toggle("dense", (compact = !compact));
    updateTools();
  });
  on("newMark", () => editMarker());
  on("setIn", () => rangePoint("in"));
  on("setOut", () => rangePoint("out"));
  on("clearRange", () => rangePoint("clear"));
}
function updateTools() {
  $("tools").innerHTML =
    btn("pointer", "MousePointer2", "Select clips", "", "on") +
    btn("split", "Scissors", "Split at playhead (S)") +
    btn("dup", "CopyPlus", "Duplicate (Ctrl D)") +
    btn("remove", "Trash2", "Delete") +
    "<i></i>" +
    btn("snap", "Magnet", "Snap to cuts (N)", "", snap ? "on" : "") +
    btn("newTrack", "Plus", "New track", "Track", "disappear") +
    '<div class="spacer"></div>' +
    btn("fit", "ScanLine", "Fit timeline (F)") +
    btn("out", "Minus", "Zoom out") +
    input("zoom", zoom, "range", 'min="1" max="64" step=".1" title="Timeline zoom"') +
    btn("in", "Plus", "Zoom in");
  $("dup").disabled = $("remove").disabled = !selection.length;
  on("pointer", () => choose([], false));
  on("split", split);
  on("dup", duplicate);
  on("remove", () => removeClips(false));
  on("snap", () => {
    snap = !snap;
    updateTools();
  });
  on("newTrack", () => edit([{ op: "addTrack", name: "Layer " + (p.tracks.length + 1) }]));
  on("fit", () => setZoom(1));
  on("in", () => setZoom(zoom * 1.4));
  on("out", () => setZoom(zoom / 1.4));
  $("zoom").oninput = (e) => setZoom(+e.target.value);
  toolsExtra();
}
function setZoom(n) {
  zoom = num(n, 1, 64);
  $("zoom").value = zoom;
  trackView(false);
  reveal();
}
function trackView(toolbar = true) {
  if (!p) return;
  if (toolbar) updateTools();
  const len = Math.max(5, state.length),
    head = parseFloat(getComputedStyle(document.body).getPropertyValue("--label"));
  timelineWidth = ($("scroll").clientWidth - head - 24) * zoom;
  scale = timelineWidth / len;
  step =
    [0.1, 0.2, 0.25, 0.5, 1, 2, 3, 5, 10, 15, 30, 60, 120, 300, 600, 1800, 3600].find(
      (x) => x * scale >= 61,
    ) || 7200;
  let ticks = "";
  for (let i = 0; i <= len + 0.001; i += step)
    ticks +=
      '<span class="tick" style="left:' +
      i * scale +
      'px">' +
      (i < 0.001 ? "0s" : step < 1 ? round(i, 2) + "s" : clock(i, false)) +
      "</span>";
  $("lanes").style.width = timelineWidth + head + 24 + "px";
  $("lanes").innerHTML =
    '<div id="ruler"><div class="trackhead muted">' +
    icon("Layers") +
    p.tracks.length +
    ' tracks</div><div class="ticks" id="ticks" style="--div:' +
    (step * scale) / 5 +
    'px">' +
    ticks +
    "</div></div>" +
    [...p.tracks]
      .reverse()
      .map((tr, j) => {
        let kind = tr.clips[0]?.type || "shape",
          visual = tr.clips.some((c) => ["image", "video"].includes(c.type)),
          audio = kind === "audio";
        return (
          '<div class="row ' +
          (visual ? "video" : audio ? "sound" : "") +
          '"><div class="trackhead">' +
          icon(visual ? "Film" : kindIcon[kind]) +
          '<span class="cut click" title="Track settings" data-tr="' +
          esc(tr.id) +
          '">' +
          esc(tr.name || "Track") +
          "</span>" +
          btn(
            "visibility" + j,
            audio ? (tr.muted ? "VolumeX" : "Volume2") : tr.hidden ? "EyeOff" : "Eye",
            audio ? "Mute / unmute" : "Toggle visibility",
          ) +
          btn("lock" + j, tr.locked ? "Lock" : "LockOpen", "Toggle track lock") +
          "</div>" +
          '<div class="lane" data-track="' +
          esc(tr.id) +
          '" style="opacity:' +
          ((audio ? tr.muted : tr.hidden) ? 0.42 : 1) +
          ";background-size:" +
          step * scale +
          'px 100%">' +
          tr.clips
            .map((c) => {
              const pic = ["image", "video"].includes(c.type),
                cl = pic
                  ? "pictureclip"
                  : c.type === "audio"
                    ? "audio"
                    : j === 0 || c.type === "captions"
                      ? "aux"
                      : "";
              return (
                '<div class="clip ' +
                cl +
                (selection.includes(c.id) ? " selected" : "") +
                '" data-id="' +
                esc(c.id) +
                '" title="' +
                esc(title(c)) +
                " · " +
                round(c.duration) +
                's" style="left:' +
                c.start * scale +
                "px;width:" +
                Math.max(3, c.duration * scale - 2) +
                'px"><div class="name">' +
                icon(kindIcon[c.type]) +
                '<span class="cut">' +
                esc(title(c)) +
                "</span></div>" +
                (c.type === "audio" ? '<canvas class="wave"></canvas>' : "") +
                keyDots(c) +
                (c.optics != null ||
                c.lut ||
                c.keyColor ||
                (c.mask && c.mask !== "off") ||
                (c.effect && c.effect !== "none")
                  ? '<small class="fxTag">FX</small>'
                  : "") +
                (c.transition
                  ? '<span title="Transition" class="tag mixTag" style="width:' +
                    Math.max(15, (c.transition.duration || 0.36) * scale) +
                    'px">' +
                    icon("Blend") +
                    "</span>"
                  : "") +
                '<span class="handle left"></span><span class="handle right"></span></div>'
              );
            })
            .join("") +
          "</div></div>"
        );
      })
      .join("") +
    '<div id="needle"></div>';
  [...p.tracks].reverse().forEach((tr, j) => {
    const k = tr.clips[0]?.type === "audio" ? "muted" : "hidden";
    const change = (prop) => edit([{ op: "setTrack", id: tr.id, props: { [prop]: !tr[prop] } }]);
    on("visibility" + j, () => change(k));
    on("lock" + j, () => change("locked"));
  });
  all("[data-tr]").forEach((el) => (el.onclick = () => trackSettings(el.dataset.tr)));
  all(".clip").forEach((el) => {
    const c = byId(el.dataset.id);
    el.dataset.kind = c.shape || c.type;
    if (c.words?.length && c.duration * scale > 50 && c.words.length <= 800) {
      el.insertAdjacentHTML(
        "beforeend",
        c.words
          .map(
            (w) =>
              '<i class="wordMark" style="left:' +
              num((w.t / c.duration) * 100, 0, 100) +
              "%;width:" +
              num((w.d / c.duration) * 99, 0, 100) +
              '%" data-t="' +
              (c.start + w.t) +
              '" data-e="' +
              (c.start + w.t + w.d) +
              '"></i>',
          )
          .join(""),
      );
    }
    if (el.classList.contains("pictureclip"))
      el.style.backgroundImage = 'url("' + url("/api/thumb", { src: c.src }) + '")';
    if (c.type === "video" && media.find((m) => m.src === c.src)?.hasAudio) {
      el.insertAdjacentHTML("beforeend", '<canvas class="wave videoWave"></canvas>');
      drawWave(el.querySelector("canvas"), c);
    }
    if (c.type === "audio") drawWave(el.querySelector("canvas"), c);
    if (c.transition && !el.classList.contains("pictureclip")) {
      el.querySelector(".name").style.paddingLeft =
        Math.min(0.7 * el.clientWidth, Math.max(15, (c.transition.duration || 0.36) * scale)) + 6 + "px";
    }
    el.onpointerdown = (e) => dragClip(e, el, c);
    el.oncontextmenu = (e) => clipMenu(e, c);
    if (c.hidden) el.classList.add("hiddenClip");
    el.ondblclick = () => {
      seek(c.start + Math.min(0.7, c.duration / 2));
      choose([c.id]);
    };
  });
  all(".lane,#ticks").forEach((el) => {
    el.onpointerdown = scrub;
    el.ondragover = (e) => e.preventDefault();
    el.ondrop = (e) => {
      const item = media.find((m) => m.src === e.dataTransfer.getData("text/plain"));
      if (item) {
        e.stopPropagation();
        e.preventDefault();
        addMedia(item, Math.max(0, pointerTime(e)), el.dataset.track);
      }
    };
  });
  $("needle").style.left = $("ticks").offsetLeft + time * scale + "px";
  bindTimeline();
}
async function drawWave(canvas, c) {
  try {
    if (!waves.has(c.src)) waves.set(c.src, api("peaks?src=" + encodeURIComponent(c.src)));
    const vals = await waves.get(c.src);
    if (!canvas.isConnected || !vals.length) return;
    const ctx = canvas.getContext("2d"),
      w = (canvas.width = Math.min(canvas.clientWidth * 2, 5000)),
      h = (canvas.height = 80),
      peak = Math.max(1, ...vals);
    ctx.fillStyle = "#65cbaf";
    const dur = media.find((m) => m.src === c.src)?.duration || c.duration;
    for (let i = 0; i < w; i += 4) {
      let t = (c.trim || 0) + (i / w) * c.duration * (c.speed || 1);
      if (c.loop) t %= dur;
      const v = (vals[Math.floor((t / dur) * vals.length)] || 0) / peak;
      ctx.fillRect(i, ((1 - v) * h) / 2, 2.5, Math.max(1, v * h));
    }
  } catch {}
}
const pointerTime = (e) => (e.clientX - $("ticks").getBoundingClientRect().left) / scale;
function moveUntilUp(fn, finish) {
  function stop(e) {
    window.removeEventListener("pointermove", fn);
    window.removeEventListener("pointerup", stop);
    window.removeEventListener("pointercancel", stop);
    finish(e);
  }
  window.addEventListener("pointermove", fn);
  window.addEventListener("pointerup", stop);
  window.addEventListener("pointercancel", stop);
}
function scrub(e) {
  if (e.button) return;
  if (e.shiftKey && e.currentTarget.classList.contains("lane")) {
    pause();
    const box = document.createElement("div");
    box.className = "rubberBand";
    document.body.append(box);
    const old = selection.slice();
    const items = all(".clip")
      .filter((node) => !trackOf(node.dataset.id)?.locked)
      .map((node) => [node, node.getBoundingClientRect()]);
    let next = [];
    moveUntilUp(
      (ev) => {
        const x = Math.min(ev.clientX, e.clientX),
          y = Math.min(ev.clientY, e.clientY),
          w = Math.abs(ev.clientX - e.clientX),
          h = Math.abs(ev.clientY - e.clientY);
        Object.assign(box.style, { left: x + "px", top: y + "px", width: w + "px", height: h + "px" });
        next = e.ctrlKey ? old.slice() : [];
        for (const [node, b] of items) {
          if (
            b.right > x &&
            b.left < x + w &&
            b.bottom > y &&
            b.top < y + h &&
            !next.includes(node.dataset.id)
          )
            next.push(node.dataset.id);
          node.classList.toggle("selected", next.includes(node.dataset.id));
        }
      },
      (ev) => {
        box.remove();
        choose(ev.type === "pointercancel" ? old : next, false);
      },
    );
    return;
  }
  pause();
  const move = (ev) => seek(pointerTime(ev));
  move(e);
  moveUntilUp(move, () => {});
}
function dragClip(e, el, c) {
  e.stopPropagation();
  if (e.button) return;
  pause();
  const mode = e.target.classList.contains("left")
    ? "left"
    : e.target.classList.contains("right")
      ? "right"
      : "move";
  const multi = mode === "move" && (e.shiftKey || e.ctrlKey || e.metaKey);
  if (e.altKey && mode === "move" && ["video", "audio"].includes(c.type)) {
    if (trackOf(c.id).locked) return say("Unlock this track first.");
    const speed = c.speed || 1,
      dur = media.find((m) => m.src === c.src)?.duration;
    let trim = c.trim || 0;
    el.classList.add("slipping");
    moveUntilUp(
      (ev) => {
        const delta = ((ev.clientX - e.clientX) * speed) / scale;
        trim = round(
          num((c.trim || 0) - delta, 0, dur && !c.loop ? Math.max(0, dur - c.duration * speed) : 1e7),
          5,
        );
        el.dataset.trim = "Source " + clock(trim);
      },
      (ev) => {
        el.classList.remove("slipping");
        if (ev.type !== "pointercancel" && trim !== (c.trim || 0)) return set(c.id, { trim });
      },
    );
    return;
  }
  if (multi) {
    choose(selection.includes(c.id) ? selection.filter((id) => id !== c.id) : [...selection, c.id]);
    return;
  }
  const original = trackOf(c.id);
  if (blade && mode === "move" && !original.locked) {
    const t = frameAt(pointerTime(e));
    if (t <= c.start || t >= c.start + c.duration) return;
    seek(t);
    return edit([{ op: "split", id: c.id, t }]);
  }
  if (original.locked) return say("Unlock the track to edit it.");
  const group =
    mode === "move" && selection.includes(c.id) && selection.length > 1 ? selection.map(byId) : [c];
  if (group.some((x) => trackOf(x.id).locked)) return say("Unlock the selected tracks to move them.");
  const groupEls = all(".clip").filter((x) => group.some((v) => v.id === x.dataset.id));
  let a = c.start,
    b = a + c.duration,
    dest = original.id,
    drag = false;
  const edges = [
    time,
    0,
    ...markers().map((m) => m.t),
    ...clips()
      .filter((k) => !group.some((v) => v.id === k.id))
      .flatMap((k) => [k.start, k.start + k.duration]),
  ];
  const align = (x) => {
    const target =
      snap &&
      edges
        .filter((k) => Math.abs(k - x) * scale < 7)
        .sort((a, b) => Math.abs(a - x) - Math.abs(b - x))[0];
    return typeof target === "number" ? target : frameAt(x);
  };
  moveUntilUp(
    (ev) => {
      if (Math.abs(ev.clientX - e.clientX) < 4 && Math.abs(ev.clientY - e.clientY) < 6 && !drag) return;
      drag = true;
      const delta = (ev.clientX - e.clientX) / scale;
      if (mode === "left")
        a = num(
          align(c.start + delta),
          ["audio", "video"].includes(c.type)
            ? Math.max(0, c.start - (c.trim || 0) / (c.speed || 1))
            : 0,
          b - 1 / p.fps,
        );
      else if (mode === "right") b = Math.max(a + 1 / p.fps, align(c.start + c.duration + delta));
      else {
        const first = Math.min(...group.map((v) => v.start));
        a = Math.max(c.start - first, align(c.start + delta));
        b = a + c.duration;
        if (group.length > 1) {
          groupEls.forEach(
            (node) => (node.style.left = (byId(node.dataset.id).start + a - c.start) * scale + "px"),
          );
          return;
        }
        const target = document
          .elementsFromPoint(ev.clientX, ev.clientY)
          .find((n) => n.classList.contains("lane"));
        if (target) {
          dest = target.dataset.track;
          target.append(el);
        }
      }
      el.style.left = a * scale + "px";
      el.style.width = Math.max(3, (b - a) * scale - 2) + "px";
    },
    async (ev) => {
      if (!drag) {
        choose([c.id]);
        seek(num(pointerTime(ev), c.start, c.start + c.duration - 0.001));
        return;
      }
      if (ev.type === "pointercancel") return trackView();
      if (group.length > 1) {
        await edit(
          group.map((v) => ({
            op: "move",
            id: v.id,
            start: round(Math.max(0, v.start + a - c.start), 6),
          })),
        );
        return;
      }
      const op =
        mode === "move"
          ? { op: "move", id: c.id, track: dest, start: round(a) }
          : mode === "right" && b > c.start + c.duration
            ? { op: "set", id: c.id, props: { duration: round(b - a) } }
            : { op: "trim", id: c.id, start: round(a), end: round(b) };
      const ops = [op];
      if (mode === "right" && (e.shiftKey || ev.shiftKey)) {
        const delta = b - c.start - c.duration;
        for (const neighbor of original.clips) {
          if (neighbor.start >= c.start + c.duration - 0.00001 && neighbor.id !== c.id)
            ops.push({
              op: "move",
              id: neighbor.id,
              start: round(Math.max(0, neighbor.start + delta), 6),
            });
        }
      }
      await edit(ops);
      choose([c.id], false);
    },
  );
}
let hoverRev = 0,
  hoverBusy = false,
  hoverJob = null;
function audition(c, props) {
  if (playing || !p) return;
  hoverJob = {
    id: c.id,
    t: Math.min(time, Math.max(0, state.length - 1 / p.fps)),
    props,
    rev: state.rev,
  };
  if (!hoverBusy) drawAudition();
}
async function drawAudition() {
  const rev = hoverRev,
    input = hoverJob;
  if (!input) return;
  hoverBusy = true;
  hoverJob = null;
  try {
    const r = await fetch("/api/audition", {
      method: "POST",
      headers: { "x-mica-token": token },
      body: JSON.stringify(input),
    });
    if (!r.ok) return;
    const data = new Uint8ClampedArray(await r.arrayBuffer());
    if (rev !== hoverRev || state.rev !== input.rev || playing || hoverJob) return;
    const c = $("preview"),
      w = +r.headers.get("x-width"),
      h = +r.headers.get("x-height");
    if (c.width !== w || c.height !== h) {
      c.width = w;
      c.height = h;
    }
    c.getContext("2d").putImageData(new ImageData(data, w, h), 0, 0);
    scope();
  } finally {
    hoverBusy = false;
    if (hoverJob) drawAudition();
  }
}
function resetAudition(redraw = true) {
  hoverRev++;
  hoverJob = null;
  lastFrame = "";
  if (redraw) frame();
}
function valueAt(c, key, fallback, dim = 1) {
  const px = (v) => (String(v).endsWith("%") ? parseFloat(v) * dim * 0.01 : +v);
  const points = c.keys?.[key],
    t = time - c.start;
  if (!points?.length) return px(c[key] ?? fallback);
  let index = points.findIndex((a) => a.t >= t);
  if (index === 0 || index === -1) return px(points.at(index).v);
  const start = points[index - 1],
    end = points[index];
  const u = num((t - start.t) / (end.t - start.t), 0, 1);
  const pow = end.ease.includes("Quart") ? 4 : 3;
  const f =
    end.ease === "hold"
      ? 0
      : end.ease === "linear"
        ? u
        : end.ease.startsWith("inOut")
          ? u < 0.5
            ? 0.5 * (2 * u) ** pow
            : 1 - 0.5 * (2 - 2 * u) ** pow
          : end.ease.startsWith("out")
            ? 1 - (1 - u) ** pow
            : u ** pow;
  return px(start.v) + (px(end.v) - px(start.v)) * f;
}
function withKeys(c, values) {
  const next = { ...values };
  for (const [k, v] of Object.entries(values)) {
    if (!c.keys?.[k]) continue;
    const t = round(num(time - c.start, 0, c.duration), 6);
    next.keys ??= structuredClone(c.keys);
    const list = next.keys[k],
      old = list.find((a) => Math.abs(a.t - t) < 0.01 / p.fps);
    next.keys[k] = [...list.filter((a) => a !== old), { v, t, ease: old?.ease || "inOut" }].sort(
      (a, b) => a.t - b.t,
    );
    delete next[k];
  }
  return next;
}
const models3D = [
  "knot",
  "torus",
  "sphere",
  "ribbon",
  "helix",
  "wave",
  "cylinder",
  "capsule",
  "cone",
  "cube",
  "gem",
  "prism",
  "pyramid",
];
function canvasPress(e) {
  const c = current();
  if (e.button) return;
  if (pickerClip) {
    const target = byId(pickerClip),
      canvas = $("preview"),
      r = canvas.getBoundingClientRect();
    stopPicking();
    if (!target || target !== c) return;
    const data = canvas
      .getContext("2d")
      .getImageData(
        ((e.clientX - r.left) * canvas.width) / r.width,
        ((e.clientY - r.top) * canvas.height) / r.height,
        1,
        1,
      ).data;
    return set(c.id, {
      keyColor: "#" + Array.from(data.slice(0, 3), (v) => v.toString(16).padStart(2, "0")).join(""),
    });
  }
  if (!c || c.type === "audio" || time < c.start || time >= c.start + c.duration) return play();
  if (trackOf(c.id).locked) return say("Unlock this track first.");
  pause();
  e.preventDefault();
  const rev = state.rev,
    s = p.width / $("preview").clientWidth;
  const x = valueAt(c, "x", p.width / 2, p.width),
    y = valueAt(c, "y", p.height * (c.type === "captions" ? 0.78 : 0.5), p.height);
  const tilt = valueAt(c, "tilt", -22),
    yaw = valueAt(c, "yaw", 36),
    rotation = valueAt(c, "rotation", 0),
    zoom = valueAt(c, "scale", 1);
  const orbit = e.shiftKey && [...models3D, "mesh", "symbol", "lettering"].includes(c.shape);
  let props;
  moveUntilUp(
    (ev) => {
      const dx = ev.clientX - e.clientX,
        dy = ev.clientY - e.clientY;
      if (Math.hypot(dx, dy) < 2 && !props) return;
      let values;
      if (orbit) values = { yaw: round(yaw + dx * 0.7, 2), tilt: round(tilt - dy * 0.7, 2) };
      else if (e.altKey) values = { scale: round(num(zoom * Math.exp(-dy / 170), 0.02, 50), 3) };
      else if (e.shiftKey) values = { rotation: round(rotation + dx * 0.55, 1) };
      else {
        const snapCenter = (x, m) => (snap && Math.abs(x - m / 2) < s * 5 ? m / 2 : Math.round(x));
        values = { x: snapCenter(x + dx * s, p.width), y: snapCenter(y + dy * s, p.height) };
      }
      props = withKeys(c, values);
      $("preview").style.cursor = "grabbing";
      $("screen").dataset.pos = Object.entries(values)
        .map(([k, v]) => k + " " + v)
        .join("  /  ");
      audition(c, props);
    },
    async (ev) => {
      $("preview").style.cursor = "pointer";
      delete $("screen").dataset.pos;
      if (ev.type === "pointercancel") return resetAudition();
      if (props) {
        resetAudition(false);
        await edit([{ op: "set", id: c.id, props }], rev);
      } else play();
    },
  );
}
async function addScene(item) {
  const rev = state.rev;
  pause();
  const result = await api("scene", {
    id: item.id,
    rev,
    t: time,
    title: $("titleText").value,
    subtitle: $("subtitleText").value,
    duration: +$("sceneLength").value,
  });
  await edit(result.ops, rev);
  choose([result.id]);
  const c = current();
  seek(c.start + Math.min(0.9, c.duration * 0.48));
  reveal();
  $("scroll").scrollTop = 0;
  say(item.base + " added in " + result.ops.filter((a) => a.op === "add").length + " editable layers.");
}
async function split() {
  const targets = (
    selection.length ? selection.map(byId) : clips().filter((c) => ["image", "video"].includes(c.type))
  ).filter((c) => c.start < time && time < c.start + c.duration);
  if (!targets.length) return say("Move the playhead inside a clip.");
  await edit(targets.map((c) => ({ op: "split", id: c.id, t: round(time) })));
}
async function duplicate() {
  const c = current();
  if (!c) return;
  const id = uid();
  await edit([
    { op: "add", track: trackOf(c.id).id, clip: { ...c, start: round(c.start + c.duration), id } },
  ]);
  choose([id]);
  seek(c.start + c.duration);
  reveal();
}
function removeClips(ripple = false) {
  if (selection.length) return edit([{ op: "remove", ids: selection, ripple }]);
}
function trackSettings(id) {
  const tr = p.tracks.find((t) => t.id === id);
  modal(
    "Track settings",
    '<div class="stack">' +
      label("Name", input("trName", tr.name)) +
      btn(
        "muteTrack",
        tr.muted ? "VolumeX" : "Volume2",
        "Toggle audio",
        tr.muted ? "Unmute track" : "Mute track",
        "line",
      ) +
      pair(
        btn("raiseTrack", "ArrowUp", "Move up", "Move up", "line"),
        btn("lowerTrack", "ArrowDown", "Move down", "Move down", "line"),
      ) +
      btn("delTrack", "Trash2", "Remove track", "Remove track and clips", "line") +
      btn("renameTrack", "Check", "Save", "Save", "primary") +
      "</div>",
  );
  $("raiseTrack").disabled = p.tracks.indexOf(tr) === p.tracks.length - 1;
  $("lowerTrack").disabled = p.tracks.indexOf(tr) === 0;
  on("raiseTrack", async () => {
    await arrangeTrack(id, 1);
    closeDialog();
  });
  on("lowerTrack", async () => {
    await arrangeTrack(id, -1);
    closeDialog();
  });
  on("renameTrack", async () => {
    await edit([{ op: "setTrack", id, props: { name: $("trName").value } }]);
    closeDialog();
  });
  on("muteTrack", async () => {
    await edit([{ op: "setTrack", id, props: { muted: !tr.muted } }]);
    closeDialog();
  });
  on("delTrack", async () => {
    await edit([{ op: "removeTrack", id }]);
    closeDialog();
  });
}
function keyboard(e) {
  if ($("dialog").open || ["TEXTAREA", "INPUT", "SELECT"].includes(e.target.tagName)) return;
  const ctrl = e.ctrlKey || e.metaKey,
    k = e.key.toLowerCase();
  if (e.altKey && k === "x") {
    e.preventDefault();
    return rangePoint("clear");
  }
  if (e.altKey && ["arrowleft", "arrowright"].includes(k)) {
    e.preventDefault();
    return nudge(k === "arrowleft" ? -1 : 1, e.shiftKey ? 10 : 1);
  }
  const f = ctrl
    ? {
        c: e.shiftKey ? () => copyStyle(editTarget()) : copySelection,
        v: e.shiftKey ? pasteStyle : pasteSelection,
        a: () =>
          choose(
            clips()
              .filter((c) => !trackOf(c.id).locked)
              .map((c) => c.id),
            false,
          ),
        k: commands,
        z: () => mutate(e.shiftKey ? "redo" : "undo"),
        y: () => mutate("redo"),
        d: duplicate,
        s: () => downloadProject(),
        e: exportMenu,
      }
    : {
        " ": play,
        h: toggleHandles,
        j: () => shuttle(-1),
        k: pause,
        l: () => shuttle(1),
        q: () => trimToHead(true),
        w: () => trimToHead(false),
        a: () => selectLater(),
        g: () => closeGaps(),
        "[": () => roll(-1),
        "]": () => roll(1),
        m: () => editMarker(),
        i: () => rangePoint("in"),
        o: () => rangePoint("out"),
        b: () => {
          blade = !blade;
          updateTools();
        },
        v: () => {
          blade = false;
          updateTools();
        },
        "+": () => setZoom(zoom * 1.3),
        "-": () => setZoom(zoom / 1.3),
        "=": () => setZoom(zoom * 1.3),
        s: split,
        backspace: () => removeClips(e.shiftKey),
        delete: () => removeClips(e.shiftKey),
        n: () => {
          snap = !snap;
          updateTools();
        },
        f: () => setZoom(1),
        home: () => {
          pause();
          seek(0);
          reveal();
        },
        end: () => {
          pause();
          seek(state.length);
          reveal();
        },
        escape: () => (pickerClip ? stopPicking() : choose([], false)),
        arrowright: () => {
          pause();
          seek(time + 1 / p.fps);
          reveal();
        },
        arrowleft: () => {
          pause();
          seek(time - 1 / p.fps);
          reveal();
        },
        "?": shortcuts,
      };
  if (f[k]) {
    e.preventDefault();
    f[k]();
  }
}
function shortcuts() {
  modal(
    "Keyboard shortcuts",
    Object.entries({
      "Find a command": "Ctrl K",
      "Reverse / pause / forward (repeat for speed)": "J / K / L",
      "Transform handles": "H",
      "Trim start / end to playhead": "Q / W",
      "Select later clips / close gaps": "A / G",
      "Roll cut one frame": "[ / ]",
      "Play or pause": "Space",
      "Blade / Select": "B / V",
      Marker: "M",
      "Set preview range / Clear": "I / O / Alt X",
      "Copy / Paste": "Ctrl C / V",
      "Nudge one frame": "Alt + arrows",
      "Select all unlocked": "Ctrl A",
      "Box selection on an empty lane": "Shift + drag",
      "Slip audio or video source": "Alt + drag",
      "Ripple trim": "Shift + right edge",
      "Orbit 3D or rotate a layer": "Shift + canvas drag",
      "Scale a layer": "Alt + canvas drag",
      "Step one frame": "←  →",
      "First or last frame": "Home / End",
      "Split at playhead": "S",
      "Duplicate clip": "Ctrl D",
      "Remove clip": "Delete",
      "Ripple delete": "Shift Delete",
      "Snap to cuts": "N",
      "Fit timeline": "F",
      "Undo / redo": "Ctrl Z / Y",
      "Save project JSON": "Ctrl S",
      "Export video": "Ctrl E",
    })
      .map(([s, k]) => "<p>" + s + "<kbd>" + k + "</kbd></p>")
      .join("") +
      hint(
        "Drag clips between tracks. Drag an edge to trim. Shift-click to select multiple clips. Drag the preview to position a selected layer.",
      ),
  );
}

// Library and recipe browser
function panel(name) {
  tab = name;
  for (const [id, active] of [
    ["motionView", ["Overlays", "Templates", "Transitions", "Effects"].includes(name)],
    ["gradeView", name === "Color"],
  ]) {
    $(id).classList.toggle("current", active);
  }
  $("editView").classList.toggle(
    "current",
    !$("motionView").classList.contains("current") && name !== "Color",
  );
  all("nav button").forEach((b) => b.classList.toggle("active", b.id === "tab" + tab));
  $("binHead").innerHTML =
    "<h2>" +
    (name === "Media" ? "Project media" : name === "Color" ? "Color grading" : name) +
    "</h2>" +
    (name === "Media"
      ? btn("load", "Plus", "Import media", "Import", "primary")
      : name === "Captions"
        ? btn("importSubs", "Upload", "Import SRT or VTT", "SRT", "primary")
        : "");
  $("binHead").insertAdjacentHTML(
    "beforeend",
    btn(
      "widen",
      document.body.classList.contains("wideBin") ? "Minimize2" : "Maximize2",
      "Expand or shrink library",
    ),
  );
  on("widen", () => {
    $("widen").innerHTML = icon(document.body.classList.toggle("wideBin") ? "Minimize2" : "Maximize2");
  });
  $("library").scrollTop = 0;
  $("library").innerHTML = "";
  const lib = $("library");
  if (name === "Media") {
    on("load", () => $("import").click());
    lib.innerHTML =
      '<div class="field">' +
      icon("Search") +
      input("find", query, "search", 'placeholder="Search media"') +
      '</div><div class="filters flex" id="filters"></div><div id="items" class="grid"></div>';
    $("find").oninput = (e) => {
      query = e.target.value;
      tiles();
    };
    tiles();
  } else if (name === "Text") {
    lib.innerHTML =
      '<div class="stack">' +
      btn("addText", "Plus", "Add text", "Add text", "primary") +
      label("Text", '<textarea id="copy" rows="3">A new chapter</textarea>') +
      '<h3>Quick styles</h3><div id="quick"></div>' +
      btn("browseTitles", "LayoutGrid", "See title templates", "Browse 768 title presets", "line") +
      "</div>";
    const styles = [
      ["Headline", "Arial Black", 92],
      ["Editorial", "Georgia", 89],
      ["Subheading", "Segoe UI", 56],
      ["TYPEWRITER", "Consolas", 45],
      ["Location tag", "Arial", 33],
    ];
    $("quick").innerHTML = styles
      .map(
        ([s, f], i) =>
          '<button class="line wide" style="font-family:' +
          f +
          ";font-size:" +
          (i < 2 ? 21 : 15) +
          "px;font-style:" +
          (i === 1 ? "italic" : "normal") +
          ';padding:13px 0">' +
          s +
          "</button>",
      )
      .join("");
    const add = (i) =>
      addClip(
        {
          type: "text",
          text: $("copy").value || "Title",
          font: styles[i][1],
          size: Math.round((styles[i][2] * p.width) / 1280),
          italic: i === 1,
          weight: i === 0 ? 900 : 500,
          ...(i === 4 ? { background: "#2c2050", padding: 14, radius: 6, y: "80%" } : {}),
          enter: { type: i === 3 ? "typewriter" : "rise", duration: 0.5 },
        },
        "titles",
      );
    on("addText", () => add(0));
    all("#quick button").forEach((b, i) => (b.onclick = () => add(i)));
    on("browseTitles", () => panel("Templates"));
  } else if (name === "Captions") {
    lib.innerHTML =
      '<div class="stack">' +
      '<div class="flex quickCaps">' +
      btn("auto", "Mic", "Transcribe audio or video", "Auto captions", "primary") +
      btn("manual", "Text", "Enter timed text", "Script", "line") +
      '</div><div id="recipes"></div></div>';
    on("importSubs", () => $("subs").click());
    on("auto", transcribe);
    on("manual", () => {
      modal(
        "Paste script",
        '<div class="stack"><textarea id="script" rows="5" placeholder="Enter words to time evenly…"></textarea>' +
          label("Duration · seconds", input("seconds", 5, "number", 'min=".1" step=".1"')) +
          btn("make", "Check", "Add", "Add captions", "primary") +
          "</div>",
      );
      on("make", async () => {
        const words = $("script").value.trim().split(/\s+/),
          d = +$("seconds").value / words.length;
        if (!words[0] || d <= 0) return say("Enter text and a positive duration.");
        await captionClip(
          words.map((w, i) => ({ w, t: i * d, d })),
          time,
        );
        closeDialog();
      });
    });
    recipes("captions");
  } else if (["Transitions", "Templates", "Effects"].includes(name)) {
    lib.innerHTML =
      '<div class="stack">' +
      (name === "Templates"
        ? '<div class="flex switches edition">' +
          btn("justTitle", null, "Single title", "Title", "active") +
          btn("fullScene", null, "Build a complete scene", "Scene") +
          "</div>" +
          input("titleText", "Your story", "text", 'placeholder="Title"') +
          '<div id="sceneOptions" class="stack" hidden>' +
          input("subtitleText", "A new chapter", "text", 'placeholder="Subtitle"') +
          label("Length in seconds", input("sceneLength", 4, "number", 'min=".8" max="120" step=".1"')) +
          "</div>"
        : hint(
            name === "Transitions"
              ? "Select the incoming shot to apply."
              : "Select a shot to apply a look.",
          )) +
      '<div id="recipes"></div></div>';
    const mode = (full) => {
      $("justTitle").classList.toggle("active", !full);
      $("fullScene").classList.toggle("active", full);
      $("sceneOptions").hidden = !full;
      if (full && libraryState.get("templates")?.classic) $("sig")?.click();
      else recipes("templates");
    };
    on("justTitle", () => mode(false));
    on("fullScene", () => mode(true));
    recipes(name.toLowerCase());
  } else if (name === "Color") grading();
  else if (name === "Overlays") overlays();
  else if (name === "Audio") audioPanel();
  else if (name === "Stock") stockPanel();
  else if (name === "Skills") skillsPanel();
}
function tiles() {
  $("filters").innerHTML = ["All", "Video", "Image", "Audio"]
    .map((k) =>
      btn("filter" + k, null, k, k + (k === "Image" ? "s" : ""), activeFilter === k ? "active" : ""),
    )
    .join("");
  all("#filters button").forEach(
    (b) =>
      (b.onclick = () => {
        activeFilter = b.id.slice(6);
        tiles();
      }),
  );
  const list = media.filter(
    (m) =>
      (activeFilter === "All" || m.kind === activeFilter.toLowerCase()) &&
      m.src.toLowerCase().includes(query.toLowerCase()),
  );
  $("items").innerHTML =
    list
      .map(
        (m, i) =>
          '<div class="tile" tabindex="0" draggable="true" title="' +
          esc(clean(m.src)) +
          ' · Drag to timeline or click to preview"><div class="picture">' +
          (m.kind === "audio"
            ? icon("AudioLines")
            : '<img loading="lazy" draggable="false" alt="" src="' +
              url("/api/thumb", { src: m.src }) +
              '">') +
          '<span class="tag">' +
          icon(kindIcon[m.kind]) +
          (m.kind === "image" ? "" : clock(m.duration, false)) +
          "</span>" +
          btn("add" + i, "Plus", "Add to timeline", "", "add") +
          '</div><div class="cut">' +
          esc(clean(m.src)) +
          "</div></div>",
      )
      .join("") || hint("No matching files.");
  all("#items .tile").forEach((el, i) => {
    el.ondragstart = (e) => e.dataTransfer.setData("text/plain", list[i].src);
    el.onclick = () => mediaPreview(list[i]);
    el.onkeydown = (e) => {
      if (e.key === "Enter") mediaPreview(list[i]);
    };
    on("add" + i, (e) => {
      e.stopPropagation();
      addMedia(list[i]);
    });
  });
}
function mediaPreview(m) {
  pause();
  const el = m.kind === "image" ? "img" : m.kind;
  modal(
    clean(m.src),
    "<" +
      el +
      ' controls src="' +
      url("/media", { src: m.src }) +
      '"></' +
      el +
      '><p class="hint">' +
      esc(m.width ? m.width + " × " + m.height + "   " : "") +
      esc(m.duration ? clock(m.duration) + "   " : "") +
      round(m.bytes / 1048576, 2) +
      " MB</p>" +
      (m.credit ? hint([m.credit.author, m.credit.license].filter(Boolean).join(" · ")) : "") +
      btn("place", "Plus", "Add clip", "Add to timeline", "primary wide") +
      (m.kind === "audio"
        ? ""
        : btn("overlay", "Layers", "Picture in picture", "Add as overlay", "wide")),
  );
  on("place", async () => {
    await addMedia(m);
    closeDialog();
  });
  on("overlay", async () => {
    await addMedia(m, time, null, true);
    closeDialog();
  });
}
const activeVisual = () =>
  [...clips()]
    .reverse()
    .find((c) => ["video", "image"].includes(c.type) && time >= c.start && time < c.start + c.duration);
function visual() {
  return ["video", "image"].includes(current()?.type) ? current() : activeVisual();
}
const libraryState = new Map(),
  indexes = new Map();
let favorites = new Set();
function animateCard(el, build) {
  let timer,
    seq = 0;
  const img = el.querySelector("img"),
    original = img.getAttribute("src");
  const stop = () => {
    seq++;
    clearTimeout(timer);
    img.src = original;
  };
  el.onpointerenter = () => {
    if (playing || matchMedia("(prefers-reduced-motion: reduce)").matches) return;
    const tag = ++seq;
    let j = 0;
    const next = async () => {
      if (tag !== seq || !el.isConnected || document.hidden) return;
      const src = build((j++ % 16) / 15),
        frame = new Image();
      frame.src = src;
      try {
        await frame.decode();
      } catch {
        return;
      }
      if (tag !== seq || !el.isConnected) return;
      img.src = src;
      timer = setTimeout(next, 90);
    };
    timer = setTimeout(next, 190);
  };
  el.onpointerleave = stop;
}
async function recipes(kind) {
  const slot = $("recipes");
  if (!slot) return;
  if (!libraryState.has(kind))
    libraryState.set(kind, {
      page: 0,
      curated: !["stickers", "symbols"].includes(kind),
      classic: false,
      q: "",
      group: "",
      only: false,
    });
  const s = libraryState.get(kind);
  const key = (s.classic ? "classic-" : s.curated ? "select-" : "") + kind;
  if (!indexes.has(key)) indexes.set(key, api("catalogue?kind=" + key));
  const items = await indexes.get(key);
  if (!slot.isConnected) return;
  const groups = [...new Set(items.map((v) => v[2]))].sort();
  const sticker = kind === "stickers",
    symbols = kind === "symbols";
  slot.innerHTML =
    '<div class="collection">' +
    (!sticker && !symbols
      ? '<div class="switches flex edition">' +
        btn("selectedSet", null, "Individually specified designs", "Select", s.curated ? "active" : "") +
        btn(
          "sig",
          null,
          "Procedurally generated designs",
          "Studio",
          !s.classic && !s.curated ? "active" : "",
        ) +
        btn("legacy", null, "Earlier preset variations", "Classic", s.classic ? "active" : "") +
        "</div>"
      : "") +
    '<div class="flex picker"><div class="field">' +
    icon("Search") +
    input("searchLooks", s.q, "search", 'placeholder="Find a design or ID"') +
    "</div>" +
    (sticker ? "" : btn("myPresets", "FolderOpen", "My presets · Save, import or export")) +
    btn("savedLooks", "Star", "Show favorites", "", s.only ? "on" : "") +
    "</div>" +
    '<div class="flex shelf">' +
    select("family", option("", "All styles", s.group) + choices(groups, s.group)) +
    '<div class="spacer"></div>' +
    '<div class="flex pager">' +
    btn("backPage", "ChevronLeft", "Previous set") +
    select("page", "") +
    btn("nextPage", "ChevronRight", "Next set") +
    '</div></div><span class="muted" id="hitCount"></span></div><div id="cards" class="grid"></div>';
  const pref = (id) => kind + "/" + id;
  const container = $("cards");
  let matched = [],
    pages = 1;
  function page(n) {
    s.page = num(n, 0, pages - 1);
    $("page").value = s.page;
    $("backPage").disabled = s.page === 0;
    $("nextPage").disabled = s.page >= pages - 1;
    const view = matched.slice(24 * s.page, 24 * s.page + 24);
    const demo = kind === "templates" && !s.classic && !$("sceneOptions").hidden ? "scene" : kind;
    container.innerHTML = view
      .map(([id, label, group], i) => {
        const classic = s.classic;
        const preview =
          classic && kind === "transitions"
            ? '<canvas class="motionDemo" width="246" height="136"></canvas>'
            : '<img alt="" loading="lazy" src="' + url("/api/recipe-preview", { kind: demo, id }) + '">';
        return (
          '<div class="tile recipe" tabindex="0" data-recipe="' +
          i +
          '" data-design="' +
          id +
          '" title="' +
          esc(label) +
          " · #" +
          id +
          '">' +
          '<div class="picture preset">' +
          preview +
          "</div>" +
          '<div class="cut">' +
          esc(label.split(" · ")[0]) +
          "</div>" +
          '<div class="presetmeta cut">' +
          esc(classic ? label.split(" · ")[1] : group) +
          "</div>" +
          btn(
            "star" + i,
            "Star",
            "Save favorite",
            "",
            favorites.has(pref(id)) ? "favorite chosen" : "favorite",
          ) +
          "</div>"
        );
      })
      .join("");
    if (!view.length)
      container.innerHTML = hint(s.only ? "Star a design to save it here." : "No matching designs.");
    all("[data-recipe]", container).forEach((el, i) => {
      const [id] = view[i];
      const lookup = () => api("recipe?kind=" + kind + "&id=" + id);
      if (s.classic && kind === "transitions")
        lookup().then((it) => {
          if (el.isConnected) demoCut(el.querySelector("canvas"), it.props.transition);
        });
      else if (!sticker && (kind !== "effects" || s.curated))
        animateCard(el, (phase) => url("/api/recipe-preview", { kind: demo, id, phase }));
      el.onclick = async () => {
        const item = await lookup();
        await usePreset(item);
        if (el.isConnected) {
          all(".applied", container).forEach((x) => x.classList.remove("applied"));
          el.classList.add("applied");
        }
      };
      el.onkeydown = (e) => {
        if (e.key === "Enter" && e.target === el) el.click();
      };
      on("star" + i, async (e) => {
        e.stopPropagation();
        const k = pref(id);
        if (favorites.has(k)) favorites.delete(k);
        else favorites.add(k);
        e.currentTarget.classList.toggle("chosen", favorites.has(k));
        if (s.only) filter();
        await api("favorites", { items: [...favorites] });
      });
    });
  }
  function filter(n = 0) {
    const parts = s.q.toLowerCase().trim().replace(/^#/, "").split(/\s+/);
    matched = items.filter(
      ([id, name, group]) =>
        (!s.group || group === s.group) &&
        (!s.only || favorites.has(pref(id))) &&
        parts.every((w) => (name + " " + group + " " + id).toLowerCase().includes(w)),
    );
    pages = Math.max(1, Math.ceil(matched.length / 24));
    $("hitCount").textContent =
      matched.length +
      " " +
      (sticker
        ? "Fluent sticker"
        : symbols
          ? "Phosphor symbol"
          : s.classic
            ? "classic variant"
            : s.curated
              ? "Select design"
              : "generated design") +
      (matched.length === 1 ? "" : "s");
    $("page").setAttribute("aria-label", "Page");
    $("page").innerHTML = Array.from({ length: pages }, (_, i) =>
      option(i, i + 1 + " / " + pages, n),
    ).join("");
    page(n);
  }
  function move(n) {
    page(n);
    $("library").scrollTop = slot.offsetTop - slot.parentNode.offsetTop;
  }
  on("backPage", () => move(s.page - 1));
  on("nextPage", () => move(s.page + 1));
  $("page").onchange = (e) => move(+e.target.value);
  $("searchLooks").oninput = (e) => {
    s.q = e.target.value;
    filter();
  };
  $("family").onchange = (e) => {
    s.group = e.target.value;
    filter();
  };
  on("myPresets", () => personalLibrary(kind));
  on("savedLooks", () => {
    s.only = !s.only;
    $("savedLooks").classList.toggle("on", s.only);
    filter();
  });
  const edition = (classic, curated = false) => {
    Object.assign(s, { classic, curated, q: "", group: "", only: false, page: 0 });
    recipes(kind);
  };
  on("legacy", () => {
    if (kind === "templates") $("justTitle")?.click();
    edition(true);
  });
  on("sig", () => edition(false));
  on("selectedSet", () => edition(false, true));
  filter(s.page);
}
async function usePreset(it) {
  const { kind, props: q, name } = it;
  if (kind === "symbols") {
    const size = Math.round(Math.min(p.width, p.height) * 0.62);
    return addClip({ type: "shape", ...q, w: size, h: size }, "3D symbols", true);
  }
  if (kind === "captions" && it.id < 1536) {
    Object.assign(q, { cadence: null, padding: null, shadow: null, radius: null, align: null });
  }
  if (kind === "stickers") return addClip({ type: "shape", ...q }, "Stickers", true);
  if (kind === "templates" && !$("sceneOptions").hidden) return addScene(it);
  if (kind === "templates")
    return addClip({ type: "text", text: $("titleText").value || "Title", ...q }, "Titles", true);
  if (kind === "captions") {
    looks.captions = q;
    let c = selection.map(byId).filter((c) => c.type === "captions");
    if (!c.length) c = clips().filter((c) => c.type === "captions");
    if (!c.length) return say(name + " selected for your next captions.");
    await edit(c.map((c) => ({ op: "set", id: c.id, props: q })));
    choose([c[0].id]);
    seek(c[0].start + (c[0].words[0]?.t || 0) + 0.13);
    return;
  }
  const c = visual();
  if (!c) return say("Select a photo or video first.");
  const list = selection.map(byId).filter((c) => ["image", "video"].includes(c.type));
  await edit((list.length ? list : [c]).map((c) => ({ op: "set", id: c.id, props: q })));
  choose([c.id], false);
  if (kind === "transitions") seek(c.start + Math.min(q.transition.duration * 0.42, c.duration * 0.3));
  else if (time < c.start || time >= c.start + c.duration) seek(c.start + c.duration * 0.5);
  say(name + " applied");
}
async function captionClip(words, start) {
  if (!words.length) throw Error("No speech or subtitles found.");
  const duration = Math.max(...words.map((w) => w.d + w.t));
  await addClip(
    { type: "captions", words, start, duration, style: "pulse", ...(looks.captions || {}) },
    "Captions",
    true,
  );
  seek(start + words[0].t + 0.05);
}
async function transcribe() {
  const list = media.filter((m) => m.hasAudio || m.kind === "audio");
  if (!list.length) return say("Import a video or audio recording first.");
  modal("Auto captions", hint("Looking for speech engines and cached models…"));
  speech ??= await api("speech");
  if (!$("dialog").open) return;
  modal(
    "Auto captions",
    '<div class="stack">' +
      label(
        "Audio source",
        select("source", list.map((m) => option(m.src, clean(m.src), current()?.src)).join("")),
      ) +
      label(
        "Engine",
        select(
          "engine",
          speech.engines
            .map((e) => option(e.id, e.name + (e.installed ? "" : " · unavailable")))
            .join(""),
        ),
      ) +
      label("Model", select("model", "")) +
      label("Language code", input("language", "", "text", 'placeholder="Auto, en, hi, es…"')) +
      '<div class="hint" id="engineInfo"></div><label class="flex"><input type="checkbox" id="allow">Allow missing model download</label>' +
      btn("transcribe", "Mic", "Start", "Generate captions", "primary") +
      "</div>",
  );
  const models = () => {
    const e = speech.engines.find((x) => x.id === $("engine").value);
    $("model").innerHTML = e.models
      .map((m) =>
        option(
          m.id,
          m.name + (m.installed ? " · installed" : " · " + m.megabytes + " MB"),
          e.models.find((x) => x.installed)?.id,
        ),
      )
      .join("");
    $("engineInfo").textContent = e.installed ? e.about : e.setup;
  };
  models();
  $("engine").onchange = models;
  on("transcribe", async () => {
    const src = $("source").value,
      c =
        clips().find((c) => c.src === src && selection.includes(c.id)) ||
        clips().find((c) => c.src === src),
      file = state.file;
    const request = {
      src,
      model: $("model").value,
      engine: $("engine").value,
      language: $("language").value || null,
      allowDownload: $("allow").checked,
    };
    closeDialog();
    say("Transcribing on CPU. You can keep editing.", 150000);
    const v = await api("transcribe", request);
    let words = v.words,
      start = c?.start || 0;
    if (c) {
      const trim = c.trim || 0,
        speed = c.speed || 1;
      words = words
        .map((w) => ({ ...w, t: (w.t - trim) / speed, d: w.d / speed }))
        .filter((w) => w.t >= 0 && w.t < c.duration);
    }
    if (file !== state.file) return download(JSON.stringify(v), "transcript.json");
    await captionClip(words, start);
    say(words.length + " words placed on the timeline.");
  });
}
function demoCut(canvas, q) {
  const ctx = canvas.getContext("2d"),
    w = canvas.width,
    h = canvas.height;
  const a = ctx.createLinearGradient(0, 0, w, h),
    b = ctx.createLinearGradient(0, h, w, 0);
  a.addColorStop(0, "#a187ef");
  a.addColorStop(1, "#43245d");
  b.addColorStop(0, "#206d80");
  b.addColorStop(1, "#68d9c9");
  function shot(ink, letter, x, size = 1) {
    ctx.save();
    ctx.translate(x + w / 2, h / 2);
    ctx.scale(size, size);
    ctx.fillStyle = ink;
    ctx.fillRect(-w / 2, -h / 2, w, h);
    ctx.font = "600 56px Segoe UI";
    ctx.textAlign = "center";
    ctx.fillStyle = "#fff9";
    ctx.fillText(letter, 0, 18);
    ctx.restore();
  }
  function draw(t) {
    const k = q.type;
    ctx.save();
    ctx.fillStyle = "#10121b";
    ctx.fillRect(0, 0, w, h);
    if (k !== "dip" || t < 0.5) {
      if (k === "dip") ctx.globalAlpha = 1 - t * 2;
      shot(a, "A", k === "pushLeft" ? -t * w : k === "pushRight" ? t * w : 0);
    }
    ctx.beginPath();
    if (k === "iris") ctx.arc(w / 2, h / 2, (Math.hypot(w, h) * t) / 2, 0, Math.PI * 2);
    else if (k === "diamond") {
      ctx.moveTo(w / 2, h / 2 - h * t);
      ctx.lineTo(w / 2 + w * t, h / 2);
      ctx.lineTo(w / 2, h / 2 + h * t);
      ctx.lineTo(w / 2 - w * t, h / 2);
      ctx.closePath();
    } else if (k === "diagonal") {
      ctx.moveTo(0, 0);
      ctx.lineTo(w * t * 2, 0);
      ctx.lineTo(0, h * t * 2);
      ctx.closePath();
    } else if (k === "blinds") {
      for (let n = 0; n < 10; n++) ctx.rect(0, (h * n) / 10, w, (h * t) / 10);
    } else if (k.startsWith("wipe")) {
      const up = k === "wipeUp";
      ctx.rect(k === "wipeLeft" ? w * (1 - t) : 0, up ? h * (1 - t) : 0, up ? w : w * t, up ? h * t : h);
    } else ctx.rect(0, 0, w, h);
    ctx.clip();
    if (["zoom", "fade", "dip"].includes(k)) ctx.globalAlpha = k === "dip" ? Math.max(0, t * 2 - 1) : t;
    shot(
      b,
      "B",
      k === "pushLeft" ? w * (1 - t) : k === "pushRight" ? -w * (1 - t) : 0,
      k === "zoom" ? 1 + (1 - t) * 0.4 : 1,
    );
    ctx.restore();
  }
  const still = () => draw(q.type === "dip" ? 0.25 : q.type === "iris" ? 0.32 : 0.47);
  still();
  let anim;
  canvas.onpointerenter = () => {
    const start = performance.now();
    function tick() {
      const x = Math.min(1, (performance.now() - start) / (Math.max(0.5, q.duration) * 1000));
      const r = q.ease.includes("Quart") ? 4 : 3;
      const u =
        q.ease === "linear"
          ? x
          : q.ease === "inExpo"
            ? (2 ** (10 * x) - 1) / 1023
            : q.ease.includes("inOut")
              ? x < 0.5
                ? (x * 2) ** r / 2
                : 1 - ((1 - x) * 2) ** r / 2
              : q.ease.startsWith("out")
                ? 1 - (1 - x) ** r
                : x ** r;
      draw(u);
      if (x < 1 && canvas.isConnected) anim = requestAnimationFrame(tick);
    }
    tick();
  };
  canvas.onpointerleave = () => {
    cancelAnimationFrame(anim);
    still();
  };
}
function overlays() {
  const models = models3D,
    shapes = ["rect", "ellipse", "star", "polygon", "line"];
  const cards = (names) =>
    '<div class="grid">' +
    names
      .map(
        (s, i) =>
          '<button class="line model" data-shape="' +
          s +
          '">' +
          (models.includes(s)
            ? '<img loading="lazy" alt="" src="' + url("/api/object", { shape: s }) + '">'
            : icon(
                {
                  cube: "Layers",
                  gem: "Diamond",
                  prism: "Component",
                  pyramid: "Triangle",
                  rect: "Square",
                  ellipse: "Circle",
                  star: "Star",
                  polygon: "Shapes",
                  line: "Minus",
                }[s],
              )) +
          s +
          "</button>",
      )
      .join("") +
    "</div>";
  $("library").innerHTML =
    '<div class="stack">' +
    btn("placeImage", "ImagePlus", "Add overlay from media", "Picture in picture", "primary") +
    '<div class="flex switches edition">' +
    btn("objects", null, "3D objects", "Objects", "active") +
    btn("symbols", null, "Extruded Phosphor artwork", "Symbols") +
    btn("illustrations", null, "Sticker library", "Stickers") +
    "</div>" +
    '<div id="objectList" class="stack">' +
    pair(
      btn("solidType", "Type", "Add extruded lettering", "3D text", "line"),
      btn("meshUpload", "CloudUpload", "Import untextured Wavefront mesh", "OBJ", "line"),
    ) +
    '<input id="objFile" type="file" accept=".obj" hidden>' +
    "<h3>3D studio</h3>" +
    cards(models) +
    "<h3>Shapes</h3>" +
    cards(shapes) +
    btn("counter", "Timer", "Animated counter", "Counter", "line") +
    btn("chart", "ChartColumn", "Chart", "Chart", "line") +
    '</div><div id="recipes" hidden></div></div>';
  on("solidType", () => {
    const side = Math.round(Math.min(p.width * 0.81, p.height * 1.32));
    return addClip(
      {
        type: "shape",
        shape: "lettering",
        lettering: "MICA",
        typeface: "Arial Black",
        w: side,
        h: side,
        fill: "#c6aeff",
        finish: "pearl",
        thickness: 0.06,
        tilt: -14,
        yaw: -20,
      },
      "3D type",
      true,
    );
  });
  on("meshUpload", () => $("objFile").click());
  $("objFile").onchange = async (e) => {
    const f = e.target.files[0];
    e.target.value = "";
    if (!f) return;
    if (f.size > 2000000) return say("Choose a Wavefront OBJ under 2 MB.");
    const model = (await f.text())
      .split(/\r?\n/)
      .filter((l) => /^\s*(v|f)\s/.test(l))
      .join("\n");
    const size = Math.round(Math.min(p.width, p.height) * 0.62);
    await addClip(
      {
        type: "shape",
        shape: "mesh",
        model,
        name: f.name,
        w: size,
        h: size,
        fill: "#afa2ff",
        tilt: -16,
        yaw: 24,
        finish: "satin",
      },
      "3D model",
      true,
    );
  };
  on("objects", overlays);
  for (const id of ["symbols", "illustrations"])
    on(id, () => {
      $("objectList").hidden = true;
      $("recipes").hidden = false;
      $("objects").classList.remove("active");
      $("illustrations").classList.toggle("active", id === "illustrations");
      $("symbols").classList.toggle("active", id === "symbols");
      recipes(id === "symbols" ? "symbols" : "stickers");
    });
  all(".model img").forEach((img) => {
    const el = img.parentNode;
    animateCard(el, (phase) =>
      url("/api/object", { shape: el.dataset.shape, angle: Math.round(phase * 330 + 30) }),
    );
  });
  on("placeImage", () => {
    modal(
      "Choose a layer",
      '<div class="grid">' +
        media
          .filter((m) => m.kind !== "audio")
          .map(
            (m) =>
              '<div class="tile" data-layer="' +
              esc(m.src) +
              '"><div class="picture"><img loading="lazy" src="' +
              url("/api/thumb", { src: m.src }) +
              '"></div><div class="cut">' +
              esc(clean(m.src)) +
              "</div></div>",
          )
          .join("") +
        "</div>",
    );
    all("[data-layer]").forEach(
      (el) =>
        (el.onclick = async () => {
          await addMedia(
            media.find((m) => m.src === el.dataset.layer),
            time,
            null,
            true,
          );
          closeDialog();
        }),
    );
  });
  all("[data-shape]").forEach(
    (el) =>
      (el.onclick = () => {
        const shape = el.dataset.shape,
          size = Math.round(Math.min(p.width, p.height) * 0.47),
          solid = models.includes(shape);
        addClip(
          {
            type: "shape",
            shape,
            name: shape,
            w: size,
            h: size,
            fill: "#b9a2ff",
            enter: { type: "grow" },
            ...(solid
              ? {
                  tilt: shape === "torus" ? -34 : -18,
                  finish: "satin",
                  light: -125,
                  lens: 4.6,
                  depth: 1,
                  thickness: 0.105,
                  rim: 0,
                  typeface: "Arial Black",
                  mask: "off",
                  maskX: 0.5,
                  maskY: 0.5,
                  maskWidth: 0.7,
                  maskHeight: 0.7,
                  maskAngle: 0,
                  maskSoft: 0.04,
                  tolerance: 0.18,
                  despill: 0.55,
                  softness: 0.1,
                  mix: 1,
                  keys: {
                    yaw: [
                      { t: 0, v: 35 },
                      { t: 3, v: 395, ease: "linear" },
                    ],
                  },
                }
              : {}),
            ...(shape === "line" ? { stroke: "#ffffff", strokeWidth: 6 } : {}),
          },
          solid ? "3D solid" : "Shapes",
          true,
        );
      }),
  );
  on("counter", () =>
    addClip({ type: "number", from: 0, to: 100, suffix: "%", size: 110 }, "Counter", true),
  );
  on("chart", () =>
    addClip(
      {
        type: "chart",
        chart: "column",
        data: [22, 67, 42, 79, 48].map((value, i) => ({ label: String(i + 1), value })),
        enter: { type: "rise" },
      },
      "Chart",
      true,
    ),
  );
}
function grading() {
  if (tab !== "Color") return;
  const c = visual();
  if (!c) {
    $("library").innerHTML = hint("Select an image or video clip.");
    return;
  }
  const keys = ["brightness", "contrast", "saturation", "temperature", "vignette", "blur"];
  $("library").innerHTML =
    '<div class="stack"><h3 class="cut">' +
    esc(title(c)) +
    "</h3>" +
    keys
      .map(
        (k) =>
          '<div><div class="flex"><label>' +
          esc(k[0].toUpperCase() + k.slice(1)) +
          '</label><div class="spacer"></div><span class="monospace" id="v' +
          k +
          '">' +
          round(c[k] || 0, 2) +
          "</span></div>" +
          input(
            "grade" + k,
            c[k] || 0,
            "range",
            'min="' +
              (["blur", "vignette"].includes(k) ? 0 : -1) +
              '" max="' +
              (k === "blur" ? 30 : 1) +
              '" step="0.01"',
          ) +
          "</div>",
      )
      .join("") +
    btn("compareGrade", "Eye", "Hold to compare", "Hold for original", "line") +
    btn("resetGrade", "RotateCcw", "Reset grade", "Reset grade", "line") +
    btn("looks", "Palette", "Browse grades", "Browse looks", "line") +
    "</div>";
  gradeExtras(c);
  keys.forEach((k) => {
    let el = $("grade" + k);
    el.oninput = () => {
      pause();
      $("v" + k).textContent = el.value;
      audition(c, withKeys(c, { [k]: +el.value }));
    };
    el.onchange = () => {
      resetAudition(false);
      return set(c.id, withKeys(c, { [k]: +el.value }));
    };
    el.onpointercancel = () => resetAudition();
  });
  $("compareGrade").onpointerdown = (e) => {
    pause();
    e.preventDefault();
    const keep = Object.fromEntries(Object.entries(c.keys || {}).filter(([k]) => !keys.includes(k)));
    audition(c, {
      ...Object.fromEntries(keys.map((k) => [k, null])),
      effect: null,
      lut: null,
      optics: null,
      keys: keep,
    });
    moveUntilUp(
      () => {},
      () => resetAudition(),
    );
  };
  on("resetGrade", async () => {
    await set(c.id, Object.fromEntries(keys.map((k) => [k, null])));
    grading();
  });
  on("looks", () => panel("Effects"));
}

function inspect() {
  if (!p || sidebar === "ai") return;
  const c = current(),
    ins = $("inspector");
  if (!c) {
    ins.innerHTML =
      "<h2>Canvas</h2>" +
      hint(p.width + " × " + p.height + " · " + p.fps + " fps") +
      btn("canvasSettings", "Settings2", "Edit canvas", "Project settings", "line") +
      hint("Select a clip in the timeline to change its properties.");
    on("canvasSettings", () => settings(false));
    return;
  }
  const rev = state.rev,
    offset = ins.scrollTop;
  const defs = {
    x: "50%",
    y: c.type === "captions" ? "78%" : "50%",
    scale: 1,
    opacity: 1,
    rotation: 0,
    speed: 1,
    volume: 1,
    weight: 700,
    font: "Segoe UI",
    size: Math.round(Math.min(p.width, p.height) * 0.087),
    align: "center",
    lineHeight: 1.15,
    fill: "#ffffff",
    stroke: "#000000",
    highlight: "#b9a2ff",
    background: "transparent",
    fit: "cover",
    focusX: 0.5,
    focusY: 0.5,
    strength: 0.6,
    maxWords: 4,
    tilt: -22,
    yaw: 36,
    points: 5,
    light: -125,
    lens: 4.6,
    depth: 1,
    thickness: 0.105,
    rim: 0,
    typeface: "Arial Black",
    mask: "off",
    maskX: 0.5,
    maskY: 0.5,
    maskWidth: 0.7,
    maskHeight: 0.7,
    maskAngle: 0,
    maskSoft: 0.04,
    tolerance: 0.18,
    despill: 0.55,
    softness: 0.1,
    mix: 1,
    energy: 1,
    feather: 0.05,
    plate: "#141524",
  };
  if (c.type === "captions") {
    Object.assign(defs, schema.captionStyles.find((l) => l.id === (c.style || "pulse")) || {});
    defs.size = round(
      Math.min(p.width, p.height) *
        (c.style === "solo" ? 0.144 : ["film", "hush"].includes(c.style) ? 0.054 : 0.069),
      1,
    );
  }
  const get = (k) => c[k] ?? defs[k] ?? "";
  const control = (k, spec) => {
    const f = schema.fields.find((x) => x.name === k) || spec;
    if (!f || (f.on && !f.on.includes(c.type))) return "";
    const v = get(k),
      id = "prop_" + k,
      opts = ["font", "typeface"].includes(k)
        ? schema.fonts
        : k === "style"
          ? schema.captionStyles.map((s) => s.id)
          : f.options;
    const name =
      { w: "Width", h: "Height", x: "X", y: "Y", start: "Start · s", duration: "Length · s" }[k] ||
      k[0].toUpperCase() + k.slice(1).replace(/[A-Z]/g, (t) => " " + t.toLowerCase());
    let html;
    if (f.type === "move")
      html =
        select(id, option("", "Off", v?.type) + choices(opts, v?.type)) +
        input(
          "duration_" + k,
          v?.duration ?? 0.4,
          "number",
          'step=".05" min="0" title="Duration (seconds)"',
        ) +
        select("ease_" + k, choices(schema.eases, v?.ease || "out"));
    else if (opts) html = select(id, choices(opts, v));
    else if (f.type === "boolean")
      html = '<input type="checkbox" id="' + id + '" ' + (v ? "checked" : "") + ">";
    else if (k === "text" || k === "data")
      html =
        '<textarea id="' +
        id +
        '" rows="3">' +
        esc(k === "data" ? JSON.stringify(v) : v) +
        "</textarea>";
    else if (f.type === "paint")
      html =
        '<div class="flex">' +
        input("color_" + k, /^#[0-9a-f]{6}$/i.test(v) ? v : "#ffffff", "color") +
        input(id, v) +
        "</div>";
    else
      html = input(
        id,
        typeof v === "number" ? round(v, 4) : v,
        f.type === "number" ? "number" : "text",
        'step="any" ' + (f.min !== undefined ? 'min="' + f.min + '" max="' + f.max + '"' : ""),
      );
    return (
      '<div class="prop ' +
      (["text", "lettering", "typeface", "font"].includes(k) ||
      f.type === "paint" ||
      f.type === "move" ||
      k === "data"
        ? "span"
        : "") +
      '" data-key="' +
      k +
      '"><label title="' +
      esc(f.doc) +
      '" for="' +
      id +
      '">' +
      esc(name) +
      (c.keys?.[k] ? " ◇" : "") +
      "</label>" +
      html +
      "</div>"
    );
  };
  const sections = [
    ["Timing", ["start", "duration", "trim", "speed", "loop"]],
    [
      "Type",
      [
        "text",
        "font",
        "size",
        "weight",
        "italic",
        "align",
        "uppercase",
        "tracking",
        "lineHeight",
        "style",
        "cadence",
        "maxWords",
        "from",
        "to",
        "decimals",
        "prefix",
        "suffix",
      ],
    ],
    [
      "3D studio",
      [...models3D, "mesh", "symbol", "lettering"].includes(c.shape)
        ? [
            ...(c.shape === "lettering" ? ["lettering", "typeface"] : []),
            "finish",
            ["lettering", "symbol"].includes(c.shape) ? "thickness" : "depth",
            "fill",
            "light",
            "rim",
            "tilt",
            "yaw",
            "lens",
          ]
        : [],
    ],
    [
      "Design",
      c.design != null
        ? ["energy", "plate", "ornament"]
        : c.transition?.type === "matte"
          ? ["feather"]
          : [],
    ],
    ["Artwork", ["shape", "points", "path", "draw", "chart", "data"]],
    [
      "Appearance",
      [
        ...([...models3D, "mesh", "symbol", "lettering"].includes(c.shape) ? [] : ["fill"]),
        "highlight",
        "background",
        "padding",
        "stroke",
        "strokeWidth",
        "shadow",
        "radius",
      ],
    ],
    [
      "Transform",
      [
        "x",
        "y",
        "w",
        "h",
        "scale",
        "rotation",
        "opacity",
        "blend",
        "anchor",
        "fit",
        "focusX",
        "focusY",
        "flipX",
        "flipY",
      ],
    ],
    ["Mask", ["mask", "invert", "maskX", "maskY", "maskWidth", "maskHeight", "maskAngle", "maskSoft"]],
    ["Chroma key", ["keyColor", "tolerance", "softness", "despill"]],
    ["Sound", ["volume", "fadeIn", "fadeOut", "duck"]],
    ["Animation", ["enter", "exit", "transition"]],
    [
      "Grade",
      ["effect", "strength", "brightness", "contrast", "saturation", "temperature", "vignette", "blur"],
    ],
  ];
  const openSet = new Set(all("details[open]", ins).map((e) => e.dataset.name)),
    same = ins.dataset.id === c.id;
  ins.dataset.id = c.id;
  ins.innerHTML =
    '<div class="flex">' +
    icon(kindIcon[c.type]) +
    '<h2 class="cut">' +
    esc(title(c)) +
    '</h2><div class="spacer"></div>' +
    btn("del", "Trash2", "Delete clip") +
    "</div>" +
    (["image", "video"].includes(c.type)
      ? '<div class="flex editShortcuts">' +
        btn("quickMask", "Circle", "Shape mask", "Mask", "line") +
        btn("quickKey", "WandSparkles", "Chroma key", "Key", "line") +
        btn("quickColor", "Palette", "Grade", "Color", "line") +
        "</div>"
      : "") +
    ([...models3D, "mesh", "symbol", "lettering"].includes(c.shape)
      ? '<div class="surfaceBar">' +
        ["pearl", "gold", "copper", "chrome", "clay", "obsidian", "wire", "neon"]
          .map(
            (f) =>
              '<button class="ball ' +
              f +
              (c.finish === f ? " selected" : "") +
              '" title="' +
              f +
              '" aria-label="' +
              f +
              '" data-finish="' +
              f +
              '"></button>',
          )
          .join("") +
        "</div>" +
        '<div class="orbitHint">Shift-drag to orbit · Alt-drag to scale</div>'
      : "") +
    (c.optics != null || c.design != null || c.matte != null
      ? '<div class="activeDesign flex">' +
        icon("WandSparkles") +
        "<span>Studio " +
        (c.design != null
          ? "type #" + (c.design + 768)
          : [
              c.optics != null ? "FX #" + (c.optics + 768) : "",
              c.matte != null ? "Cut #" + (c.matte + 768) : "",
            ]
              .filter(Boolean)
              .join(" / ")) +
        '</span><div class="spacer"></div>' +
        btn("resetFx", "RotateCcw", "Clear Studio designs") +
        "</div>"
      : "") +
    (c.words
      ? btn("editWords", "Captions", "Edit transcript", "Edit words & timing", "line") +
        pair(
          btn("getSrt", "Download", "Save as SRT", "SRT", "line"),
          btn("getVtt", "Download", "Save as VTT", "VTT", "line"),
        )
      : "") +
    sections
      .sort(([a], [b]) => Number(a === "Timing") - Number(b === "Timing"))
      .map(([name, keys]) => {
        const content = keys
          .map((k) => control(k, ["start", "duration"].includes(k) ? { type: "number" } : null))
          .join("");
        const expanded = same
          ? openSet.has(name)
          : ["Type", "3D studio", "Design", "Sound"].includes(name) ||
            (name === "Timing" && c.type !== "shape") ||
            (name === "Mask" && c.mask && c.mask !== "off") ||
            (name === "Chroma key" && !!c.keyColor) ||
            (name === "Artwork" && !c.finish) ||
            (name === "Transform" && ["image", "video", "shape"].includes(c.type));
        return content
          ? '<details data-name="' +
              name +
              '" ' +
              (expanded ? "open" : "") +
              "><summary>" +
              name +
              '</summary><div class="pair">' +
              content +
              "</div></details>"
          : "";
      })
      .join("") +
    '<div id="keyEditor"></div>' +
    hint(
      "Changes save automatically. A diamond marks an animated value. Keyframes override fixed values.",
    );
  enhanceControls(c, ins);
  on("resetFx", () =>
    set(
      c.id,
      c.design != null
        ? { design: null, ornament: null, plate: null, energy: null }
        : { optics: null, matte: null, feather: null, ...(c.matte != null ? { transition: null } : {}) },
    ),
  );
  on("del", () => removeClips(false));
  on("editWords", () => editWords(c));
  on("getSrt", () => saveSubs(c, "srt"));
  on("getVtt", () => saveSubs(c, "vtt"));
  all(".prop", ins).forEach((box) => {
    const k = box.dataset.key,
      el = $("prop_" + k);
    const change = () => {
      let value =
        el.type === "checkbox"
          ? el.checked
          : el.type === "number"
            ? el.value === ""
              ? null
              : Number(el.value)
            : el.value;
      if ($("duration_" + k))
        value = el.value
          ? { type: el.value, duration: +$("duration_" + k).value, ease: $("ease_" + k).value }
          : null;
      if (k === "data") {
        try {
          value = JSON.parse(value);
        } catch {
          return say("Use a JSON array of labels and values.");
        }
      }
      if (["x", "y", "w", "h"].includes(k)) {
        if (value === "") value = null;
        else if (isFinite(+value)) value = +value;
      }
      const props = { [k]: k === "keyColor" && !value ? null : value };
      if (k === "style") {
        Object.assign(props, { design: null, ornament: null, plate: null, energy: null, cadence: null });
      }
      if (k === "transition" && value?.type !== "matte") {
        Object.assign(props, { matte: null, feather: null });
      }
      if (k === "effect") props.optics = null;
      if (k === "style")
        for (const name of [
          "fill",
          "stroke",
          "strokeWidth",
          "weight",
          "italic",
          "font",
          "tracking",
          "uppercase",
          "highlight",
          "background",
          "maxWords",
        ])
          props[name] = null;
      if (c.keys?.[k]) {
        props.keys = { ...c.keys };
        delete props.keys[k];
      }
      return edit([{ op: "set", id: c.id, props }], rev);
    };
    el.onchange = change;
    if ($("duration_" + k)) {
      $("duration_" + k).onchange = change;
      $("ease_" + k).onchange = change;
    }
    if ($("color_" + k))
      $("color_" + k).onchange = (e) => {
        el.value = e.target.value;
        change();
      };
  });
  const animated = schema.fields.filter((f) => f.on.includes(c.type) && f.animates);
  $("keyEditor").innerHTML =
    '<details data-name="Keys" ' +
    (openSet.has("Keys") ? "open" : "") +
    '><summary>Keyframes</summary><div class="stack">' +
    select(
      "keyField",
      choices(
        animated.map((f) => f.name),
        Object.keys(c.keys || {})[0] || "scale",
      ),
    ) +
    '<div id="points"></div>' +
    pair(
      label("Value", input("keyVal", "")),
      label("Easing", select("keyEase", choices(schema.eases, "inOut"))),
    ) +
    btn("saveKey", "DiamondPlus", "Add or replace at playhead", "Key at playhead", "line") +
    "</div></details>";
  function keyList() {
    const k = $("keyField").value;
    $("keyVal").value = get(k);
    $("points").innerHTML = (c.keys?.[k] || [])
      .map(
        (a, i) =>
          '<div class="flex"><button id="go' +
          i +
          '">' +
          icon("Diamond") +
          round(a.t) +
          "s · " +
          esc(a.v) +
          '</button><div class="spacer"></div>' +
          btn("rm" + i, "X", "Delete key") +
          "</div>",
      )
      .join("");
    (c.keys?.[k] || []).forEach((a, i) => {
      on("go" + i, () => {
        pause();
        seek(c.start + a.t);
        $("keyVal").value = a.v;
        $("keyEase").value = a.ease;
      });
      on("rm" + i, () => {
        const keys = structuredClone(c.keys);
        keys[k].splice(i, 1);
        if (!keys[k].length) delete keys[k];
        set(c.id, { keys });
      });
    });
  }
  $("keyField").onchange = keyList;
  keyList();
  on("saveKey", () => {
    const k = $("keyField").value,
      keys = structuredClone(c.keys || {}),
      t = round(num(time - c.start, 0, c.duration)),
      str = $("keyVal").value,
      v = str.endsWith("%") ? str : Number(str);
    keys[k] = [
      ...(keys[k] || []).filter((a) => Math.abs(a.t - t) > 0.0005),
      { t, v, ease: $("keyEase").value },
    ].sort((a, b) => a.t - b.t);
    set(c.id, { keys });
  });
  ins.scrollTop = same ? offset : 0;
}
async function saveSubs(c, format) {
  const words = c.words.map((w) => ({ ...w, t: w.t + c.start }));
  const v = await api("subtitles/export", { words, format });
  download(v.text, "transcript." + format);
}
function editWords(c) {
  const draft = structuredClone(c.words);
  let page = 0;
  modal(
    "Transcript",
    '<div class="stack">' +
      hint("Times are in seconds from the start of this clip.") +
      '<div id="wordlist"></div><div class="flex">' +
      btn("earlier", "ChevronLeft", "Earlier") +
      '<span id="wordpage"></span>' +
      btn("later", "ChevronRight", "Later") +
      '<div class="spacer"></div>' +
      btn("insertWord", "Plus", "Append word", "Word", "line") +
      "</div>" +
      btn("commitWords", "Check", "Save transcript", "Save captions", "primary") +
      "</div>",
  );
  function draw() {
    page = num(page, 0, Math.max(0, Math.ceil(draft.length / 12) - 1));
    $("wordpage").textContent = page + 1 + " / " + Math.ceil(draft.length / 12);
    $("wordlist").innerHTML =
      '<div class="wordrow hint"><span>Word</span><span>Start</span><span>Length</span></div>' +
      draft
        .slice(page * 12, page * 12 + 12)
        .map(
          (w, i) =>
            '<div class="wordrow">' +
            input("w" + i, w.w) +
            input("t" + i, round(w.t), "number", 'step=".01"') +
            input("d" + i, round(w.d), "number", 'step=".01"') +
            btn("erase" + i, "X", "Remove word") +
            "</div>",
        )
        .join("");
    draft.slice(page * 12, page * 12 + 12).forEach((w, i) => {
      for (const k of ["w", "t", "d"])
        $(k + i).oninput = (e) => (w[k] = k === "w" ? e.target.value : +e.target.value);
      on("erase" + i, () => {
        draft.splice(page * 12 + i, 1);
        draw();
      });
    });
  }
  draw();
  on("earlier", () => {
    page--;
    draw();
  });
  on("later", () => {
    page++;
    draw();
  });
  on("insertWord", () => {
    const prev = draft.at(-1);
    draft.push({ w: "word", t: prev ? round(prev.t + prev.d) : 0, d: 0.35 });
    page = Math.floor((draft.length - 1) / 12);
    draw();
  });
  on("commitWords", async () => {
    if (!draft.length) return say("Enter at least one word.");
    await set(c.id, { words: draft, duration: Math.max(c.duration, ...draft.map((w) => w.t + w.d)) });
    closeDialog();
  });
}
async function audioPanel() {
  $("library").innerHTML = hint("Loading sound library…");
  music ??= await api("music");
  if (tab !== "Audio") return;
  const items = (list, k) =>
    list
      .map(
        (i) =>
          '<button data-sound="' +
          k +
          '" data-id="' +
          esc(i.id) +
          '" class="sample line">' +
          icon(k === "music" ? "Music" : "AudioLines") +
          "<span>" +
          esc(i.name) +
          "<small>" +
          esc(i.about) +
          "</small></span>" +
          icon("Plus") +
          "</button>",
      )
      .join("");
  $("library").innerHTML =
    '<div class="stack">' +
    btn("narrate", "Mic", "Text to speech", "Voiceover", "primary") +
    "<h3>Original scores</h3>" +
    pair(
      label(
        "Seconds",
        input(
          "length",
          Math.min(1800, Math.max(5, Math.round(state.length - time))),
          "number",
          'min="1" max="1800"',
        ),
      ),
      label("BPM · 0 auto", input("bpm", 0, "number", 'min="0" max="200"')),
    ) +
    "<div>" +
    items(music.moods, "music") +
    "</div><h3>Sound effects</h3><div>" +
    items(music.effects, "effect") +
    "</div></div>";
  all("[data-sound]").forEach(
    (b) =>
      (b.onclick = async () => {
        b.disabled = true;
        const k = b.dataset.sound,
          id = b.dataset.id;
        try {
          const m = await api(k, {
            id,
            mood: id,
            seconds: +$("length").value,
            bpm: +$("bpm").value,
            seed: Math.floor(Math.random() * 100000),
          });
          media.unshift(m);
          mediaPreview(m);
        } finally {
          b.disabled = false;
        }
      }),
  );
  on("narrate", async () => {
    modal("Voiceover", hint("Loading voices…"));
    speech ??= await api("speech");
    if (!$("dialog").open) return;
    modal(
      "Voiceover",
      '<div class="stack">' +
        select("voice", speech.voices.map((v) => option(v.id, v.name)).join("")) +
        label("Rate", input("rate", 1, "number", 'min=".5" max="2" step=".1"')) +
        '<textarea id="words" rows="5" placeholder="Write the narration…"></textarea>' +
        btn("speak", "Mic", "Generate narration", "Generate voiceover", "primary") +
        "</div>",
    );
    on("speak", async () => {
      const m = await api("speak", {
        voice: $("voice").value,
        rate: +$("rate").value,
        text: $("words").value,
      });
      media.unshift(m);
      closeDialog();
      await addMedia(m, time, "Voice");
    });
  });
}
async function stockPanel() {
  providers ??= await api("stock/providers");
  if (tab !== "Stock") return;
  $("library").innerHTML =
    '<div class="stack">' +
    input("stockText", "mountains", "search", 'placeholder="Search stock…"') +
    select(
      "provider",
      providers.map((v) => option(v.id, v.name + (v.needsKey && !v.hasKey ? " · key" : ""))).join(""),
    ) +
    select("kind", "") +
    '<div class="hint" id="providerInfo"></div><label class="flex"><input type="checkbox" id="commercial">Commercial filter</label>' +
    btn("searchStock", "Search", "Search", "Search stock", "primary") +
    '<div id="results"></div></div>';
  const info = () => {
    const v = providers.find((v) => v.id === $("provider").value);
    $("kind").innerHTML = choices(v.kinds, "image");
    $("providerInfo").textContent = v.about;
    $("searchStock").disabled = v.needsKey && !v.hasKey;
  };
  info();
  $("provider").onchange = info;
  async function search(page) {
    const results = $("results");
    results.innerHTML = hint("Searching…");
    try {
      const data = await api("stock/search", {
        text: $("stockText").value,
        provider: $("provider").value,
        kind: $("kind").value,
        commercial: $("commercial").checked,
        page,
      });
      if (!results.isConnected) return;
      results.innerHTML =
        data.warnings.map(hint).join("") +
        (data.items.length ? "" : hint("No results. Try a different provider.")) +
        data.items
          .map(
            (m, i) =>
              '<button id="stock' +
              i +
              '" class="sample line">' +
              (m.thumb.startsWith("https://")
                ? '<img style="width:54px;height:44px;object-fit:cover;border-radius:5px" loading="lazy" src="' +
                  esc(m.thumb) +
                  '">'
                : icon("Music")) +
              '<span class="cut">' +
              esc(m.title) +
              "<small>" +
              esc(m.license) +
              "</small></span>" +
              icon("Download") +
              "</button>",
          )
          .join("") +
        (data.more ? btn("moreStock", "ChevronRight", "Next page", "Next page") : "");
      data.items.forEach((item, i) =>
        on("stock" + i, async (e) => {
          const b = e.currentTarget;
          b.disabled = true;
          try {
            const m = await api("stock/fetch", { item });
            media.unshift(m);
            mediaPreview(m);
          } finally {
            b.disabled = false;
          }
        }),
      );
      on("moreStock", () => search(page + 1));
    } catch (e) {
      results.innerHTML = hint(e.message);
    }
  }
  on("searchStock", () => search(1));
  $("stockText").onkeydown = (e) => {
    if (e.key === "Enter") search(1);
  };
}

function welcome() {
  $("agent").innerHTML = agents.map((v) => option(v.id, v.name + (v.ready ? "" : " · setup"))).join("");
  $("agent").onchange = () => {
    const v = agents.find((v) => v.id === $("agent").value);
    say(v.setup, 6500);
  };
  $("conversation").innerHTML =
    '<div id="welcome"><canvas id="orb" width="330" height="258"></canvas><h1>What should we edit?</h1>' +
    btn("suggest1", "Aperture", "Cinematic grade", "Give it a cinematic look", "suggest") +
    btn("suggest2", "Smartphone", "Make it vertical", "Reframe for vertical", "suggest") +
    btn("suggest3", "Music2", "Lower the music", "Lower the music", "suggest") +
    "</div>";
  const canvas = $("orb"),
    g = canvas.getContext("2d");
  g.translate(165, 129);
  for (let j = 0; j < 52; j++) {
    const t = j / 51;
    const grad = g.createLinearGradient(-110, -80, 100, 95);
    grad.addColorStop(0, "#84c8ff");
    grad.addColorStop(0.36, "#9679ff");
    grad.addColorStop(0.76, "#e9a8ff");
    grad.addColorStop(1, "#94c7ff");
    g.beginPath();
    for (let i = 0; i <= 200; i++) {
      const a = (i / 200) * Math.PI * 2,
        r = 82 + 20 * Math.cos(3 * a + 4 * t) + 8 * Math.sin(a * 2 - 9 * t),
        x = r * Math.cos(a),
        y = r * Math.sin(a);
      const u = x * 0.96 + Math.sin(a * 2 + t * 5) * 16,
        v = y * (0.38 + 0.65 * t) + 28 * Math.sin(a + t * 4);
      if (i) g.lineTo(u, v);
      else g.moveTo(u, v);
    }
    g.globalAlpha = 0.35 + 0.32 * t;
    g.strokeStyle = grad;
    g.lineWidth = 1.65;
    g.stroke();
  }
  all(".suggest").forEach((b) => {
    b.innerHTML += icon("ArrowUpRight");
    b.onclick = () => chat(b.title);
  });
}
function bubble(html, type = "") {
  $("welcome")?.remove();
  let el = document.createElement("div");
  el.className = "bubble " + type;
  el.innerHTML = html;
  $("conversation").append(el);
  $("conversation").scrollTop = $("conversation").scrollHeight;
  return el;
}
async function chat(message, skill = null) {
  const text = message || $("prompt").value.trim();
  if (!text) return;
  show("ai");
  const agent = agents.find((a) => a.id === $("agent").value);
  if (!skill && !agent.ready) return say(agent.setup, 9000);
  const rev = state.rev;
  const req = { rev, t: round(time), selection, ...(skill || { text, agent: agent.id }) };
  $("prompt").value = "";
  $("send").disabled = true;
  bubble(esc(text), "me");
  const out = bubble("Preparing edits…");
  try {
    const proposal = await api(skill ? "skills/run" : "chat", req);
    out.innerHTML =
      "<h3>" +
      esc(proposal.label) +
      "</h3>" +
      esc(proposal.text) +
      "<details><summary>" +
      proposal.ops.length +
      " changes</summary><pre>" +
      esc(JSON.stringify(proposal.ops, null, 2)) +
      '</pre></details><div class="flex"><button class="primary">Apply</button><button>Discard</button></div>';
    const [accept, reject] = all("button", out);
    reject.onclick = () => {
      out.textContent = "Discarded.";
    };
    accept.onclick = async () => {
      await edit(proposal.ops, rev);
      out.innerHTML = icon("Check") + " Applied · " + esc(proposal.label) + "<button>Undo</button>";
      const applied = state.rev;
      out.querySelector("button").onclick = async () => {
        await mutate("undo", {}, applied);
        out.textContent = "Undone.";
      };
    };
  } catch (e) {
    out.textContent = e.message;
  } finally {
    $("send").disabled = false;
    $("conversation").scrollTop = $("conversation").scrollHeight;
  }
}
function skillsPanel() {
  $("library").innerHTML = skills
    .map(
      (s) =>
        '<button id="skill' +
        s.id +
        '" class="sample line">' +
        icon("Sparkles") +
        "<span>" +
        esc(s.name) +
        "<small>" +
        esc(s.about) +
        "</small></span>" +
        icon("ChevronRight") +
        "</button>",
    )
    .join("");
  for (const s of skills)
    on("skill" + s.id, () => {
      if (!s.args.length) return chat(s.name, { id: s.id, args: {} });
      modal(
        s.name,
        '<div class="stack">' +
          hint(s.about) +
          s.args
            .map((a) =>
              label(
                a.doc,
                input("arg" + a.name, a.default, a.type === "number" ? "number" : "text", 'step="any"'),
              ),
            )
            .join("") +
          btn("proposal", "WandSparkles", "Review change", "Review edits", "primary") +
          "</div>",
      );
      on("proposal", () => {
        const args = Object.fromEntries(
          s.args.map((a) => [
            a.name,
            a.type === "number" ? +$("arg" + a.name).value : $("arg" + a.name).value,
          ]),
        );
        closeDialog();
        chat(s.name, { id: s.id, args });
      });
    });
}
function download(text, name) {
  const link = document.createElement("a"),
    blob = URL.createObjectURL(new Blob([text], { type: "text/plain;charset=utf-8" }));
  link.href = blob;
  link.download = name;
  link.click();
  setTimeout(() => URL.revokeObjectURL(blob), 5000);
}
function downloadProject() {
  download(JSON.stringify(p, null, 2), p.name + ".mica.json");
}
async function projects() {
  const list = await api("projects");
  modal(
    "Projects",
    '<div class="stack">' +
      pair(
        btn("create", "Plus", "New", "New project", "primary"),
        btn("settings", "Settings", "Settings", "Settings", "line"),
      ) +
      list
        .map((s, i) =>
          btn(
            "proj" + i,
            s.file === state.file ? "Check" : "Film",
            s.name,
            s.name + "  ·  " + clock(s.seconds, false),
            "line wide",
          ),
        )
        .join("") +
      "<hr>" +
      pair(
        btn("saveAs", "FileDown", "Save", "Save JSON", "line"),
        btn("loadJson", "FolderOpen", "Open JSON", "Open JSON", "line"),
      ) +
      btn("credits", "FileText", "Save credits", "Download media credits", "line") +
      hint("Projects reference the shared media folder. Autosaved to " + state.path) +
      "</div>",
  );
  list.forEach((s, i) =>
    on("proj" + i, async () => {
      await mutate("open", { file: s.file });
      closeDialog();
    }),
  );
  on("create", () => settings(true));
  on("settings", () => settings(false));
  on("saveAs", downloadProject);
  on("loadJson", () => $("projectFile").click());
  on("credits", async () => download((await api("credits")).text, p.name + " credits.txt"));
}
function settings(fresh) {
  modal(
    fresh ? "New project" : "Project settings",
    '<div class="stack">' +
      label("Name", input("name", fresh ? "Untitled" : p.name)) +
      label(
        "Format",
        select(
          "formatList",
          option("", "Custom") +
            choices(
              [
                "1920 × 1080",
                "1280 × 720",
                "1080 × 1920",
                "720 × 1280",
                "1080 × 1080",
                "1080 × 1350",
                "3840 × 2160",
              ],
              fresh ? "1280 × 720" : p.width + " × " + p.height,
            ),
        ),
      ) +
      pair(
        label("Width", input("width", fresh ? 1280 : p.width, "number", 'step="2"')),
        label("Height", input("height", fresh ? 720 : p.height, "number", 'step="2"')),
      ) +
      pair(
        label("Frame rate", input("fps", fresh ? 24 : p.fps, "number", 'step="any"')),
        label("Background", input("bg", fresh ? "#101116" : p.background)),
      ) +
      btn("confirm", "Check", "Confirm", fresh ? "Create project" : "Save changes", "primary") +
      "</div>",
  );
  $("formatList").onchange = (e) => {
    if (e.target.value) [$("width").value, $("height").value] = e.target.value.split(" × ");
  };
  on("confirm", async () => {
    let props = {
      name: $("name").value.trim() || "Untitled",
      width: +$("width").value,
      height: +$("height").value,
      fps: +$("fps").value,
      background: $("bg").value,
    };
    if (fresh) await mutate("new", props);
    else await setProject(props);
    closeDialog();
  });
}
let exportState = null;
function exportMenu() {
  pause();
  if (exportState?.status === "done") return exportDone(exportState);
  if (exportState?.status === "running") return exportBusy();
  modal(
    "Export video",
    '<div class="stack">' +
      hint(
        p.name + " · " + p.width + " × " + p.height + " · " + p.fps + " fps · " + clock(state.length),
      ) +
      label(
        "Format",
        select(
          "ext",
          option("mp4", "MP4 · H.264") +
            option("webm", "WebM · VP9") +
            option("mov", "MOV · ProRes") +
            option("gif", "Animated GIF") +
            option("wav", "Audio only · WAV") +
            option("png", "Current frame · PNG"),
        ),
      ) +
      label(
        "Span",
        select(
          "renderSpan",
          option("all", "Entire timeline") +
            (loopIn != null || loopOut != null
              ? option("range", "In to Out · " + clock(getRange()[1] - getRange()[0]))
              : "") +
            (current() ? option("selection", "Selected clip time · " + clock(current().duration)) : ""),
        ),
      ) +
      label("Quality", select("qualityOut", choices(["draft", "standard", "high"], "standard"))) +
      label(
        "Size",
        select(
          "scale",
          option(1, "Full resolution") +
            option(0.5, "Half resolution") +
            option(0.25, "Quarter resolution"),
        ),
      ) +
      btn("render", "Upload", "Render", "Export", "primary") +
      "</div>",
  );
  $("ext").onchange = () => {
    const fmt = $("ext").value;
    $("qualityOut").disabled = ["png", "wav"].includes(fmt);
    $("scale").disabled = fmt === "wav";
    $("renderSpan").disabled = fmt === "png";
  };
  on("render", async () => {
    let span;
    if ($("ext").value === "png") {
      const a = num(Math.floor(time * p.fps) / p.fps, 0, Math.max(0, state.length - 1 / p.fps));
      span = [a, Math.min(state.length, a + 1 / p.fps)];
    } else if ($("renderSpan").value === "range") span = getRange();
    else if ($("renderSpan").value === "selection" && current())
      span = [current().start, Math.min(state.length, current().start + current().duration)];
    const request = {
      ...(span ? { start: span[0], end: span[1] } : {}),
      format: $("ext").value,
      preset: $("qualityOut").value,
      scale: +$("scale").value,
      rev: state.rev,
    };
    exportState = { status: "running" };
    exportBusy();
    const timer = setInterval(async () => {
      const n = await api("progress");
      if ($("progress")) $("progress").value = n;
      $("export").textContent = n + "%";
    }, 650);
    try {
      const v = await api("export", request);
      exportState = { status: "done", ...v };
      if ($("progress")) exportDone(exportState);
      else say("Export finished. Select Export to download.");
    } catch (e) {
      exportState = null;
      if ($("progress")) exportMenu();
      say(e.message, 9000);
    } finally {
      clearInterval(timer);
      $("export").innerHTML = icon("Upload") + " Export";
    }
  });
}
function exportBusy() {
  modal(
    "Rendering on CPU",
    '<progress id="progress" value="0" max="100"></progress>' +
      hint(
        "You can close this panel and keep editing. The export uses the timeline as it was when you started.",
      ),
  );
}
function exportDone(v) {
  modal(
    "Export complete",
    "<p>" +
      (v.src.endsWith(".wav") ? "Stereo WAV" : esc(v.info.width) + " × " + esc(v.info.height)) +
      " · " +
      clock(v.seconds) +
      " · " +
      round(v.bytes / 1048576, 2) +
      ' MB</p><p class="hint" style="user-select:text">' +
      esc(v.file) +
      '</p><a class="primary" download href="' +
      url("/export", { src: v.src }) +
      '">' +
      icon("Download") +
      "Download copy</a>" +
      btn("another", "RefreshCw", "Export again", "Another export", "wide"),
  );
  on("another", () => {
    exportState = null;
    exportMenu();
  });
  $("close").onclick = () => {
    exportState = null;
    closeDialog();
  };
}

let pickerClip = null;
function stopPicking() {
  pickerClip = null;
  $("preview").style.cursor = "";
  delete $("screen").dataset.pos;
}
function enhanceControls(c, ins) {
  if (pickerClip && pickerClip !== c.id) stopPicking();
  const mediaClip = ["video", "image"].includes(c.type);
  const section = (name) => ins.querySelector('details[data-name="' + name + '"]');
  function open(name) {
    const d = section(name);
    if (!d) return;
    d.open = true;
    d.scrollIntoView({ block: "nearest" });
  }
  on("quickKey", () => open("Chroma key"));
  on("quickMask", () => open("Mask"));
  on("quickColor", () => panel("Color"));
  for (const el of all("[data-finish]", ins)) {
    el.onmouseenter = () => {
      if (!playing) audition(c, { finish: el.dataset.finish });
    };
    el.onmouseleave = () => resetAudition();
    el.onclick = () => {
      resetAudition(false);
      return set(c.id, { finish: el.dataset.finish });
    };
  }
  if (mediaClip) {
    section("Chroma key")
      .querySelector("summary")
      .insertAdjacentHTML(
        "afterend",
        '<div class="flex editShortcuts">' +
          btn("sampleKey", "WandSparkles", "Select a pixel in the viewer", "Sample", "line") +
          btn("greenKey", null, "Remove green", "Green", "line") +
          btn("removeKey", "RotateCcw", "Disable key", "", "line") +
          "</div>",
      );
    on("sampleKey", () => {
      pause();
      pickerClip = c.id;
      $("preview").style.cursor = "crosshair";
      $("screen").dataset.pos = "Pick a color · Esc to cancel";
    });
    on("greenKey", () => set(c.id, { keyColor: "#00ff00" }));
    on("removeKey", () => set(c.id, { keyColor: null }));
    section("Mask")
      .querySelector("summary")
      .insertAdjacentHTML(
        "afterend",
        '<div class="shapePicker">' +
          [
            ["circle", "●"],
            ["rectangle", "▰"],
            ["diamond", "◆"],
            ["split", "◐"],
            ["stripe", "▬"],
            ["star", "★"],
            ["heart", "♥"],
            ["off", "×"],
          ]
            .map(
              ([v, label]) =>
                '<button title="' +
                v +
                '" aria-label="Mask ' +
                v +
                '" data-mask="' +
                v +
                '" class="' +
                ((c.mask || "off") === v ? "on" : "") +
                '">' +
                label +
                "</button>",
            )
            .join("") +
          "</div>",
      );
    all("[data-mask]", ins).forEach((el) => {
      el.onclick = () => set(c.id, { mask: el.dataset.mask });
    });
  } else if (section("3D studio")) {
    section("3D studio").insertAdjacentHTML(
      "beforeend",
      '<div class="flex editShortcuts">' +
        btn("spin3", "RotateCcw", "Set yaw keys for one complete turn", "Turntable", "line") +
        btn("dolly3", "Maximize", "Animate the lens from far to near", "Dolly", "line") +
        btn("front3", null, "Front view without orbit keys", "Front", "line") +
        "</div>",
    );
    const animate = (name, a, b, ease) =>
      set(c.id, {
        keys: {
          ...c.keys,
          [name]: [
            { t: 0, v: a, ease: "linear" },
            { t: c.duration, v: b, ease },
          ],
        },
      });
    on("spin3", () => {
      const from = num(valueAt(c, "yaw", 36), -3600, 3240);
      return animate("yaw", from, from + 360, "linear");
    });
    on("dolly3", () => animate("lens", 13, 2.45, "inOut"));
    on("front3", () => {
      let keys = { ...c.keys };
      delete keys.yaw;
      delete keys.tilt;
      return set(c.id, { keys, tilt: 0, yaw: 0 });
    });
  }
  const ranges = {
    thickness: [0.01, 0.6],
    rim: [0, 2],
    light: [-360, 360, 1],
    lens: [2, 18],
    yaw: [-180, 180, 1],
    tilt: [-180, 180, 1],
    depth: [0.05, 3],
    maskX: [0, 1],
    maskY: [0, 1],
    maskWidth: [0.01, 2],
    maskHeight: [0.01, 2],
    maskAngle: [-180, 180, 1],
    maskSoft: [0, 1],
    softness: [0, 1],
    despill: [0, 1],
    tolerance: [0, 1],
    strength: [0, 1],
  };
  for (const [k, [min, max, step]] of Object.entries(ranges)) {
    const el = $("prop_" + k);
    if (!el) continue;
    const start = round(valueAt(c, k, +el.value), 3);
    el.value = start;
    el.insertAdjacentHTML(
      "afterend",
      input(
        "slide_" + k,
        start,
        "range",
        'aria-label="' +
          k +
          ' slider" min="' +
          min +
          '" max="' +
          max +
          '" step="' +
          (step || 0.01) +
          '"',
      ),
    );
    const range = $("slide_" + k);
    range.oninput = () => {
      pause();
      el.value = range.value;
      audition(c, withKeys(c, { [k]: +range.value }));
    };
    range.onchange = () => {
      resetAudition(false);
      return set(c.id, withKeys(c, { [k]: +range.value }));
    };
    range.onpointercancel = () => {
      resetAudition();
      range.value = el.value = start;
    };
  }
}

function scope() {
  const graph = $("rgbScope");
  if (!graph) return;
  const source = $("preview");
  const temp = document.createElement("canvas");
  temp.width = 180;
  temp.height = 96;
  const ctx = temp.getContext("2d");
  ctx.drawImage(source, 0, 0, 180, 96);
  const rgba = ctx.getImageData(0, 0, 180, 96).data;
  const g = graph.getContext("2d"),
    bins = [new Uint16Array(256), new Uint16Array(256), new Uint16Array(256)];
  g.clearRect(0, 0, 512, 128);
  g.fillStyle = "#ffffff15";
  for (let i = 1; i <= 3; i++) {
    g.fillRect(i * 128, 0, 1, 128);
    g.fillRect(0, i * 32, 512, 1);
  }
  for (let i = 0; i < rgba.length; i += 4) for (let j = 0; j < 3; j++) bins[j][rgba[i + j]]++;
  g.globalCompositeOperation = "screen";
  const peak = Math.log1p(Math.max(...bins.flatMap((b) => Array.from(b)))) || 1;
  bins.forEach((b, j) => {
    const color = ["#ff535e", "#3edda4", "#467dff"][j];
    g.fillStyle = color + "87";
    g.strokeStyle = color;
    g.beginPath();
    g.moveTo(0, 128);
    b.forEach((n, i) => g.lineTo(i * 2, 128 - (118 * Math.log1p(n)) / peak));
    g.lineTo(512, 128);
    g.fill();
    g.stroke();
  });
}
async function browseProfiles(c) {
  const list = await api("profiles");
  const packages = [...new Set(list.map((item) => item[1]))].sort();
  let page = 0;
  modal(
    "G’MIC color profiles",
    '<div class="stack"><div class="flex">' +
      input("findProfile", "", "search", 'placeholder="Search 755 profiles"') +
      select("colorPack", option("", "All collections", "") + choices(packages, "")) +
      '</div><div id="profileResults" class="grid"></div><div class="flex">' +
      btn("earlierProfile", "ChevronLeft", "Previous page") +
      '<span id="profileCount"></span><div class="spacer"></div>' +
      btn("laterProfile", "ChevronRight", "Next page") +
      "</div>" +
      hint(
        "Thumbnails load from gmic.eu. Choose a profile to download its table and embed it in this project. Some packs include related film variants.",
      ) +
      '<a href="https://gmic.eu/color_presets/" rel="noopener noreferrer" target="_blank">G’MIC artist credits and source files ↗</a></div>',
  );
  const render = () => {
    const matches = list
      .map(([name, group, path], id) => ({ name, group, path, id }))
      .filter(
        (it) =>
          (!$("colorPack").value || it.group === $("colorPack").value) &&
          (it.name + " " + it.group).toLowerCase().includes($("findProfile").value.trim().toLowerCase()),
      );
    const last = Math.max(0, Math.ceil(matches.length / 12) - 1);
    page = num(page, 0, last);
    $("profileCount").textContent = matches.length + " profiles · " + (page + 1) + " / " + (last + 1);
    $("earlierProfile").disabled = !page;
    $("laterProfile").disabled = page === last;
    $("profileResults").innerHTML = matches
      .slice(12 * page, 12 * page + 12)
      .map(
        ({ name, group, path, id }) =>
          '<button class="tile" data-profile="' +
          id +
          '"><img referrerpolicy="no-referrer" loading="lazy" alt="" src="https://gmic.eu/color_presets/' +
          path.replace("/clut/", "/sample_1/thumb_") +
          '.jpg"><span class="cut">' +
          esc(name) +
          '</span><small class="cut">' +
          esc(group) +
          "</small></button>",
      )
      .join("");
    all("[data-profile]").forEach(
      (el) =>
        (el.onclick = async () => {
          if ($("profileResults").inert) return;
          const slot = $("profileResults");
          slot.inert = true;
          try {
            say("Loading profile…");
            const v = await api("profile", { id: +el.dataset.profile });
            if (!slot.isConnected) return;
            await set(c.id, v);
            closeDialog();
            say(v.lutName);
          } finally {
            slot.inert = false;
          }
        }),
    );
  };
  $("colorPack").onchange = $("findProfile").oninput = () => {
    page = 0;
    render();
  };
  on("earlierProfile", () => {
    page--;
    render();
  });
  on("laterProfile", () => {
    page++;
    render();
  });
  render();
}
function gradeExtras(c) {
  $("library")
    .querySelector(".stack")
    .insertAdjacentHTML(
      "afterbegin",
      '<div class="scopeBox"><div class="flex"><b>RGB histogram</b><span>Full frame</span></div><canvas id="rgbScope" width="512" height="128"></canvas></div>' +
        pair(
          btn("gmic", "Palette", "Open the online G’MIC catalog", "G’MIC", "line"),
          btn("cube", "Upload", "Import 3D .cube file", ".cube", "line"),
        ) +
        '<input type="file" id="lutFile" accept=".cube" hidden>' +
        (c.lut
          ? '<div class="activeDesign flex"><span class="cut">' +
            esc(c.lutName || "3D LUT") +
            "</span>" +
            btn("clearLut", "X", "Clear LUT") +
            "</div><label>LUT intensity" +
            input("lutMix", c.mix ?? 1, "range", 'min="0" max="1" step="0.01"') +
            "</label>"
          : ""),
    );
  on("gmic", () => browseProfiles(c));
  on("cube", () => $("lutFile").click());
  $("lutFile").onchange = async (e) => {
    const f = e.target.files[0];
    e.target.value = "";
    if (!f) return;
    if (f.size > 13 * 1024 * 1024) return say("Choose a .cube file under 13 MB.");
    const props = await api("profile", { cube: await f.text() });
    await set(c.id, { ...props, lutName: f.name });
  };
  if (c.lut) {
    on("clearLut", () => set(c.id, { lut: null, lutName: null, mix: null }));
    $("lutMix").oninput = (e) => {
      pause();
      audition(c, withKeys(c, { mix: +e.target.value }));
    };
    $("lutMix").onchange = (e) => {
      resetAudition(false);
      return set(c.id, withKeys(c, { mix: +e.target.value }));
    };
  }
  scope();
}

function editTarget() {
  const c = current() || activeVisual();
  if (!c) throw Error("Select a clip in the timeline.");
  if (trackOf(c.id).locked) throw Error("Unlock this track first.");
  return c;
}
function trackEditMenu() {
  const rows = [
    ["start", "Trim start to playhead", "Q", () => trimToHead(true)],
    ["end", "Trim end to playhead", "W", () => trimToHead(false)],
    ["earlier", "Roll cut left one frame", "[", () => roll(-1)],
    ["later", "Roll cut right one frame", "]", () => roll(1)],
    ["gaps", "Close gaps on track", "G", closeGaps],
    ["after", "Select from this clip", "A", selectLater],
    ["style", "Copy style", "Ctrl Shift C", () => copyStyle(editTarget())],
    ["apply", "Paste style", "Ctrl Shift V", pasteStyle],
  ];
  modal(
    "Timeline tools",
    '<div class="stack">' +
      rows
        .map(
          ([id, title, k]) =>
            '<button class="line" id="op_' +
            id +
            '">' +
            title +
            '<div class="spacer"></div><kbd>' +
            k +
            "</kbd></button>",
        )
        .join("") +
      "</div>" +
      hint(
        "Roll changes the nearest shared cut on the selected track. J, K and L shuttle in reverse, pause and play forward.",
      ),
  );
  rows.forEach(([id, , , fn]) =>
    on("op_" + id, async () => {
      closeDialog();
      await fn();
    }),
  );
}
function trimToHead(left) {
  const c = editTarget();
  pause();
  if (time <= c.start || time >= c.start + c.duration) return say("Place the playhead inside the clip.");
  return edit([
    { op: "trim", id: c.id, start: left ? time : c.start, end: left ? c.start + c.duration : time },
  ]);
}
function selectLater() {
  const c = editTarget();
  choose(
    trackOf(c.id)
      .clips.filter((k) => k.start >= c.start)
      .map((k) => k.id),
    false,
  );
}
function closeGaps() {
  const c = editTarget(),
    ordered = [...trackOf(c.id).clips].sort((a, b) => a.start - b.start),
    ops = [];
  let end = ordered[0].start;
  for (const item of ordered) {
    if (item.start < end - 0.0001) return say("Resolve overlapping clips before closing gaps.");
    if (item.start > end + 0.0001) ops.push({ op: "move", id: item.id, start: round(end, 6) });
    end += item.duration;
  }
  if (!ops.length) return say("This track has no gaps.");
  pause();
  return edit(ops);
}
async function roll(dir) {
  const c = editTarget(),
    ordered = [...trackOf(c.id).clips].sort((a, b) => a.start - b.start);
  let best;
  for (let i = 1; i < ordered.length; i++) {
    const a = ordered[i - 1],
      b = ordered[i];
    if (Math.abs(a.start + a.duration - b.start) > 0.0002) continue;
    if (!best || Math.abs(b.start - time) < Math.abs(best[1].start - time)) best = [a, b];
  }
  if (!best) return say("Roll needs two touching clips on this track.");
  const [a, b] = best,
    at = round(b.start + dir / p.fps, 6);
  if (at - a.start < 1 / p.fps - 1e-5 || b.start + b.duration - at < 1 / p.fps - 1e-5)
    return say("Keep at least one frame on both sides.");
  const source = media.find((m) => m.src === a.src);
  if (
    source?.duration &&
    !a.loop &&
    a.type !== "image" &&
    (a.trim || 0) + (at - a.start) * (a.speed || 1) > source.duration + 1e-4
  )
    return say("No extra source frames at this cut.");
  pause();
  await edit([
    { op: "trim", id: a.id, start: a.start, end: at },
    { op: "trim", id: b.id, start: at, end: b.start + b.duration },
  ]);
  seek(at);
  reveal();
}
let handles = false;
function toggleHandles() {
  handles = !handles;
  $("handles").classList.toggle("on", handles);
  updateHandles();
  if (handles && !$("frameHandles"))
    say("Select a visible clip at the playhead to show transform handles.");
}
function updateHandles() {
  $("frameHandles")?.remove();
  const c = current();
  if (
    playing ||
    !handles ||
    !c ||
    c.type === "audio" ||
    time < c.start ||
    time >= c.start + c.duration ||
    trackOf(c.id).locked
  )
    return;
  const isText = ["text", "captions", "number"].includes(c.type);
  const shape = c.type === "shape";
  const sx = $("preview").clientWidth / p.width,
    sy = $("preview").clientHeight / p.height;
  const scale0 = valueAt(c, "scale", 1);
  const width = valueAt(c, "w", p.width * (isText ? 0.91 : shape ? 0.4 : 1), p.width) * sx * scale0;
  const height =
    valueAt(
      c,
      "h",
      isText ? (c.size || p.height * 0.087) * 1.45 : p.height * (shape ? 0.25 : 1),
      p.height,
    ) *
    sy *
    scale0;
  const angle = valueAt(c, "rotation", 0),
    x = valueAt(c, "x", p.width * 0.5, p.width) * sx,
    y = valueAt(c, "y", p.height * (c.type === "captions" ? 0.78 : 0.5), p.height) * sy;
  const anchor = (c.anchor || "center").toLowerCase(),
    ax = anchor.includes("left") ? 0 : anchor.includes("right") ? 1 : 0.5,
    ay = anchor.includes("top") ? 0 : anchor.includes("bottom") ? 1 : 0.5;
  const box = document.createElement("div");
  box.id = "frameHandles";
  const place = (size, rot) => {
    const shrink =
      shape && ["lettering", "symbol"].includes(c.shape) ? (c.shape === "lettering" ? 0.38 : 0.8) : 1;
    const w = Math.min(width * size, $("screen").clientWidth * 0.97),
      h = Math.min(height * size * shrink, $("screen").clientHeight * 0.94);
    Object.assign(box.style, {
      width: w + "px",
      height: h + "px",
      left: x - w * ax + "px",
      top: y - h * ay + "px",
      transform: "rotate(" + rot + "deg)",
      transformOrigin: ax * 100 + "% " + ay * 100 + "%",
    });
  };
  place(1, angle);
  for (let j = 0; j < 5; j++) {
    const dot = document.createElement("span");
    dot.className = "frameHandle";
    dot.title = j === 4 ? "Rotate" : "Scale";
    dot.onpointerdown = (e) => {
      e.stopPropagation();
      e.preventDefault();
      const rev = state.rev;
      const r = $("preview").getBoundingClientRect();
      const vector = (e) => [e.clientX - x - r.left, e.clientY - y - r.top];
      const [u, v] = vector(e);
      let props;
      moveUntilUp(
        (ev) => {
          const [dx, dy] = vector(ev);
          let s = 1,
            rot = angle;
          if (j === 4) {
            rot = angle + (Math.atan2(dy * u - dx * v, dx * u + dy * v) * 180) / Math.PI;
            if (ev.shiftKey) rot = Math.round(rot / 15) * 15;
            props = withKeys(c, { rotation: round(rot, 2) });
          } else {
            s = Math.hypot(dx, dy) / Math.max(1, Math.hypot(u, v));
            props = withKeys(c, { scale: round(num(s * scale0, 0.02, 50), 4) });
          }
          place(s, rot);
          audition(c, props);
        },
        async (ev) => {
          if (!props || ev.type === "pointercancel") {
            resetAudition();
            updateHandles();
            return;
          }
          resetAudition(false);
          await edit([{ op: "set", id: c.id, props }], rev);
        },
      );
    };
    box.append(dot);
  }
  $("screen").append(box);
}
const styleFields = {
  captions:
    "style cadence font maxWords align weight italic size tracking lineHeight uppercase background highlight stroke strokeWidth fill shadow padding radius design energy plate ornament",
  templates:
    "font align weight italic size tracking lineHeight uppercase background highlight stroke strokeWidth fill shadow padding radius design energy plate ornament enter exit",
  effects:
    "effect strength optics brightness contrast saturation temperature vignette blur lut lutName mix",
  transitions: "transition matte feather",
  symbols: "shape symbol lettering typeface fill finish light rim tilt yaw lens thickness depth",
};
const captureProps = (c, kind) =>
  Object.fromEntries(styleFields[kind].split(" ").map((k) => [k, c[k] ?? null]));
const kindFor = (c) =>
  ({ text: "templates", captions: "captions", shape: "symbols", image: "effects", video: "effects" })[
    c?.type
  ];
let styleBuffer;
function copyStyle(c) {
  const kind = kindFor(c);
  if (!kind || (kind === "symbols" && !c.finish))
    return say("Choose a title, 3D object, caption or shot.");
  const props = captureProps(c, kind);
  if (kind === "symbols")
    for (const key of ["shape", "symbol", "lettering", "typeface"]) delete props[key];
  styleBuffer = { kind, props };
  say("Style copied");
}
function pasteStyle() {
  if (!styleBuffer) return say("Copy a style first.");
  const ops = selection
    .filter((id) => kindFor(byId(id)) === styleBuffer.kind)
    .map((id) => ({ op: "set", id, props: styleBuffer.props }));
  if (!ops.length) return say("Select a compatible clip.");
  return edit(ops);
}
async function personalLibrary(kind) {
  const presetData = await api("my-presets");
  const t = kind === "effects" || kind === "transitions" ? visual() : current();
  const compatible =
    kind === "transitions"
      ? !!t?.transition
      : kindFor(t) === kind &&
        (kind !== "symbols" || [...models3D, "lettering", "symbol"].includes(t.shape));
  modal(
    "My " + (kind === "symbols" ? "3D presets" : kind),
    '<div class="stack">' +
      (compatible
        ? '<div class="flex">' +
          input("presetName", title(t).slice(0, 48), "text", 'maxlength="60"') +
          btn("saveCustom", "Plus", "Save selected style", "Save", "primary") +
          "</div>"
        : hint("Select a matching clip to save its current style.")) +
      input("designer", "", "text", 'placeholder="Designer credit (optional)" maxlength="64"') +
      '<div id="personalList" class="stack"></div>' +
      pair(
        btn("importPack", "Upload", "Import a Mica style pack", "Import", "line"),
        btn("exportPack", "Download", "Save category to JSON", "Export", "line"),
      ) +
      '<input type="file" id="packFile" accept=".json" hidden></div>',
  );
  const entries = () => presetData.filter((it) => it.kind === kind);
  const signature = (item) =>
    JSON.stringify(styleFields[kind].split(" ").map((k) => item.props[k] ?? null));
  async function persist() {
    await api("my-presets", { items: presetData });
    paintList();
  }
  function paintList() {
    if (!$("personalList")) return;
    const rows = entries();
    $("personalList").innerHTML =
      rows
        .map(
          (it, i) =>
            '<div class="flex">' +
            btn(
              "own" + i,
              null,
              "Apply preset",
              it.name + (it.author ? " · " + it.author : ""),
              "line cut",
            ) +
            btn("forget" + i, "Trash2", "Remove preset") +
            "</div>",
        )
        .join("") || hint("Save a design here or import a pack. Duplicate settings are skipped.");
    rows.forEach((it, i) => {
      on("own" + i, async () => {
        closeDialog();
        if (kind === "templates" && current()?.type === "text") return set(current().id, it.props);
        if (kind === "templates") $("justTitle").click();
        return usePreset({ ...it, id: 2000 });
      });
      on("forget" + i, async () => {
        presetData.splice(presetData.indexOf(it), 1);
        await persist();
      });
    });
  }
  on("saveCustom", async () => {
    const name = $("presetName").value.trim();
    if (!name) return say("Give the design a name.");
    const item = { kind, name, author: $("designer").value.trim(), props: captureProps(t, kind) };
    if (entries().some((old) => signature(old) === signature(item)))
      return say("This style is already saved.");
    presetData.unshift(item);
    await persist();
  });
  on("exportPack", () =>
    download(
      JSON.stringify({ micaPresets: 1, kind, items: entries() }, null, 2),
      kind + ".mica-presets.json",
    ),
  );
  on("importPack", () => $("packFile").click());
  $("packFile").onchange = async (e) => {
    const f = e.target.files[0];
    if (!f) return;
    if (f.size > 12e6) return say("Choose a file under 12 MB.");
    const pack = JSON.parse(await f.text());
    if (pack.micaPresets !== 1 || pack.kind !== kind || !Array.isArray(pack.items))
      return say("Choose a Mica " + kind + " pack.");
    const seen = new Set(entries().map(signature));
    const added = [];
    for (const it of pack.items) {
      if (
        it.kind !== kind ||
        typeof it.name !== "string" ||
        !it.name.trim() ||
        typeof it.props !== "object" ||
        !it.props
      )
        throw Error("Invalid preset entry.");
      const props = captureProps(it.props, kind);
      if (kind === "transitions" && !props.transition?.type) throw Error("Missing transition.");
      if (kind === "symbols" && ![...models3D, "lettering", "symbol"].includes(props.shape))
        throw Error("Unsupported geometry.");
      const item = {
        kind,
        name: it.name.slice(0, 60),
        author: String(it.author || "").slice(0, 64),
        props,
      };
      const key = signature(item);
      if (!seen.has(key)) {
        seen.add(key);
        added.push(item);
      }
    }
    if (!added.length) return say("No new styles in this pack.");
    if (presetData.length + added.length > 5000)
      return say("This pack exceeds the 5,000 saved style limit.");
    presetData.push(...added);
    await persist();
    say(added.length + " styles imported.");
  };
  paintList();
}
init();
