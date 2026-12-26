# Mica Studio • Windows preview 0.3

Mica is a local multitrack video editor. The browser UI, command line and MCP tools use the same Rust project format and CPU renderer. Open **mica.exe** to start. If Mica is already running, it opens the existing studio in your default browser. Keep its console open while editing. When a render finishes and the project shows **Saved**, you can stop a foreground instance with Ctrl+C. Closing the tab leaves the server running.

Mica needs FFmpeg and FFprobe on PATH. It runs on Windows x64. A current Edge or Chrome browser is recommended. The executable includes the editor, starter projects, photographs and audio generator. It uses installed fonts. Speech models, FFmpeg, Python and the browser are separate.

## Make a first edit

1. Click the **project name** in the top bar. Pick **New** to start empty or open one of the five editable examples. Wild North has six landscape shots, titles and a score. Before Sunrise is a vertical caption sequence. Phase Shift uses four animated 3D solids. **Orbital** demonstrates camera projection, materials, markers and animated lighting. **Nova** opens with editable 3D lettering and has nine seconds of motion across ten tracks.
2. Choose **Media → Import**. Use the plus button to add a shot. Drag clips across tracks, trim either edge, and Shift-click to select several. Move the playhead and press **S** to split. The magnet toggles snapping. Use the track controls to lock, hide or mute layers.
3. Add a **Text** layer or a **Templates** title. Select it and open **Properties** for the font, size, weight, spacing, color and motion. Drag a selected layer in the viewer to position it. Use **Overlays** for shapes or 3D solids. Keyframe a property to change it over time.
4. Under **Captions**, choose **SRT** to load SRT or WebVTT, **Paste script** for text, or **Auto captions** for speech. Try `examples/titles.srt`. Select the captions clip, choose a style and use **Properties → Edit words & timing** to adjust the result. You can download SRT or VTT there. Mica estimates word times within a cue if the file only has cue times.
5. Select the **incoming** shot before applying a **Transition**. Use **Effects** as a starting look, then adjust brightness, contrast, saturation, temperature and vignette in **Color**. Try **Audio** to generate a score, sound effect or voiceover.
6. Choose **Export**. A short draft lets you check frames and the final audio mix. The studio stores exports in the data folder under `exports`. FFmpeg handles encoding. Video playback and rendering can use substantial CPU, especially at high resolutions.

| Action | Shortcut |
| --- | --- |
| Play or pause, step one frame | Space, left or right arrow |
| Go to start or end | Home, End |
| Split, duplicate, delete, ripple delete | S, Ctrl+D, Delete, Shift+Delete |
| Toggle snap, fit timeline | N, F |
| Undo, redo | Ctrl+Z, Ctrl+Y |
| Download project JSON, export video | Ctrl+S, Ctrl+E |

## What changed in 0.3

**Select** is the first tab in Captions, Templates, Transitions and Effects. These 64 entries were specified separately for Mica, with a written definition for each in `crates/app/src/select.json`. They were AI-authored during development. They have no verified human designer attribution. The collection remains below the requested 750 human-authored presets per category.

| Select library | Count | Examples |
| --- | ---: | --- |
| Caption styles | 16 | Festival subs, Terminal log, Jump rope and Lost signal each use their own word motion |
| Title templates | 16 | Use **Title** to insert lettering or **Scene** to add a backdrop, artwork, title and optional subtitle in editable tracks |
| Transitions | 16 | Page turn, clockwork, light leak, ripple pool and twelve other compositing algorithms |
| Effects | 16 | Red halation, LED display, engraving, selective red, tilt shift and eleven other image filters |

Select IDs are **1536–1551** within each category. The scene and title modes share a design. Use the folder icon alongside search in any of these tabs or **Overlays → Symbols** to open **My presets**. Select a compatible clip, enter the design name and optional creator credit, then save. Import or export one category at a time as a JSON pack. Exact matches of the stored settings are skipped on import. Crediting a designer is voluntary and unverified. Styles save appearance settings and exclude source footage, caption text and keyframe tracks. The saved library is in `data/my-presets.json` alongside projects. Imported presets pass through project validation when applied. The interface limits the library to 5,000 entries and each request to 16 MB.

### Edit faster

- **J**, **K**, **L** play backward, pause and play forward. Repeat a direction for 2× or 4×. Reverse preview is silent. **Q** and **W** trim the current clip to the playhead. **[** and **]** roll the nearest shared cut on its track by one frame. Source trim limits still apply. **A** selects forward on the same track. **G** closes internal gaps on that track. Use Undo to restore the spacing.
- **H** toggles transform handles. Drag a corner to scale. Drag the top handle to rotate and hold Shift to snap rotation. The box is an approximate editing aid for lettering and perspective objects. The shape and text themselves remain editable. Right-click to copy and paste a style or use **Ctrl+Shift+C/V**. Gold segments on a captions clip indicate word timing.
- Select an image or video and press **Mask** or **Key** in Properties. Masks use source coordinates. Adjust their center, width, height, angle and softness, or invert the selection. Use **Sample** to pick a visible pixel from the viewer. Sampling works best with the original image visible before keying or grading. Tap Escape to cancel sampling. Adjust tolerance, softness and spill suppression. Enable the X or Y flip in Transform.
- **Color** shows a sampled RGB histogram of the composited preview. **.cube** imports a standard 3D LUT between 2³ and 65³ with a 0–1 domain. **G’MIC** opens an optional online browser with 755 source entries in 26 packs, including variants. It loads thumbnail images from gmic.eu. Choosing a profile downloads its HaldCLUT and caches it in the local profiles directory. The project embeds a resampled 17³ RGB lookup table for offline rendering. A LUT is approximate at this size. Confirm the original creator’s terms before redistributing a table.
- **Export** includes a choice of full timeline, marked In/Out span or selected clip time. Each span includes all visible layers and audible tracks. Choose WAV for a stereo mix or PNG for the current composited frame. In and Out are rounded to project frame boundaries.

### 3D workspace

**Overlays → 3D text** builds solid caps and side walls from an installed font. Change the letters, typeface, thickness, light and material under **3D studio**. Short titles work best. The limit is 48 characters. **Symbols** uses 972 extruded drawings by [Phosphor Icons](https://github.com/phosphor-icons/core). They share a mesh builder. Count these as drawings, separately from animated presets. Orbit with Shift-drag. **Turntable** replaces yaw keys with a full rotation, **Dolly** animates lens distance and **Front** clears yaw and tilt. The eight quick swatches preview materials on hover. The Finish menu includes all ten.

## Studio library

Choose **Studio** for the procedural collection. Search for a name or ID, filter by group, hover to preview motion, or star a favorite. Use the expand icon beside the section title for a wider view. Favorites stay in your local data directory.

| Library | Studio designs | What changes |
| --- | ---: | --- |
| Captions | 768 | A per-word motion path and a vector contour fitted to the rendered phrase |
| Templates | 768 | A separate set of heading paths and contours. **Scene** adds a background, accent, artwork, heading and optional subtitle as editable tracks |
| Transitions | 768 | A two-dimensional reveal map controlling when each region changes from the outgoing shot to the incoming shot |
| Effects | 768 | 384 three-dimensional RGB lookup tables and 384 lens displacement maps |
| Stickers | 768 | Vector illustrations in **Motion → Stickers** |

The first four rows are procedurally designed presets with shared families. The stickers use artist-drawn vector artwork. The compiler selects trajectories, color transforms, displacements and masks by measuring differences between candidates. It ignores names, fonts and color swatches when selecting text motion. It stores one contour and one trajectory per text design. The title and caption renderer uses 16 graphic treatments. Designs can share a visual style. A given pair can look similar in a still frame. The comparison tests cover fixed sample content. They cannot judge taste or guarantee a unique effect on every image.

**Classic** keeps the earlier 768 styling or timing variants in each of the four original categories. Those variants are excluded from the Studio counts. Earlier numeric IDs 0–767 are unchanged. Studio IDs are 768–1535. The CLI and MCP list by zero-based offset within the chosen collection and return the actual ID to apply. A stored property such as `matte`, `design`, `ornament` or `optics` uses the internal index 0–767. Use the returned props for programmatic edits.

## Editing tools

- Press **Ctrl+K** to find tools, markers or clips. Right-click a clip for split, ripple delete, trim to playhead and audio detachment on video. Use **B** for the blade, **V** for selection and **M** for a named marker. Double-click a marker to edit it.
- Set playback in and out with **I** and **O**. **Alt+X** clears the range. Repeat loops that range. Choose In to Out under Export to render the marked span.
- Shift-drag an empty lane to select several clips. Drag a selection as a group. **Ctrl+C** and **Ctrl+V** copy at the playhead. **Alt+arrow** nudges by one frame. Hold Shift as well for ten frames.
- Alt-drag audio or video to slip the source while keeping its timeline position. Hold Shift while dragging the right edge to move later clips on the same track. Click the track name to reorder it. Drag a gold diamond to retime the keys at that instant.
- Select a visible clip and drag the preview to move it. Alt-drag vertically for scale. Shift-drag for rotation or to orbit a 3D model. These moves update an existing animated property with a new key at the current time. Under **Color**, drag the sliders for a live preview. Hold **Hold for original** to bypass the selected shot's grade and effects temporarily.

## 3D and limits

**Motion → Objects** includes 13 solid or surface models. The software renderer supports satin, chrome, clay, toon, wire, neon, gold, copper, obsidian and pearl finishes. The Inspector exposes lighting, yaw, tilt, depth and lens distance. Try **OBJ** with `examples/octahedron.obj`. OBJ import reads positions and polygon faces, triangulates by fan and stores geometry in the project. Use a triangulated model under 2 MB with at most 32,000 vertices and 24,000 triangles. Materials, textures, skeletal rigs and animation from the file are unsupported. Separate objects composite in track order. Each uses its own depth buffer.

The audio preview depends on browser codec support. It approximates gain, fades and speech ducking. FFmpeg makes the final mix. On slower computers select **Eco** above the viewer and close unused browser tabs.

## Files and backups

The portable Windows build stores projects beside the executable under a folder named **data**. Keep **portable.txt** in that folder’s parent directory. Without portable.txt a standard installation uses the old D drive location when present, otherwise `%LOCALAPPDATA%\MicaStudio\data`. Set `MICA_HOME` before starting to choose a different writable directory. Use the same directory for the UI, CLI and MCP client.

Projects autosave to `*.mica.json`. Each project references files in a shared `media` folder. For a backup, copy the project files and the **media folder together**. Ctrl+S saves only the JSON. Keep `session.json` private. Use live commands for the open timeline so a second process cannot overwrite your ongoing changes.

## PowerShell walkthrough

Use `mica.exe` directly for headless editing. The following creates a copy with a slow zoom, grades the first shot and adds timed subtitles. Run it once with unused output names. The project copies stay alongside their relative media paths.

```powershell
$m = 'C:\Mica\mica.exe'
$examples = 'C:\Mica\examples'
& $m media | Out-Null
Set-Location 'C:\Mica\data'
& $m validate wild-north.mica.json
& $m plan wild-north.mica.json "slow zoom"
& $m edit wild-north.mica.json "slow zoom" zoom.mica.json
& $m preset zoom.mica.json effects 776 shot1 look.mica.json
& $m subtitles look.mica.json "$examples\titles.srt" cut.mica.json 769
& $m validate cut.mica.json
& $m render cut.mica.json exports\my-cut.mp4 standard
```

You can also apply precise operations, browse preset pages, start blank or generate sound. Use fresh names for output JSON if you want to preserve the previous version. The renderer refuses to replace an existing export.

```powershell
& $m apply wild-north.mica.json "$examples\edits.json" graded.mica.json
& $m presets transitions 24
& $m presets classic-effects 0
& $m presets select-captions 0
& $m presets select-effects 0
& $m presets select-transitions 0
& $m presets select-templates 0
& $m presets symbols 0
& $m profiles
& $m profile 0
& $m preset wild-north.mica.json transitions 1539 shot1 ink.mica.json
& $m scene wild-north.mica.json 1536 "Orbit" "Act one" 2 lunar.mica.json
& $m render nova.mica.json exports\still.png draft 1.5 1.75
& $m render nova.mica.json exports\chapter.mp4 standard 3 6
& $m scene wild-north.mica.json 768 "Liftoff" "Flight log 01" 2 opener.mica.json
& $m new short.mica.json 720 1280
& $m music glass bed.wav 12 42
& $m effect whoosh sweep.wav
& $m schema
& $m skills
& $m help
```

The CLI profile command accepts a zero-based directory index or a .cube path. It returns a properties object for a set operation. MCP supports the same Select library names and symbol IDs with the presets tool. Use scene with a Select template ID, or render with both start and end in seconds. The live and file render tools export MP4.

## Work on the open timeline

Start the editor first. In PowerShell, set `$m` and `$examples` as above. The following plans a cinematic grade. The first block leaves the timeline untouched.

```powershell
& $m live inspect
$plan = & $m live plan "$examples\cinema.json"
$plan
[IO.File]::WriteAllText("$env:TEMP\mica-plan.json", $plan, [Text.UTF8Encoding]::new($false))
& $m live validate "$env:TEMP\mica-plan.json"
```

After reviewing the operations you can run `& $m live apply "$env:TEMP\mica-plan.json"`. If another edit changed the revision, inspect and plan again. Use `& $m live undo` or `& $m live redo` to step through history.

## MCP clients

The server uses stdio. Merge the entry in **examples/mcp.json** into an MCP client or the section in **examples/mcp.toml** into a Codex configuration. Adjust the executable path if moved. These are examples. Mica does not change your client settings.

- For live collaboration, start Mica and configure the arguments `["mcp","--live"]`. The browser reflects committed changes.
- For a single headless project, replace `--live` with an absolute project path. Use a copy if you want to protect the original. The file-mode server writes applied edits back to that file.
- Use `inspect` for IDs and the current revision, then `skills`, `schema` or `presets`. Use `plan` for a skill or compose an operation array. Call `validate` with the operations and `apply` with the reviewed operations and exact revision. Use `preview_frame` to check the result. Use the latest revision for `undo`, `redo` and `render`.
- The 19 tools also include `media`, `subtitles`, `sounds`, `music`, `effect`, `speak` and `transcribe`. The last four need the live library. Use the `scene` tool with a Studio template ID, title, subtitle and timeline time to plan a layered motion graphic. Review and commit its operations with `apply`. Run `mica live tools` for argument schemas.

## Optional services

The built-in assistant maps supported phrases to 17 editing skills offline. Try “slow zoom” or “lower the music”. Review the proposed changes before applying. The offline parser has a limited vocabulary. An external language model is optional.

- To enable local Ollama planning, set `MICA_OLLAMA_MODEL` to an installed model. The default endpoint is `http://127.0.0.1:11434`. For a compatible remote model, set `MICA_OPENAI_MODEL`, `MICA_OPENAI_KEY` and optionally `MICA_OPENAI_URL` to the API base including the version. Restart the editor after configuring it. A selected external planner receives the prompt and anonymous timeline information. Keep keys outside project files.
- Run `mica speech` to inspect speech engines. Faster Whisper needs Python, the faster-whisper package and a cached local model or a permitted first download. Optional adapters use `MICA_PYTHON`, `MICA_VOSK_MODEL`, `MICA_WHISPER_MODEL`, `MICA_WHISPER_CLI` and `MICA_PIPER_MODEL`. Windows speech synthesis can use local voices.
- Online stock searches use curl and send your query to the chosen providers. NASA, Openverse and Wikimedia are available without entering a key. Pexels, Pixabay and Freesound use `MICA_PEXELS_API_KEY`, `MICA_PIXABAY_API_KEY` and `MICA_FREESOUND_API_KEY`. Availability depends on each provider. Check the individual asset terms and credits before publishing. Use `mica credits PROJECT` to review recorded credits.

## Build and checks

Use a current stable Rust toolchain and FFmpeg with FFprobe on PATH. From the source root, run the following in PowerShell.

```powershell
cargo build --release --locked -p mica
cargo test --release --workspace --locked
$env:MICA_BIN = (Resolve-Path 'target\release\mica.exe').Path
python scripts/check.py
```

On Windows with Edge and the Python Playwright package installed, `python scripts/gestures.py` exercises group movement, ripple trim, retiming keyframes, undo and audio detachment against a temporary studio. It uses a short FFmpeg test pattern.

The Python smoke test starts an isolated temporary studio and checks the live and file MCP flows, CLI, an operations file, subtitle import, PNG export and timed MP4 and WAV output. Additional synthesis tests run only with MICA_TEST_SYNTH enabled. Two opt-in Rust integration tests require additional local models or network access. The default release tests include an exhaustive preview comparison that can take a few minutes. The two optional tests ran separately during the first release. External LLM services and stock providers requiring API keys were not exercised.

## License

Mica Studio is available under the MIT license, see [LICENSE](LICENSE). The starter photographs, icons, symbols and stickers keep their own licenses, listed under Credits. Licenses of the Rust libraries are in [THIRD-PARTY.txt](THIRD-PARTY.txt).

## Credits

The symbols use the original fill paths from [Phosphor Core 2.1.1](https://github.com/phosphor-icons/core) with logo and other exclusions. The Phosphor MIT license is included in Phosphor.LICENSE. Run scripts/symbols.py on the matching upstream npm tarball to reproduce the packaged outlines. [Lyon](https://github.com/nical/lyon) tessellates glyphs and symbols. The optional [G’MIC color preset directory](https://gmic.eu/color_presets/) supplies pack names, source links and original creator credits. Third-party LUT files and thumbnail images are fetched on demand.


The starter photographs come from [Unsplash](https://unsplash.com/license). Source links are in `starter/credits.json` in the source tree and `credits.json` in the Windows package. Mica synthesizes its example scores locally. The icon set uses [Lucide](https://lucide.dev/license). See `crates/app/ui/lucide.LICENSE` in the source or `lucide.LICENSE` in the Windows package. The Windows package also includes Rust dependency notices.

The sticker bank uses [Microsoft Fluent Emoji](https://github.com/microsoft/fluentui-emoji) via [Iconify](https://github.com/iconify/icon-sets/blob/master/json/fluent-emoji-flat.json). Its MIT notice is in `Fluent.LICENSE` or `crates/draw/art/Fluent.LICENSE`. No emoji service runs when you edit. The starter color preview is a re-encoding of First Light from the credited starter images.

The checked-in banks need no network access or Python for playback. For design development only, `scripts/designs.py` accepts the local path of that Iconify JSON with SHA-256 `239729BDC88834A70B2FA978C9E39F05015A3F8E7D2D446F7BCFE4AC30047CB9`. It uses NumPy and SciPy. Regenerating from another source revision can change which artwork a project references. Keep the shipped banks with archived projects. `crates/draw/art/distances.json` records the nearest-neighbor measurements used during design selection.

