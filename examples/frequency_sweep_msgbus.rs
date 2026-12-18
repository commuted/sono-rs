//! Frequency Sweep Example using Message Bus
//!
//! This example demonstrates:
//! 1. Direct Rust API for instantiation (hierarchical access)
//! 2. Message bus for runtime control (instance-based access)
//! 3. Gradual frequency sweep from 200Hz to 880Hz over 5 seconds
//!
//! Run with: cargo run --example frequency_sweep_msgbus --features realtime-audio

use sonor::elements::SoundElement;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[cfg(feature = "realtime-audio")]
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(not(feature = "realtime-audio"))]
    {
        eprintln!("This example requires the 'realtime-audio' feature.");
        eprintln!("Run with: cargo run --example frequency_sweep_msgbus --features realtime-audio");
        return Ok(());
    }

    #[cfg(feature = "realtime-audio")]
    {
        println!("=== Frequency Sweep Example ===");
        println!("Demonstrating hierarchical access (instantiation) + msg bus (control)");
        println!();

        // 1. Create SoundElement using direct Rust API (hierarchical access)
        let mut elem = SoundElement::new_rust(200.0, 44100, None, 0.0, 0.5)?;
        elem.set_on_rust();
        
        let elem_name = elem.get_name();
        println!("Created SoundElement: {}", elem_name);
        println!("Initial frequency: {}Hz", elem.get_frequency());
        println!();
        
        // Wrap in Arc<Mutex<>> for shared access
        let elem = Arc::new(Mutex::new(elem));
        let elem_clone = Arc::clone(&elem);

        // Setup audio output
        let host = cpal::default_host();
        let device = host.default_output_device()
            .ok_or("No output device available")?;
        
        println!("Output device: {}", device.name()?);
        
        let config = device.default_output_config()?;
        let sample_rate = config.sample_rate().0;
        let channels = config.channels();
        
        println!("Sample rate: {}Hz", sample_rate);
        println!("Channels: {}", channels);
        println!();

        // Sweep parameters
        let duration_seconds = 5.0;
        let start_freq = 200.0;
        let end_freq = 880.0;
        let total_samples = (sample_rate as f64 * duration_seconds) as usize;
        let update_interval = sample_rate as usize / 100; // Update 100 times per second
        
        println!("Sweeping from {}Hz to {}Hz over {} seconds", start_freq, end_freq, duration_seconds);
        println!("Press Ctrl+C to stop");
        println!();

        let mut sample_count = 0;
        let mut last_update = 0;

        let stream = device.build_output_stream(
            &config.into(),
            move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                let mut elem = elem_clone.lock().unwrap();
                
                for frame in data.chunks_mut(channels as usize) {
                    // 2. Use message bus to update frequency (instance-based access)
                    if sample_count - last_update >= update_interval && sample_count < total_samples {
                        let progress = sample_count as f64 / total_samples as f64;
                        let current_freq = start_freq + (end_freq - start_freq) * progress;
                        
                        // Create message for this specific instance
                        let mut msg = HashMap::new();
                        msg.insert(elem_name.clone(), format!("set_frequency:{}", current_freq));
                        
                        // Send message through msg bus
                        elem.msg(msg);
                        
                        last_update = sample_count;
                        
                        // Print progress
                        if sample_count % (sample_rate as usize / 10) == 0 {
                            println!("Progress: {:.1}% - Frequency: {:.1}Hz", 
                                progress * 100.0, current_freq);
                        }
                    }

                    // Generate sample
                    let sample = elem.sample_rust() as f32;
                    
                    // Write to all channels
                    for channel_sample in frame.iter_mut() {
                        *channel_sample = sample;
                    }
                    
                    sample_count += 1;
                    
                    // Stop after duration
                    if sample_count >= total_samples {
                        elem.set_off_rust();
                    }
                }
            },
            |err| eprintln!("Stream error: {}", err),
            None,
        )?;

        stream.play()?;

        // Wait for sweep to complete
        std::thread::sleep(std::time::Duration::from_secs_f64(duration_seconds + 0.5));

        println!();
        println!("Sweep complete!");
        
        let final_freq = elem.lock().unwrap().get_frequency();
        println!("Final frequency: {}Hz", final_freq);
        
        Ok(())
    }
}
