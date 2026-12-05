//! Mono 16 kHz speech to Ogg Opus (RFC 7845), for uploading the sound of
//! dictations ("Auch den Ton meiner Diktate"). Opus at 32 kbit/s is under
//! a third of the FLAC Sokki sends otherwise; measurements in
//! docs/research/optin-nudge-2026-12.md ("5 Dec 2026").

use anyhow::{anyhow, Result};
use opusic_sys as ffi;

/// Speech bitrate. 32 kbit/s: 3.5 KB a second against FLAC's 12.3 KB on
/// 61 dictations; Sokki's transcript of it differs from the FLAC's in 1.7 %
/// of words (24 kbit/s: 2.7 KB, 2.3 %; 48 kbit/s: 5.1 KB, 1.1 %; see the note).
pub const SPEECH_BITRATE: i32 = 32_000;
const RATE: i32 = 16_000;
/// 20 ms frames.
const FRAME: usize = 320;

/// Encodes `samples` (mono, 16 kHz, -1..1) as an Ogg Opus file in memory.
pub fn encode_ogg_opus(samples: &[f32], bitrate: i32) -> Result<Vec<u8>> {
    let mut err = 0;
    // SAFETY: plain libopus calls; the encoder is destroyed below on every path.
    let enc = unsafe { ffi::opus_encoder_create(RATE, 1, ffi::OPUS_APPLICATION_VOIP, &mut err) };
    if enc.is_null() || err != ffi::OPUS_OK {
        return Err(anyhow!("opus_encoder_create failed: {err}"));
    }
    let out = (|| {
        // SAFETY: `enc` is a live encoder; the requests take the documented argument types.
        let mut lookahead: i32 = 0;
        unsafe {
            if ffi::opus_encoder_ctl(enc, ffi::OPUS_SET_BITRATE_REQUEST, bitrate) != ffi::OPUS_OK {
                return Err(anyhow!("couldn't set the Opus bitrate"));
            }
            ffi::opus_encoder_ctl(
                enc,
                ffi::OPUS_GET_LOOKAHEAD_REQUEST,
                &mut lookahead as *mut i32,
            );
        }
        // Granule positions count 48 kHz samples (RFC 7845 §4).
        let pre_skip = (lookahead.max(0) * 3) as u16;
        // "SOKK"; one stream per file.
        let mut ogg = OggWriter::new(0x534f_4b4b);
        ogg.page(&opus_head(pre_skip), 0, BOS);
        ogg.page(&opus_tags(), 0, 0);
        let mut packet = vec![0u8; 4000];
        let frames = samples.len().div_ceil(FRAME).max(1);
        let mut buf = [0f32; FRAME];
        for i in 0..frames {
            let chunk =
                &samples[(i * FRAME).min(samples.len())..((i + 1) * FRAME).min(samples.len())];
            buf.fill(0.0);
            buf[..chunk.len()].copy_from_slice(chunk);
            // SAFETY: `buf` holds FRAME samples, `packet` its stated length.
            let n = unsafe {
                ffi::opus_encode_float(
                    enc,
                    buf.as_ptr(),
                    FRAME as i32,
                    packet.as_mut_ptr(),
                    packet.len() as i32,
                )
            };
            if n < 0 {
                return Err(anyhow!("opus_encode_float failed: {n}"));
            }
            let last = i + 1 == frames;
            // The last page's granule trims the padding (RFC 7845 §4.4).
            let granule = if last {
                pre_skip as u64 + samples.len() as u64 * 3
            } else {
                pre_skip as u64 + ((i + 1) * FRAME * 3) as u64
            };
            ogg.page(&packet[..n as usize], granule, if last { EOS } else { 0 });
        }
        Ok(ogg.bytes)
    })();
    // SAFETY: created above, not used after this.
    unsafe { ffi::opus_encoder_destroy(enc) };
    out
}

fn opus_head(pre_skip: u16) -> Vec<u8> {
    let mut h = b"OpusHead".to_vec();
    h.push(1); // version
    h.push(1); // channels
    h.extend_from_slice(&pre_skip.to_le_bytes());
    h.extend_from_slice(&(RATE as u32).to_le_bytes()); // input rate, informational
    h.extend_from_slice(&0i16.to_le_bytes()); // output gain
    h.push(0); // mapping family: mono/stereo
    h
}

fn opus_tags() -> Vec<u8> {
    let vendor = b"Sokki";
    let mut t = b"OpusTags".to_vec();
    t.extend_from_slice(&(vendor.len() as u32).to_le_bytes());
    t.extend_from_slice(vendor);
    t.extend_from_slice(&0u32.to_le_bytes()); // no comments
    t
}

const BOS: u8 = 0x02;
const EOS: u8 = 0x04;

/// One packet per page: Sokki's packets are far below a page's 64 KB.
struct OggWriter {
    bytes: Vec<u8>,
    serial: u32,
    seq: u32,
}

impl OggWriter {
    fn new(serial: u32) -> Self {
        Self {
            bytes: Vec::new(),
            serial,
            seq: 0,
        }
    }

    fn page(&mut self, packet: &[u8], granule: u64, flags: u8) {
        let mut lacing = vec![255u8; packet.len() / 255];
        lacing.push((packet.len() % 255) as u8);
        let start = self.bytes.len();
        let b = &mut self.bytes;
        b.extend_from_slice(b"OggS");
        b.push(0);
        b.push(flags);
        b.extend_from_slice(&granule.to_le_bytes());
        b.extend_from_slice(&self.serial.to_le_bytes());
        b.extend_from_slice(&self.seq.to_le_bytes());
        b.extend_from_slice(&[0; 4]); // CRC, filled in below
        b.push(lacing.len() as u8);
        b.extend_from_slice(&lacing);
        b.extend_from_slice(packet);
        let crc = ogg_crc(&b[start..]);
        b[start + 22..start + 26].copy_from_slice(&crc.to_le_bytes());
        self.seq += 1;
    }
}

/// Ogg's CRC-32: polynomial 0x04c11db7, no reflection, no final xor.
fn ogg_crc(data: &[u8]) -> u32 {
    let mut crc = 0u32;
    for &byte in data {
        crc ^= (byte as u32) << 24;
        for _ in 0..8 {
            crc = if crc & 0x8000_0000 != 0 {
                (crc << 1) ^ 0x04c1_1db7
            } else {
                crc << 1
            };
        }
    }
    crc
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A made-up tone sweep comes back from Sokki's own decoder about as
    /// long and as loud as it went in, at a fraction of FLAC's size.
    #[test]
    fn round_trips_through_sokkis_decoder() {
        let n = 16_000 * 3 + 123;
        let samples: Vec<f32> = (0..n)
            .map(|i| {
                let t = i as f32 / 16_000.0;
                0.4 * (2.0 * std::f32::consts::PI * (200.0 + 300.0 * t) * t).sin()
            })
            .collect();
        let bytes = encode_ogg_opus(&samples, SPEECH_BITRATE).unwrap();
        assert_eq!(&bytes[..4], b"OggS");
        // For a check with other tools (ffprobe): SOKKI_OPUS_OUT=<file>.
        if let Ok(out) = std::env::var("SOKKI_OPUS_OUT") {
            std::fs::write(out, &bytes).unwrap();
        }
        // 3 s at 32 kbit/s ≈ 12 KB, plus page headers.
        assert!(bytes.len() < 18_000, "{} bytes", bytes.len());
        let path =
            std::env::temp_dir().join(format!("sokki-opus-test-{}.opus", std::process::id()));
        std::fs::write(&path, &bytes).unwrap();
        let back = super::super::decode_audio_file(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        let diff = (back.len() as i64 - n as i64).abs();
        assert!(diff < 1_000, "decoded {} samples for {n}", back.len());
        let rms = |s: &[f32]| (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt();
        let (a, b) = (rms(&samples), rms(&back));
        assert!((a - b).abs() / a < 0.25, "rms {a} vs {b}");
    }

    #[test]
    fn crc_matches_a_known_ogg_value() {
        // The check value of Ogg's CRC (RFC 3533 §6) for "123456789"; ffmpeg
        // also reads the pages (checked by hand, 5 Dec 2026).
        assert_eq!(ogg_crc(b"123456789"), 0x89a1_897f);
    }
}
