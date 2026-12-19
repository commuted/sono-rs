#!/usr/bin/env python3
"""Compare the output of sonor with sono, sample by sample.

Needs both packages importable, e.g.

    PYTHONPATH=../sono/src python tests/parity/compare_with_sono.py

Every case builds the same thing with both libraries. Prints the largest
difference per group and exits with status 1 if any exceeds its tolerance.
"""

import io
import itertools
import math
import os
import struct
import sys
import tempfile
import wave

import numpy as np
import sono
import sonor

RATE = 44100
groups = {}


def record(group, case, a, b, tolerance):
    a, b = np.asarray(a, float), np.asarray(b, float)
    if a.shape != b.shape:
        error = math.inf
    elif a.size == 0:
        error = 0.0
    else:
        error = float(np.max(np.abs(a - b)))
    entry = groups.setdefault(group, [0, 0.0, "", tolerance])
    entry[0] += 1
    if not error <= entry[1]:
        entry[1], entry[2] = error, case


def compare(group, case, run, tolerance=1e-9):
    record(group, case, run(sono), run(sonor), tolerance)


def play(element, n, off_at=None, pluck_at=()):
    out = []
    for i in range(n):
        if i == off_at:
            element.set_off()
        out.append(element.sample_pluck() if i in pluck_at else element.sample())
    return out


def strip_names(dump, phases=True):
    """Replace auto-generated names, which differ, by their type.

    Optionally leave out phases, which differ by rounding if computed iteratively.
    """
    if isinstance(dump, dict):
        return {
            k: (v.split("_")[0] if k == "get_name" else strip_names(v, phases))
            for k, v in dump.items() if phases or k != "get_phase"
        }
    if isinstance(dump, (list, tuple)):
        return [strip_names(v, phases) for v in dump]
    return dump


def oscillators():
    for kind, freq, phase, scale in itertools.product(
        ("SoundElement", "SawtoothElement", "SquareElement"),
        (27.5, 440.0, 441.0, 9999.9),
        (0.0, 1.0, -2.5, 7.0),
        (1.0, 0.3),
    ):
        def run(sl):
            e = getattr(sl, kind)(frequency=freq, phase=phase, scale=scale)
            e.set_on()
            return play(e, 5000, off_at=4000)
        compare("oscillators", f"{kind} {freq} {phase} {scale}", run)

    def triangle(sl):
        e = sl.SoundElement(frequency=330.0)
        e.set_on()
        return [e.triangle() for _ in range(3000)]
    compare("oscillators", "triangle", triangle)

    for duty in (0.1, 0.5, 0.77):
        def run(sl):
            e = sl.SquareElement(frequency=123.4, duty_cycle=duty)
            e.set_on()
            return play(e, 5000)
        compare("oscillators", f"duty {duty}", run)

    for seed in (0, 1, 42, -42, 2**31, 2**40 + 3):
        def run(sl):
            e = sl.WhiteNoiseElement(seed=seed)
            e.set_on()
            return play(e, 2000)
        compare("noise (seeded)", f"seed {seed}", run, tolerance=0.0)

    def long_run(sl):
        e = sl.SoundElement(frequency=440.0)
        e.set_on()
        return play(e, 10 * RATE)[-1000:]
    # sonor wraps the phase, sono lets it grow and slowly loses precision
    compare("sine after 10 s", "440 Hz", long_run, tolerance=1e-6)


def combinators():
    for kind, scale in itertools.product(
        ("SumElements", "MixElements", "MultiplyElements"), (0.5, 1.0)
    ):
        def run(sl):
            e = getattr(sl, kind)(
                sl.SoundElement(frequency=300.0), sl.SawtoothElement(frequency=200.0), scale=scale
            )
            silent = play(e, 5)
            e.set_on()
            return silent + play(e, 3000, off_at=2000)
        compare("combinators", f"{kind} {scale}", run)

    for stop, decay, retrigger in itertools.product(
        (0.004, 0.02, 0.1), (0.03, 5.0, 60.0), ((), (0,), (700, 2000))
    ):
        def run(sl):
            e = sl.Pluck(sl.SoundElement(frequency=500.0, phase=0.5), stop=stop, lambda_dc=decay)
            e.set_on()
            first = play(e, 5000, pluck_at=retrigger)
            e.set_on()  # an expired pluck must sound again
            return first + play(e, 500)
        compare("pluck", f"stop={stop} lambda={decay} retrigger={retrigger}", run)


def modulation():
    for waveform, phase in itertools.product(
        ("sine", "triangle", "square", "sawtooth"), (0.0, -1.0, 4.0)
    ):
        def run(sl):
            e = sl.LFO(rate=7.0, depth=3.0, waveform=waveform, phase=phase)
            e.set_on()
            return play(e, 10000)
        compare("modulation", f"LFO {waveform} {phase}", run)

    for a, d, s, r in ((0.01, 0.02, 0.7, 0.03), (0, 0, 0, 0), (0.001, 0.0, 1.0, 0.5), (0.1, 0.1, 0.2, 0.0)):
        for off in (50, 3000):
            def run(sl):
                e = sl.ADSR(a, d, s, r)
                e.trigger()
                return play(e, 6000, off_at=off)
            compare("modulation", f"ADSR {a, d, s, r} off={off}", run)

    for carrier in ("SoundElement", "SawtoothElement", "SquareElement"):
        for depth in (10.0, 2000.0):  # the second one reaches the 0.1 Hz floor
            def run(sl):
                fm = sl.FrequencyModulation(
                    getattr(sl, carrier)(frequency=440.0), sl.LFO(rate=90.0, depth=depth)
                )
                e = sl.EnvelopedElement(fm, sl.ADSR(0.01, 0.02, 0.5, 0.02))
                e.set_on()
                return play(e, 6000, off_at=4000)
            compare("modulation", f"FM {carrier} {depth}", run)


def filters():
    for kind, cutoff, q, gain in itertools.product(
        ("lowpass", "highpass", "bandpass", "notch", "peak", "lowshelf", "highshelf"),
        (100.0, 5000.0),
        (0.707, 8.0),
        (-9.0, 6.0),
    ):
        def run(sl):
            e = sl.BiquadFilter(sl.SawtoothElement(frequency=110.0), kind, cutoff, q, gain)
            e.set_on()
            out = play(e, 2000)
            for i in range(1000):
                e.set_cutoff(cutoff + i)
                out.append(e.sample())
            return out
        compare("filters", f"{kind} {cutoff} {q} {gain}", run)


CHORDS = (
    "major maj7 6 6/9 maj9 minor m7 m6 m6/9 m9 m11 minMaj7 7 9 11 dim dim7 half-dim aug aug7 "
    "7-5 7+5 7-9 7+9 7#11 5 add9 add2 add11 add4 sus4 sus2 13 nonsense"
).split()


def phases_of(chord):
    """Start phases of all SoundElements, as (sin, cos) since they wrap around."""
    phases = []

    def walk(d):
        if d["get_type"] == "SoundElement":
            phases.extend((math.sin(d["get_phase"]), math.cos(d["get_phase"])))
        for k in "ab":
            if d.get(k):
                walk(d[k])
    walk(chord.dump()["a"])
    return phases


def chords():
    suffixes = ("", "/E", "(omit3)", "(omit5)", "(omit3, 5)/G#", "(omit7,9,11)", "(omit99)")
    for quality, suffix, root in itertools.product(CHORDS, suffixes, ("C", "F#", "X")):
        for mix, pluck, fix in (("SUM", True, "fix_pop"), ("MIX", False, None)):
            def build(sl):
                chord = sl.Chord().make_a_chord(
                    (4, root, quality + suffix), getattr(sl.Chord.MixType, mix), pluck
                )
                if fix:
                    getattr(sl.Util, fix)(chord)
                return chord
            a, b = build(sono), build(sonor)
            if fix:
                record("chords: fix_pop phases", f"{root} {quality}{suffix}",
                       phases_of(a), phases_of(b), 1e-7)
            case = f"{root} {quality}{suffix} {mix}"
            same = strip_names(a.dump(), not fix) == strip_names(b.dump(), not fix)
            for chord in (a, b):
                chord.set_on()
            record("chords", case, play(a, 300) + [1], play(b, 300) + [int(same)], 1e-9)


def restarts():
    """Notes started again while they are still sounding."""
    def sustained(sl):
        return sl.Chord().make_a_chord((4, "C", "m7"), pluck=False)

    def enveloped(sl):
        return sl.Chord(sl.EnvelopedElement(
            sl.SoundElement(frequency=220.0), sl.ADSR(0.005, 0.01, 0.7, 0.05)))

    def plucks(sl):
        return sl.Chord(sl.SumElements(
            sl.Pluck(sl.SoundElement(frequency=220.0), lambda_dc=9.0),
            sl.FixedAttenuate(sl.Pluck(sl.SquareElement(frequency=330.0), stop=0.03), scale=0.3)))

    def filtered(sl):
        return sl.Chord(sl.BiquadFilter(sl.SawtoothElement(frequency=110.0), "lowpass", 900.0))

    def low_rate(sl):
        return sl.Chord(sl.FixedAttenuate(sl.SoundElement(frequency=300.0, sample_rate=8000)))

    def short(sl):
        return sl.Pluck(sl.SoundElement(frequency=500.0), stop=0.002)

    builds = (sustained, enveloped, plucks, filtered, low_rate, short)
    for build, first, gap, off in itertools.product(builds, (1, 40, 777), (1, 30, 500), (False, True)):
        def run(sl):
            element = build(sl)
            element.set_on()
            out = play(element, first, off_at=first - 20 if off else None)
            element.set_on()
            out += play(element, gap)
            out.append(element.sample_pluck())
            out += play(element, gap)
            element.set_off()
            element.set_on()
            return out + play(element, 300)
        compare("restarts", f"{build.__name__} {first} {gap} {off}", run)


def serialization():
    def tree(sl, wav):
        saw = sl.SawtoothElement(frequency=220.0, name="saw")
        fm = sl.FrequencyModulation(
            sl.SquareElement(duty_cycle=0.3, name="sq"), sl.LFO(waveform="triangle", name="lfo"), name="fm"
        )
        parts = [
            sl.EnvelopedElement(fm, sl.ADSR(0.01, 0.1, 0.5, 0.2, name="env"), name="enveloped"),
            sl.BiquadFilter(saw, "peak", 800.0, 2.0, 3.0, name="filter"),
            sl.WhiteNoiseElement(seed=7, scale=0.1, name="noise"),
            sl.Pluck(sl.SoundElement(name="sine", phase=0.2), name="pluck", stop=0.05),
            sl.WAVFileElement(wav, loop=True, name="wav"),
            sl.DeviceInputElement(name="mic"),
        ]
        root = sl.FixedAttenuate(parts[0], scale=0.8, name="atten")
        kinds = itertools.cycle((sl.SumElements, sl.MixElements, sl.MultiplyElements))
        for i, part in enumerate(parts[1:]):
            root = next(kinds)(root, part, name=f"node{i}")
        return sl.Chord(root, name="chord")

    with tempfile.TemporaryDirectory() as tmp:
        path = write_wav(os.path.join(tmp, "a.wav"), 2, 1, RATE)
        a, b = tree(sono, path), tree(sonor, path)
        record("serialization", "same dump", [1], [int(a.dump() == b.dump())], 0)
        # Each library must be able to load the other's dump
        for source, sl in ((a, sonor), (b, sono)):
            copy = sl.Chord()
            copy.note_factory_hier_db(source.dump())
            record("serialization", "cross load", [1], [int(copy.dump() == a.dump())], 0)
            original = tree(sono, path)
            original.set_on()
            copy.set_on()
            record("serialization: audio", "cross load", play(original, 4000), play(copy, 4000), 1e-9)
        msg = {
            "filter": {"set_cutoff": [500.0], "get_cutoff": [], "get_q": []},
            "lfo": {"set_waveform": ["square"], "get_waveform": []},
            "pluck": {"set_lambda_dc": [4.0], "get_lambda_dc": [], "set_on": []},
            "chord": {"get_name": [], "get_type": []},
            "env": {"trigger": [], "sample": [], "get_state": []},
        }
        record("serialization", "msg", [1], [int(a.msg(msg) == b.msg(msg))], 0)

    def instrument(sl):
        one = sl.Instrument(name="piano")
        one.make_from_chords([(4, "C", "major"), (3, "A", "m7"), (5, "F", "9")])
        two = sl.Instrument(name="copy")
        two.instrument_factory(one.dump())
        return two
    a, b = instrument(sono), instrument(sonor)
    record("serialization", "instrument", [1], [int(
        strip_names(a.dump()) == strip_names(b.dump()) and a.get_note_lst() == b.get_note_lst()
    )], 0)


def sequencer():
    def run(sl, sample_rate):
        shared = sl.Chord().make_a_chord((4, "C", "7"))
        other = sl.Chord().make_a_chord((4, "A", "minor"))
        events = {
            "melody": [
                (0, shared, "add_pluck", 900),      # overlaps the next note
                (500, other, "add", 400),
                (700, shared, "add", 300),          # while it may still be fading
                (800, shared, "add_pluck", 2000),   # retrigger of the same chord
                (1500, shared, "pluck", 0),
                (2000, shared, "rm", 0),
                (2100, other, "add", 50),           # expires by itself
                (2160, shared, "add", 10),          # replaces a fading tail
            ],
            "bass": [(250, sl.Chord(sl.SoundElement(frequency=55.0)), "add", 2500)],
        }
        seq = sl.Sequencer(sample_rate=sample_rate)
        for name, notes in events.items():
            channel = sl.Channel(name=name)
            for time, chord, action, duration in notes:
                event = sl.Event(time)
                event.add_event(sl.Event.AmChord("piano", chord, action, duration))
                channel.add_event(event)
            for time, item in (
                (0, sl.Event.AmLyric("la")),
                (300, sl.Event.AmMSG({"x": {"y": [1, (2, 3)]}})),
                (500, sl.Event.AmControl("light", "on", {"level": 0.5})),
                (500, sl.Event.AmControl("bell", "ring")),
                (2100, sl.Event.AmSyncLyric("la la", 1)),
            ):
                channel.add_event(sl.Event(time, item))
            seq.add_channel(name, channel)
        return [seq.sample() for _ in range(4000)]

    for sample_rate in (44100, 48000, 8000):
        a, b = run(sono, sample_rate), run(sonor, sample_rate)
        audio = [[[c["sample"] for c in row] for row in out] for out in (a, b)]
        record("sequencer", f"audio {sample_rate}", *audio, 1e-9)
        for out in (a, b):
            for channel in itertools.chain(*out):
                channel.pop("sample")
        record("sequencer", f"events {sample_rate}", [1], [int(a == b)], 0)


def write_wav(path, width, channels, rate, n=6000):
    t = np.arange(n * channels)
    signal = 0.6 * np.sin(t * 0.05) + 0.3 * np.sin(t * 0.31)
    with wave.open(path, "wb") as f:
        f.setnchannels(channels)
        f.setsampwidth(width)
        f.setframerate(rate)
        if width == 1:
            data = ((signal + 1) * 127.5).astype(np.uint8).tobytes()
        elif width == 3:
            data = b"".join(struct.pack("<i", int(v * 8388607))[:3] for v in signal)
        else:
            full = 2 ** (8 * width - 1) - 1
            data = (signal * full).astype({2: "<i2", 4: "<i4"}[width]).tobytes()
        f.writeframes(data)
    return path


def wav_playback():
    with tempfile.TemporaryDirectory() as tmp:
        for width, channels, rate, loop in itertools.product(
            (1, 2, 3, 4), (1, 2), (8000, 22050, 44100, 48000, 96000), (False, True)
        ):
            path = write_wav(os.path.join(tmp, "x.wav"), width, channels, rate)

            def run(sl):
                e = sl.WAVFileElement(path, loop=loop, scale=0.7)
                e.set_on()
                return play(e, 9000) + [e.get_duration(), e.get_position(), e.is_finished()]
            compare("wav playback", f"{width * 8} bit, {channels} ch, {rate} Hz, loop={loop}", run)

            def change_rate(sl):
                e = sl.WAVFileElement(path, loop=loop, sample_rate=32000)
                e.set_on()
                out = play(e, 999)
                e.set_sample_rate(48000)
                return out + play(e, 999) + [e.get_duration(), e.get_position()]
            compare("wav playback", f"{width * 8} bit, {channels} ch, {rate} Hz, rate change", change_rate)


def analysis():
    rng = np.random.default_rng(1)
    t = np.arange(RATE) / RATE
    signals = {
        "two tones": 0.5 * np.sin(2 * np.pi * 440 * t) + 0.3 * np.sin(2 * np.pi * 880 * t),
        "noise": rng.uniform(-1, 1, 20000),
        "loud stereo": rng.normal(0, 2, (9000, 2)),
        "short": np.sin(2 * np.pi * 1000 * t[:700]),
        "silence": np.zeros(5000),
    }

    def spectra(name, signal, fft):
        mono = signal if signal.ndim == 1 else signal.mean(axis=1)
        a = sono.Util._analyze_spectrum(mono, RATE, fft)
        b = sonor.Util._analyze_spectrum(mono, RATE, fft)
        record("spectrum (dB)", f"{name} {fft}", a[:2], b[:2], 1e-5)
        # Give both models the same spectrum
        smr = [sl.Util._calculate_smr(a[0], a[1], RATE) for sl in (sono, sonor)]
        record("signal-to-mask ratio (dB)", f"{name} {fft}", *smr, 1e-9)

    def chord_of(result):
        chord, meta = result
        partials = meta.pop("components")
        chord.set_on()
        return partials, meta, play(chord, 400), strip_names(chord.dump())

    def check(case, results):
        (pa, ma, sa, da), (pb, mb, sb, db) = map(chord_of, results)
        keys = ("frequency", "amplitude", "phase")
        table = [[[p[k] for k in keys] for p in ps] for ps in (pa, pb)]
        record("audio to chord: partials", case, *table, 1e-6)
        record("audio to chord: samples", case, sa, sb, 1e-6)
        record("audio to chord: metadata", case, [1], [int(ma == mb)], 0)

    for name, signal in signals.items():
        for fft in (256, 1001, 4096):
            spectra(name, signal, fft)
            for waves in (1, 5, 32):
                check(f"{name} fft={fft} waves={waves}", [
                    sl.Util.array_to_chord(signal, RATE, waves, fft) for sl in (sono, sonor)
                ])

    fixtures = os.path.join(os.path.dirname(sono.__file__), "..", "..", "tests", "fixtures")
    for file in sorted(os.listdir(fixtures)):
        if file.endswith(".wav"):
            path = os.path.join(fixtures, file)
            check(file, [sl.Util.wav_to_chord(path) for sl in (sono, sonor)])
            check(f"{file} at 22050", [
                sl.Util.wav_to_chord(path, 10, 22050, pluck=False) for sl in (sono, sonor)
            ])
            data = open(path, "rb").read()
            check(f"{file} object", [sl.Util.to_chord(io.BytesIO(data)) for sl in (sono, sonor)])
    pcm = (signals["two tones"] * 32767).astype("<i2").tobytes()
    check("bytes", [
        sl.Util.to_chord(pcm, sample_rate=RATE, n_channels=2) for sl in (sono, sonor)
    ])


def min_derivative():
    """The optimizers differ, so compare how good the results are."""
    for quality, root, octave in itertools.product(CHORDS[:32], ("C", "D#", "A"), (2, 4, 6)):
        case, starts, energies = f"{octave}{root}{quality}", [], []
        for sl in (sono, sonor):
            chord = sl.Chord().make_a_chord((octave, root, quality), pluck=False)
            element = chord.get_note()
            element.set_on()
            before = np.sum(np.diff(play(element, 89)) ** 2)
            sl.Util.min_derivative(chord)
            element.set_on()
            samples = np.array(play(element, 89))
            starts.append(samples[0])
            energies.append(np.sum(np.diff(samples) ** 2) / before)
        record("min_derivative: first sample", case, [0, 0], starts, 1e-9)
        record("min_derivative: share of slope energy", case, *([e] for e in energies), 1e-3)


def main():
    for part in (oscillators, combinators, modulation, filters, chords, serialization,
                 restarts, sequencer, wav_playback, analysis, min_derivative):
        part()
    failed = False
    print(f"{'group':42}{'cases':>6}{'max diff':>11}{'allowed':>10}")
    for group, (cases, error, case, tolerance) in groups.items():
        ok = error <= tolerance
        failed |= not ok
        print(f"{group:42}{cases:6}{error:11.1e}{tolerance:10.0e}  {'ok' if ok else 'FAIL: ' + case}")
    sys.exit(failed)


if __name__ == "__main__":
    main()
