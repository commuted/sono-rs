# Rust Test Hierarchy for sonor

This document maps the Python test suite (871 tests, 8299 lines) to a comprehensive Rust test implementation using message-bus architecture to avoid PyO3 dependencies.

## Test Coverage Summary

| Module | Python Tests | Lines | Priority | Rust Implementation |
|--------|--------------|-------|----------|---------------------|
| elements | 331 | 2917 | HIGH | Core synthesis elements |
| sequencer | 190 | 1916 | HIGH | Event-based sequencing |
| music | 103 | 899 | HIGH | Musical abstractions |
| util | 79 | 1142 | MEDIUM | Psychoacoustic analysis |
| modulation | 51 | 452 | HIGH | Modulation sources |
| oscillators | 49 | 359 | HIGH | Additional oscillators |
| io_elements | 31 | 231 | MEDIUM | File I/O |
| filters | 24 | 237 | HIGH | Digital filters |
| protocol | 7 | 76 | HIGH | Core traits |
| package_exports | 6 | 70 | LOW | Package structure |

**Total: 871 tests across 8299 lines**

## Message-Bus Test Architecture

Since PyO3 methods return `PyResult<T>` and require Python's GIL, we'll use a message-bus pattern:

```rust
// Instead of calling methods directly:
element.sample()  // Returns PyResult<f64>, needs Python

// Use message-bus pattern:
let msg = HashMap::from([
    ("command".to_string(), vec!["sample".to_string()])
]);
let response = element.msg(msg);
let sample: f64 = response.get("sample").unwrap().parse().unwrap();
```

## Test Hierarchy

### 1. Protocol Tests (7 tests) - `src/protocol.rs`

**Purpose:** Verify trait definitions and type system

- [ ] `test_audio_element_trait_object_creation` - Can create boxed trait objects
- [ ] `test_modulation_source_trait_object_creation` - Can create boxed modulation sources
- [ ] `test_audio_element_methods_exist` - All required methods present
- [ ] `test_modulation_source_methods_exist` - All required methods present
- [ ] `test_boxed_audio_element_type_alias` - Type alias works correctly
- [ ] `test_boxed_modulation_source_type_alias` - Type alias works correctly
- [ ] `test_trait_send_requirement` - Traits are Send for thread safety

### 2. Elements Tests (331 tests) - `src/elements.rs`

#### 2.1 SoundElement Tests (150+ tests)

**Defaults & Initialization:**
- [ ] `test_frequency_default_440` - Default frequency is 440.0 Hz
- [ ] `test_sample_rate_default_44100` - Default sample rate is 44100
- [ ] `test_name_includes_sound_element` - Name contains "SoundElement"
- [ ] `test_name_is_unique` - Each instance has unique name
- [ ] `test_phase_default_zero` - Default phase is 0.0
- [ ] `test_scale_default_one` - Default scale is 1.0
- [ ] `test_custom_frequency` - Can set custom frequency
- [ ] `test_custom_sample_rate` - Can set custom sample rate
- [ ] `test_custom_phase` - Can set custom phase
- [ ] `test_custom_scale` - Can set custom scale

**Validation:**
- [ ] `test_zero_frequency_error` - Frequency=0 raises error
- [ ] `test_negative_frequency_error` - Negative frequency raises error
- [ ] `test_zero_sample_rate_error` - Sample rate=0 raises error
- [ ] `test_negative_sample_rate_error` - Negative sample rate raises error

**Sample Generation:**
- [ ] `test_sample_without_set_on_returns_zero` - Returns 0.0 when off
- [ ] `test_sample_with_set_on_returns_sine` - Generates sine wave when on
- [ ] `test_sample_phase_progression` - Phase advances correctly
- [ ] `test_sample_with_phase_offset` - Phase offset works correctly
- [ ] `test_sample_with_scale` - Scale multiplies output
- [ ] `test_sample_frequency_accuracy` - Frequency is accurate
- [ ] `test_sample_wraps_at_2pi` - Phase wraps at 2π

**State Management:**
- [ ] `test_set_on_activates` - set_on() activates element
- [ ] `test_set_off_deactivates` - set_off() deactivates element
- [ ] `test_set_off_graceful_shutdown` - Graceful zero-crossing shutdown
- [ ] `test_settled_off_flag` - settled_off flag works correctly

**MIDI Conversion:**
- [ ] `test_midi_note_a4_is_440` - MIDI note 69 = 440 Hz
- [ ] `test_midi_note_a5_is_880` - MIDI note 81 = 880 Hz
- [ ] `test_midi_note_c4_is_261_63` - MIDI note 60 = 261.63 Hz
- [ ] `test_midi_key_from_freq_440` - 440 Hz = MIDI 69
- [ ] `test_midi_key_from_freq_880` - 880 Hz = MIDI 81
- [ ] `test_midi_note_microtonal` - Microtonal steps work

**Message Bus:**
- [ ] `test_msg_get_frequency` - Can get frequency via msg
- [ ] `test_msg_set_frequency` - Can set frequency via msg
- [ ] `test_msg_get_sample_rate` - Can get sample rate via msg
- [ ] `test_msg_set_sample_rate` - Can set sample rate via msg
- [ ] `test_msg_get_phase` - Can get phase via msg
- [ ] `test_msg_set_phase` - Can set phase via msg
- [ ] `test_msg_get_scale` - Can get scale via msg
- [ ] `test_msg_set_scale` - Can set scale via msg
- [ ] `test_msg_sample` - Can sample via msg
- [ ] `test_msg_invalid_command` - Invalid commands handled

**Serialization:**
- [ ] `test_dump_contains_all_fields` - dump() includes all state
- [ ] `test_dump_frequency` - Frequency in dump
- [ ] `test_dump_sample_rate` - Sample rate in dump
- [ ] `test_dump_phase` - Phase in dump
- [ ] `test_dump_scale` - Scale in dump
- [ ] `test_dump_name` - Name in dump

#### 2.2 MultiplyElements Tests (40+ tests)

**Initialization:**
- [ ] `test_multiply_default_type` - Type is "MultiplyElements"
- [ ] `test_multiply_default_scale` - Default scale is 1.0
- [ ] `test_multiply_with_no_inputs` - Works with no inputs
- [ ] `test_multiply_with_one_input` - Works with one input
- [ ] `test_multiply_with_two_inputs` - Works with two inputs

**Ring Modulation:**
- [ ] `test_multiply_ring_modulation` - A * B produces ring modulation
- [ ] `test_multiply_zero_input` - Multiplying by zero gives zero
- [ ] `test_multiply_one_input` - Multiplying by one preserves signal
- [ ] `test_multiply_negative_input` - Negative values work correctly

**Message Bus:**
- [ ] `test_msg_multiply_sample` - Can sample via msg
- [ ] `test_msg_multiply_set_a` - Can set input A via msg
- [ ] `test_msg_multiply_set_b` - Can set input B via msg

#### 2.3 SumElements Tests (40+ tests)

**Initialization:**
- [ ] `test_sum_default_type` - Type is "SumElements"
- [ ] `test_sum_default_scale` - Default scale is 0.5
- [ ] `test_sum_with_no_inputs` - Works with no inputs
- [ ] `test_sum_with_one_input` - Works with one input
- [ ] `test_sum_with_two_inputs` - Works with two inputs

**Addition:**
- [ ] `test_sum_adds_signals` - A + B produces sum
- [ ] `test_sum_scale_prevents_clipping` - Scale=0.5 prevents clipping
- [ ] `test_sum_custom_scale` - Custom scale works

**Message Bus:**
- [ ] `test_msg_sum_sample` - Can sample via msg
- [ ] `test_msg_sum_set_a` - Can set input A via msg
- [ ] `test_msg_sum_set_b` - Can set input B via msg

#### 2.4 MixElements Tests (40+ tests)

**Initialization:**
- [ ] `test_mix_default_type` - Type is "MixElements"
- [ ] `test_mix_formula` - Uses A + B - A*B formula

**Mixing:**
- [ ] `test_mix_prevents_clipping` - Formula prevents clipping
- [ ] `test_mix_with_no_inputs` - Works with no inputs
- [ ] `test_mix_with_one_input` - Works with one input
- [ ] `test_mix_with_two_inputs` - Works with two inputs

#### 2.5 Pluck Tests (40+ tests)

**Initialization:**
- [ ] `test_pluck_default_type` - Type is "Pluck"
- [ ] `test_pluck_default_lambda` - Default lambda_dc
- [ ] `test_pluck_default_stop` - Default stop duration
- [ ] `test_pluck_zero_sample_rate_error` - Zero sample rate raises error

**Envelope:**
- [ ] `test_pluck_exponential_decay` - Exponential decay curve
- [ ] `test_pluck_sample_pluck_arms` - sample_pluck() arms envelope
- [ ] `test_pluck_retrigger` - Can retrigger envelope
- [ ] `test_pluck_stop_duration` - Stop duration works correctly
- [ ] `test_pluck_lambda_dc_controls_decay` - lambda_dc controls decay rate

#### 2.6 FixedAttenuate Tests (20+ tests)

**Initialization:**
- [ ] `test_fixed_attenuate_type` - Type is "FixedAttenuate"
- [ ] `test_fixed_attenuate_default_scale` - Default scale

**Attenuation:**
- [ ] `test_fixed_attenuate_multiplies` - Multiplies input by scale
- [ ] `test_fixed_attenuate_with_no_input` - Works with no input

### 3. Oscillators Tests (49 tests) - `src/oscillators.rs`

#### 3.1 SawtoothElement Tests (15+ tests)

**Initialization:**
- [ ] `test_sawtooth_creation` - Can create sawtooth
- [ ] `test_sawtooth_default_frequency` - Default frequency
- [ ] `test_sawtooth_validation` - Validates parameters

**Waveform:**
- [ ] `test_sawtooth_sample_range` - Output in [-1, 1]
- [ ] `test_sawtooth_ramp_shape` - Linear ramp shape
- [ ] `test_sawtooth_frequency_accuracy` - Frequency is accurate
- [ ] `test_sawtooth_rich_harmonics` - Contains harmonics

#### 3.2 SquareElement Tests (17+ tests)

**Initialization:**
- [ ] `test_square_creation` - Can create square wave
- [ ] `test_square_default_duty_cycle` - Default duty cycle 0.5
- [ ] `test_square_validation` - Validates parameters
- [ ] `test_invalid_duty_cycle` - Duty cycle validation

**Waveform:**
- [ ] `test_square_sample_range` - Output in [-1, 1]
- [ ] `test_square_pwm` - PWM works correctly
- [ ] `test_square_duty_cycle_50` - 50% duty cycle
- [ ] `test_square_duty_cycle_25` - 25% duty cycle
- [ ] `test_square_duty_cycle_75` - 75% duty cycle

#### 3.3 WhiteNoiseElement Tests (17+ tests)

**Initialization:**
- [ ] `test_white_noise_creation` - Can create noise
- [ ] `test_white_noise_with_seed` - Seed works
- [ ] `test_white_noise_without_seed` - Random seed works

**Noise:**
- [ ] `test_white_noise_sample_range` - Output in [-1, 1]
- [ ] `test_white_noise_reproducibility` - Seed produces same sequence
- [ ] `test_white_noise_randomness` - Different seeds produce different sequences
- [ ] `test_white_noise_distribution` - Uniform distribution

### 4. Modulation Tests (51 tests) - `src/modulation.rs`

#### 4.1 LFO Tests (15+ tests)

**Initialization:**
- [ ] `test_lfo_creation` - Can create LFO
- [ ] `test_lfo_default_rate` - Default rate
- [ ] `test_lfo_default_depth` - Default depth
- [ ] `test_lfo_default_waveform` - Default waveform

**Modulation:**
- [ ] `test_lfo_sine_waveform` - Sine waveform works
- [ ] `test_lfo_triangle_waveform` - Triangle waveform works
- [ ] `test_lfo_sawtooth_waveform` - Sawtooth waveform works
- [ ] `test_lfo_square_waveform` - Square waveform works
- [ ] `test_lfo_rate_controls_speed` - Rate controls speed
- [ ] `test_lfo_depth_controls_amplitude` - Depth controls amplitude

#### 4.2 ADSR Tests (18+ tests)

**Initialization:**
- [ ] `test_adsr_creation` - Can create ADSR
- [ ] `test_adsr_default_values` - Default ADSR values

**Envelope Phases:**
- [ ] `test_adsr_attack_phase` - Attack phase works
- [ ] `test_adsr_decay_phase` - Decay phase works
- [ ] `test_adsr_sustain_phase` - Sustain phase works
- [ ] `test_adsr_release_phase` - Release phase works
- [ ] `test_adsr_full_cycle` - Full ADSR cycle
- [ ] `test_adsr_retrigger` - Can retrigger envelope

#### 4.3 FrequencyModulation Tests (10+ tests)

**Initialization:**
- [ ] `test_fm_creation` - Can create FM
- [ ] `test_fm_carrier_modulator` - Carrier and modulator work

**FM Synthesis:**
- [ ] `test_fm_modulation_depth` - Modulation depth works
- [ ] `test_fm_sidebands` - Produces sidebands
- [ ] `test_fm_hierarchical` - Hierarchical FM works

#### 4.4 EnvelopedElement Tests (8+ tests)

**Initialization:**
- [ ] `test_enveloped_creation` - Can create enveloped element
- [ ] `test_enveloped_applies_envelope` - Envelope applied to signal

### 5. Filters Tests (24 tests) - `src/filters.rs`

#### 5.1 BiquadFilter Tests (24 tests)

**Initialization:**
- [ ] `test_biquad_creation` - Can create filter
- [ ] `test_biquad_default_type` - Default filter type

**Filter Types:**
- [ ] `test_lowpass_filter` - Lowpass works
- [ ] `test_highpass_filter` - Highpass works
- [ ] `test_bandpass_filter` - Bandpass works
- [ ] `test_notch_filter` - Notch works
- [ ] `test_peak_filter` - Peak works
- [ ] `test_lowshelf_filter` - Low shelf works
- [ ] `test_highshelf_filter` - High shelf works

**Parameters:**
- [ ] `test_cutoff_frequency` - Cutoff frequency works
- [ ] `test_q_factor` - Q factor works
- [ ] `test_gain` - Gain works

### 6. Music Tests (103 tests) - `src/music.rs`

#### 6.1 Chord Tests (60+ tests)

**Initialization:**
- [ ] `test_chord_creation` - Can create chord
- [ ] `test_chord_from_note_spec` - Can create from (octave, root, quality)

**Chord Qualities:**
- [ ] `test_major_chord` - Major chord intervals
- [ ] `test_minor_chord` - Minor chord intervals
- [ ] `test_diminished_chord` - Diminished chord intervals
- [ ] `test_augmented_chord` - Augmented chord intervals
- [ ] `test_major7_chord` - Major 7th chord
- [ ] `test_minor7_chord` - Minor 7th chord
- [ ] `test_dominant7_chord` - Dominant 7th chord
- [ ] `test_9th_chord` - 9th chord
- [ ] `test_11th_chord` - 11th chord
- [ ] `test_13th_chord` - 13th chord

**Slash Bass:**
- [ ] `test_slash_bass_major` - Major with slash bass
- [ ] `test_slash_bass_minor` - Minor with slash bass

**Omit Notation:**
- [ ] `test_omit_5th` - Omit 5th works
- [ ] `test_omit_3rd` - Omit 3rd works
- [ ] `test_omit_multiple` - Omit multiple notes

**Combined:**
- [ ] `test_slash_bass_with_omit` - Slash bass + omit

#### 6.2 Instrument Tests (43+ tests)

**Initialization:**
- [ ] `test_instrument_creation` - Can create instrument
- [ ] `test_instrument_add_chord` - Can add chords
- [ ] `test_instrument_from_chord_list` - Can create from list

### 7. Sequencer Tests (190 tests) - `src/sequencer.rs`

#### 7.1 Event Tests (40+ tests)

**Initialization:**
- [ ] `test_event_creation` - Can create event
- [ ] `test_event_ptime` - ptime works correctly

**Event Types:**
- [ ] `test_am_chord_event` - AmChord event works
- [ ] `test_am_exception_event` - AmException event works
- [ ] `test_am_lyric_event` - AmLyric event works
- [ ] `test_am_msg_event` - AmMSG event works

#### 7.2 Channel Tests (50+ tests)

**Initialization:**
- [ ] `test_channel_creation` - Can create channel
- [ ] `test_channel_add_event` - Can add events

**Event Management:**
- [ ] `test_channel_sorted_by_ptime` - Events sorted by ptime
- [ ] `test_channel_duplicate_chord_error` - Duplicate AmChord at same ptime errors
- [ ] `test_channel_one_active_chord` - Only one active chord at a time

#### 7.3 Sequencer Tests (100+ tests)

**Initialization:**
- [ ] `test_sequencer_creation` - Can create sequencer
- [ ] `test_sequencer_add_channel` - Can add channels

**Sample Generation:**
- [ ] `test_sequencer_sample` - sample() returns list of dicts
- [ ] `test_sequencer_sample_accurate_timing` - Sample-accurate timing
- [ ] `test_sequencer_multi_channel` - Multiple channels work

**Event Processing:**
- [ ] `test_sequencer_event_queue` - Event queue works
- [ ] `test_sequencer_process_events` - Event processing works

### 8. I/O Elements Tests (31 tests) - `src/io_elements.rs`

#### 8.1 WAVFileElement Tests (20+ tests)

**Initialization:**
- [ ] `test_wav_file_creation` - Can create WAV file element
- [ ] `test_wav_file_load` - Can load WAV file

**Playback:**
- [ ] `test_wav_file_sample` - Can sample from WAV
- [ ] `test_wav_file_loop` - Looping works
- [ ] `test_wav_file_no_loop` - Non-looping works
- [ ] `test_wav_file_finished` - is_finished() works

#### 8.2 DeviceInputElement Tests (11+ tests)

**Initialization:**
- [ ] `test_device_input_creation` - Can create device input
- [ ] `test_device_input_placeholder` - Placeholder implementation

### 9. Util Tests (79 tests) - `src/util.rs`

**Psychoacoustic Analysis:**
- [ ] `test_wav_to_chord` - WAV to chord conversion
- [ ] `test_array_to_chord` - Array to chord conversion
- [ ] `test_fft_analysis` - FFT analysis works
- [ ] `test_bark_scale` - Bark scale conversion
- [ ] `test_masking_threshold` - Masking threshold calculation
- [ ] `test_tonality_estimation` - Tonality estimation
- [ ] `test_signal_to_mask_ratio` - SMR calculation

## Implementation Strategy

### Phase 1: Core Infrastructure (Priority: HIGH)
1. Implement message-bus helpers in `src/test_helpers.rs`
2. Implement protocol tests
3. Implement basic element tests (SoundElement creation, validation)

### Phase 2: Element Tests (Priority: HIGH)
1. Complete SoundElement tests (sample generation, state management)
2. Implement combinator tests (Multiply, Sum, Mix)
3. Implement Pluck and FixedAttenuate tests

### Phase 3: Oscillator & Modulation Tests (Priority: HIGH)
1. Implement oscillator tests (Sawtooth, Square, WhiteNoise)
2. Implement modulation tests (LFO, ADSR, FM, EnvelopedElement)
3. Implement filter tests (BiquadFilter)

### Phase 4: High-Level Tests (Priority: MEDIUM)
1. Implement music tests (Chord, Instrument)
2. Implement sequencer tests (Event, Channel, Sequencer)

### Phase 5: I/O & Util Tests (Priority: LOW)
1. Implement I/O tests (WAVFileElement, DeviceInputElement)
2. Implement util tests (psychoacoustic analysis)

## Message-Bus Test Patterns

### Pattern 1: Simple Property Access
```rust
let mut elem = SoundElement::new(440.0, 44100, None, 0.0, 1.0).unwrap();
let msg = HashMap::from([
    ("command".to_string(), vec!["get_frequency".to_string()])
]);
let response = elem.msg(msg);
let freq: f64 = response.get("frequency").unwrap().parse().unwrap();
assert_eq!(freq, 440.0);
```

### Pattern 2: Property Modification
```rust
let mut elem = SoundElement::new(440.0, 44100, None, 0.0, 1.0).unwrap();
let msg = HashMap::from([
    ("command".to_string(), vec!["set_frequency".to_string(), "880.0".to_string()])
]);
elem.msg(msg);
// Verify with get
let verify_msg = HashMap::from([
    ("command".to_string(), vec!["get_frequency".to_string()])
]);
let response = elem.msg(verify_msg);
let freq: f64 = response.get("frequency").unwrap().parse().unwrap();
assert_eq!(freq, 880.0);
```

### Pattern 3: Sample Generation
```rust
let mut elem = SoundElement::new(440.0, 44100, None, 0.0, 1.0).unwrap();
elem.set_on();
let msg = HashMap::from([
    ("command".to_string(), vec!["sample".to_string()])
]);
let response = elem.msg(msg);
let sample: f64 = response.get("sample").unwrap().parse().unwrap();
assert!(sample >= -1.0 && sample <= 1.0);
```

## Success Criteria

- [ ] All 871 test cases mapped to Rust equivalents
- [ ] Message-bus pattern implemented for all element types
- [ ] Tests run without PyO3/Python dependencies
- [ ] All tests pass with `cargo test`
- [ ] Test coverage matches Python suite functionality
- [ ] Documentation explains message-bus pattern
