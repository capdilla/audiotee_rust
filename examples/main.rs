use audiotee::{AudioTee, AudioTeeOptions, LogLevel};
use std::fs::{self, File};
use std::io::Write;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

fn main() {
    // --- CONFIGURATION SETUP ---
    // Build the options struct that tells the AudioTee binary how to behave.
    // Each field is an Option<T>; Some(value) means we pass it, None means we omit it.
    // Static demo configuration (adjust values here as needed)
    let options = AudioTeeOptions {
        sample_rate: Some(16_000), // Capture audio at 16 kHz (speech-friendly sample rate)
        chunk_duration_ms: Some(1000), // Request chunks of ~1000 ms (1 second) from the binary
        mute: Some(false), // Set to true to mute system output while capturing (if supported)
        include_processes: None, // You could list specific process IDs to include here
        exclude_processes: None, // Or process IDs to exclude here
    };

    println!("Starting AudioTee with options: {:?}", options); // Show configuration for debugging

    // Capture binary path before moving options into the AudioTee instance so we can still inspect it.
    // let bin_path_effective = options.binary_path.clone().unwrap_or_else(|| "".into());

    // --- AUDIO BUFFER SETUP ---
    // We accumulate raw PCM bytes in memory, then convert to a WAV file when capture stops.
    let audio_buffer: Arc<Mutex<Vec<u8>>> = Arc::new(Mutex::new(Vec::new()));
    let audio_buffer_for_interval = Arc::clone(&audio_buffer); // Clone Arc for periodic saving
    // Ensure output directory exists. Early return if we can't create it.
    if let Err(e) = fs::create_dir_all("audios") {
        eprintln!("Failed to create audios directory: {e}");
        return;
    }

    // --- EVENT HANDLER REGISTRATION ---
    // Build the AudioTee instance and chain handler registrations.
    // Each handler is a closure (anonymous function) executed when the event fires.
    let mut tee = AudioTee::new(options)
        .on_start(|| println!("[start] stream started")) // Fired when the underlying binary signals capture start.
        .on_stop(move || {
            println!("[stop] stream stopped; writing WAV file...");
        })
        .on_error(|e| eprintln!("[error] {e}")) // Any error emitted by the binary or parser.
        .on_log(|level, data| match level {
            // Informational or debug log messages from stderr JSON.
            LogLevel::Info => println!("[info] {}", data.message),
            LogLevel::Debug => println!("[debug] {}", data.message),
        })
        .on_data(move |chunk| {
            // Raw audio bytes received from stdout.
            let mut buf = audio_buffer.lock().unwrap(); // Lock buffer mutably to append.
            buf.extend_from_slice(&chunk.data); // Append this chunk's bytes.
            // println!("[data] accumulated {} total bytes", buf.len()); // Progress feedback.
        });

    let counter = Arc::new(Mutex::new(0));
    let counter_for_interval = Arc::clone(&counter);

    // Use the pre-created clone for the interval function
    set_interval(
        move || {
            let mut counter = counter_for_interval.lock().unwrap();
            *counter += 1;
            println!("Saving file...");

            // Clone the data while holding the lock, then release it before writing
            let data = {
                let buffer = audio_buffer_for_interval.lock().unwrap();
                buffer.clone() // Clone the Vec so we can release the lock
            }; // Lock is released here

            if data.is_empty() {
                println!("No audio data captured; skipping WAV write.");
                return; // Nothing to write; avoid creating an empty WAV.
            }

            let wav_output_path = &format!("audios/combined_{}.wav", counter);
            // Attempt to write WAV using the helper below.
            if let Err(e) = write_wav(wav_output_path, 16_000, 1, &data) {
                eprintln!("Failed to write WAV: {e}");
            } else {
                println!(
                    "WAV written to {wav_output_path} ({} bytes raw)",
                    data.len()
                );
            }
        },
        5000,
    );

    // --- START CAPTURE ---
    // Attempt to spawn the audiotee binary; handle success or error.
    match tee.start() {
        Ok(_) => {
            println!("AudioTee started. Press Ctrl+C to stop (buffering raw PCM for WAV)...");
            // Flag shared with Ctrl+C handler to indicate when user wants to terminate.
            let running = Arc::new(Mutex::new(true));
            // let running_flag = Arc::clone(&running);
            // Mutable reference to the tee instance for loop checks and eventual stop.
            let mut tee_ref = &mut tee;
            // Register Ctrl+C (SIGINT) handler. When user hits Ctrl+C, we flip the 'running' flag.
            // ctrlc::set_handler(move || {
            //     let mut r = running_flag.lock().unwrap();
            //     if *r {
            //         // Only print message first time.
            //         println!("\nInterrupt received. Stopping...");
            //     }
            //     *r = false; // Signal main loop to exit.
            // })
            // .expect("Failed to set Ctrl+C handler");

            // Track when capture started, can be used for periodic status or timeout logic.
            let start_time = Instant::now();
            // Loop until user requests stop OR the AudioTee process stops itself.
            while *running.lock().unwrap() && tee_ref.is_active() {
                std::thread::sleep(Duration::from_millis(200)); // Sleep a short period to avoid busy-wait.
                // Example periodic status (disabled to avoid spam):
                if start_time.elapsed().as_secs() % 10 == 0 {
                    // Could print bitrate or buffer size here; omitted for cleanliness.
                }
            }

            // If still active when loop ends (user triggered stop), request graceful shutdown.
            if tee_ref.is_active() {
                if let Err(e) = tee_ref.stop() {
                    eprintln!("Stop error: {e}");
                }
            }
        }
        Err(e) => {
            eprintln!("Failed to start AudioTee: {e}"); // Startup error: tell user.
        }
    }
}

// Write a little-endian PCM buffer as a WAV file.
// Assumes 16-bit signed little-endian samples.
fn write_wav(path: &str, sample_rate: u32, channels: u16, pcm: &[u8]) -> std::io::Result<()> {
    // --- WAV HEADER CONSTRUCTION ---
    // We craft a minimal PCM WAV header (RIFF) then append raw audio bytes.
    let bits_per_sample: u16 = 16; // 16-bit samples assumed.
    let byte_rate: u32 = sample_rate * channels as u32 * (bits_per_sample as u32 / 8); // bytes per second.
    let block_align: u16 = channels * (bits_per_sample / 8); // bytes per sample frame.
    let data_chunk_size = pcm.len() as u32; // size of the audio payload.
    // Size of entire file minus the first 8 bytes (RIFF descriptor): 4 ("WAVE") + fmt chunk + data chunk.
    let riff_chunk_size = 4 + (8 + 16) + (8 + data_chunk_size);

    let mut f = File::create(path)?; // Create / overwrite output file.
    // RIFF chunk descriptor
    f.write_all(b"RIFF")?; // Chunk ID.
    f.write_all(&riff_chunk_size.to_le_bytes())?; // Total size.
    f.write_all(b"WAVE")?; // Format.
    // fmt subchunk (PCM format description)
    f.write_all(b"fmt ")?; // Subchunk ID.
    f.write_all(&16u32.to_le_bytes())?; // Subchunk size (16 for PCM).
    f.write_all(&1u16.to_le_bytes())?; // Audio format (1 = PCM).
    f.write_all(&channels.to_le_bytes())?; // Number of channels.
    f.write_all(&sample_rate.to_le_bytes())?; // Samples per second.
    f.write_all(&byte_rate.to_le_bytes())?; // Bytes per second.
    f.write_all(&block_align.to_le_bytes())?; // Block align.
    f.write_all(&bits_per_sample.to_le_bytes())?; // Bits per sample.
    // data subchunk (actual audio bytes)
    f.write_all(b"data")?; // Data chunk ID.
    f.write_all(&data_chunk_size.to_le_bytes())?; // Data size.
    f.write_all(pcm)?; // Payload.
    Ok(())
}

fn set_interval<F>(mut f: F, ms: u64)
where
    F: FnMut() + Send + 'static,
{
    std::thread::spawn(move || {
        loop {
            std::thread::sleep(Duration::from_millis(ms));
            f();
        }
    });
}
