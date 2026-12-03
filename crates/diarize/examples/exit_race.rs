//! Reproduces KNOWN_ISSUES X25 outside the app: threads compute speaker
//! embeddings (sherpa-onnx, C++) while the process exits.
//!
//!   cargo run -p diarize --example exit_race -- MODELS_DIR exit|_exit [threads] [ms]
//!
//! `exit` leaves like the app did until 4 Dec 2026 (`exit()` runs the C++
//! static destructors while the threads still run C++ code); `_exit` like
//! `src-tauri/src/quit.rs` does now. Run it in a loop and count the aborts
//! (exit status 134): `scripts/test-exit-race.sh`.

use std::time::Duration;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let models_dir = args.get(1).expect("models dir");
    let how = args.get(2).map(String::as_str).unwrap_or("exit");
    let threads: usize = args.get(3).and_then(|s| s.parse().ok()).unwrap_or(4);
    let ms: u64 = args.get(4).and_then(|s| s.parse().ok()).unwrap_or(400);

    let mut config = diarize::DiarizeConfig::new(std::path::PathBuf::from(models_dir));
    config.allow_download = false;
    config.num_threads = 1;
    for i in 0..threads {
        let config = config.clone();
        std::thread::spawn(move || {
            let embedder = diarize::SpeakerEmbedder::new(&config).expect("speaker model");
            // Made-up audio: a two-tone signal, 3 s at 16 kHz.
            let audio: Vec<f32> = (0..48_000)
                .map(|n| {
                    let t = n as f32 / 16_000.0;
                    0.1 * (t * 220.0 * (i + 1) as f32 * std::f32::consts::TAU).sin()
                        + 0.05 * (t * 1_300.0 * std::f32::consts::TAU).sin()
                })
                .collect();
            loop {
                let _ = embedder.embed(&audio);
            }
        });
    }
    std::thread::sleep(Duration::from_millis(ms));
    match how {
        // SAFETY: only ends the process.
        "_exit" => unsafe { libc_exit(0) },
        _ => std::process::exit(0),
    }
}

extern "C" {
    #[link_name = "_exit"]
    fn libc_exit(code: i32) -> !;
}
