# /// script
# requires-python = "==3.12.*"
# dependencies = ["kokoro-onnx==0.7.0", "numpy==2.5.5", "onnxruntime==1.32.0"]
# ///
"""Render the English announcer locally with the optional Nix voice shell."""
import os
import re
from pathlib import Path
import wave

from kokoro_onnx import Kokoro
import numpy as np

ROOT = Path(__file__).resolve().parents[1]
OUTPUT = ROOT / "assets" / "voice"
RATE = 24_000
# One recording per cue lets a move combine a special, a win and a downfall.
LINES = {
    "eight": "Eight clear!",
    "revolution": "Revolution!",
    "jack": "Jack back!",
    "reversal": "Three of spades reversal!",
    "president": "You're President!",
    "winner": "We have a President!",
    "fallen": "Downfall! You're Scum.",
    "downfall": "Downfall! The former President is Scum.",
    "out": "You're out!",
    "second": "Second place!",
    "third": "Third place!",
    "fourth": "Fourth place!",
    "fifth": "Fifth place!",
    "sixth": "Sixth place!",
    "seventh": "Seventh place!",
}


def render_sentence(model, voice, phrase):
    speed = 0.94 if phrase == "Downfall!" else 0.98
    audio, rate = model.create(phrase, voice=voice, lang="en-us", speed=speed)
    if rate != RATE or not np.isfinite(audio).all() or not np.any(audio):
        raise ValueError(f"Invalid audio for {phrase!r}")

    # Keep breaths and unvoiced endings. Soften the cut points and leave a
    # short gap before the game starts the next line in a combined play.
    active = np.flatnonzero(abs(audio) > 0.002)
    audio = audio[max(0, active[0] - RATE // 40) : active[-1] + RATE // 16].copy()
    fade = np.linspace(0, 1, RATE // 200)
    audio[:len(fade)] *= fade
    audio[-len(fade):] *= fade[::-1]
    level = np.sqrt(np.mean(audio ** 2))
    audio *= min(2700 / level, 24600 / np.max(abs(audio)))
    return np.pad(audio, (0, RATE // 12)).round().astype("<i2").tobytes()


def render(model, voice, phrase):
    # The short two-sentence Downfall calls need a beat after the event name.
    sentences = re.split(r"(?<=[.!?]) +", phrase)
    return bytes(RATE // 6).join(render_sentence(model, voice, s) for s in sentences)


def write(path, samples):
    path.parent.mkdir(exist_ok=True, parents=True)
    with wave.open(str(path), "wb") as dest:
        dest.setparams((1, 2, RATE, 0, "NONE", "not compressed"))
        dest.writeframes(samples)


if __name__ == "__main__":
    model = Kokoro(os.environ["KOKORO_MODEL"], os.environ["KOKORO_VOICES"])
    voice = (
        0.66 * model.get_voice_style("am_michael")
        + 0.34 * model.get_voice_style("am_fenrir")
    )
    clips = {name: render(model, voice, phrase) for name, phrase in LINES.items()}
    for name, samples in clips.items():
        write(OUTPUT / f"{name}.wav", samples)
    preview = ("eight", "revolution", "winner", "downfall")
    write(ROOT / "target/voice/preview.wav", bytes(RATE // 3).join(clips[k] for k in preview))
