"""Local-only speech adapters for Mica. The Rust host supplies a mono 16 kHz WAV."""
import json
import os
import sys
import wave

os.environ.update(OMP_NUM_THREADS="2", MKL_NUM_THREADS="2", OPENBLAS_NUM_THREADS="1")
options = json.load(sys.stdin.buffer)
language = options.get("language")

def report(**values):
    print(json.dumps(values, ensure_ascii=True), flush=True)

def whisper(audio):
    import numpy as np
    from faster_whisper import WhisperModel

    model = WhisperModel(options["model"], device="cpu", compute_type="int8",
                         cpu_threads=2, num_workers=1,
                         local_files_only=not options["download"])
    # Keep the model warm but cap the feature buffer on long recordings.
    # Split near a quiet spot to avoid cutting through a word.
    start = 0
    lang = language
    total = audio.getnframes()
    while start < total:
        audio.setpos(start)
        chunk = np.frombuffer(audio.readframes(90 * 16000), dtype="<i2").astype("float32") / 32768
        if not chunk.size:
            break
        if start + chunk.size < total and chunk.size == 90 * 16000:
            tail = np.abs(chunk[-5 * 16000:]).reshape((-1, 800)).mean(axis=1)
            split = chunk.size - 5 * 16000 + int(tail.argmin()) * 800 + 400
            chunk = chunk[:split]
        segments, info = model.transcribe(chunk, language=lang, beam_size=1, best_of=1,
            temperature=0.0, word_timestamps=True, condition_on_previous_text=False,
            initial_prompt=options.get("prompt"))
        if not lang:
            lang = info.language
        for seg in segments:
            words = [{"w": w.word.strip(), "t": w.start + start / 16000,
                      "d": max(0.015, w.end - w.start)} for w in (seg.words or [])
                     if w.word.strip()]
            report(words=words, progress=(start + seg.end * 16000) / total, language=lang)
        start += chunk.size
        report(progress=start / total)

def vosk(audio):
    from vosk import Model, KaldiRecognizer, SetLogLevel

    SetLogLevel(-1)
    recognizer = KaldiRecognizer(Model(options["model"]), 16000)
    recognizer.SetWords(True)
    while True:
        raw = audio.readframes(8000)
        if raw and not recognizer.AcceptWaveform(raw):
            continue
        result = json.loads(recognizer.Result() if raw else recognizer.FinalResult())
        words = [{"w": w["word"], "t": w["start"], "d": max(0.015, w["end"] - w["start"])}
                 for w in result.get("result", [])]
        report(words=words, progress=audio.tell()/max(1,audio.getnframes()), language=language or "und")
        if not raw:
            break

try:
    with wave.open(options["file"], "rb") as audio:
        (vosk if options["engine"] == "vosk" else whisper)(audio)
except Exception as error:
    report(error=str(error))
    sys.exit(1)

