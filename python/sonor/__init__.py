"""
sonor - Audio synthesis library, implemented in Rust

A drop-in replacement for sono: the same classes with the same methods.

Example usage:
    import sonor as sl

    chord = sl.Chord().make_a_chord((4, "C", "major"), pluck=True)
    sl.Util.fix_pop(chord)
    chord.set_on()
    samples = [chord.sample() for _ in range(44100)]
"""

from .protocol import AudioElement, ModulationSource
from ._sonor import (
    ADSR,
    BiquadFilter,
    Channel,
    Chord,
    DeviceInputElement,
    DuplicateAmChordError,
    EnvelopedElement,
    Event,
    FixedAttenuate,
    FrequencyModulation,
    Instrument,
    LFO,
    MixElements,
    MultiplyElements,
    Pluck,
    SawtoothElement,
    Sequencer,
    SoundElement,
    SquareElement,
    SumElements,
    Util,
    WAVFileElement,
    WhiteNoiseElement,
)

__all__ = [
    # Core Elements
    "SoundElement",
    "MultiplyElements",
    "MixElements",
    "SumElements",
    "Pluck",
    "FixedAttenuate",
    # Oscillators
    "SawtoothElement",
    "SquareElement",
    "WhiteNoiseElement",
    # Modulation
    "LFO",
    "FrequencyModulation",
    "ADSR",
    "EnvelopedElement",
    # Filters
    "BiquadFilter",
    # I/O Elements
    "WAVFileElement",
    "DeviceInputElement",
    # Protocols
    "AudioElement",
    "ModulationSource",
    # Music
    "Chord",
    "Instrument",
    # Sequencer
    "DuplicateAmChordError",
    "Event",
    "Channel",
    "Sequencer",
    # Utilities
    "Util",
]

__version__ = "0.1.0"
