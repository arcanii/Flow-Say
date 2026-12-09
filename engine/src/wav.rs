//! `-o`'s WAV: RIFF's header and 16-bit samples, one channel, at Kokoro's
//! 24 kHz, as anything that plays sound reads it (the Mac's `afplay`,
//! QuickTime, a browser).

use std::io;
use std::path::Path;

/// `samples` (−1 to 1) at `rate` a second as a WAV's bytes.
pub fn bytes(samples: &[f32], rate: u32) -> Vec<u8> {
    let data = (samples.len() * 2) as u32;
    let mut wav = Vec::with_capacity(44 + data as usize);
    wav.extend(b"RIFF");
    wav.extend((36 + data).to_le_bytes());
    wav.extend(b"WAVE");
    wav.extend(b"fmt ");
    wav.extend(16u32.to_le_bytes());
    // PCM, one channel, the rate, bytes a second, bytes a frame, bits.
    wav.extend(1u16.to_le_bytes());
    wav.extend(1u16.to_le_bytes());
    wav.extend(rate.to_le_bytes());
    wav.extend((rate * 2).to_le_bytes());
    wav.extend(2u16.to_le_bytes());
    wav.extend(16u16.to_le_bytes());
    wav.extend(b"data");
    wav.extend(data.to_le_bytes());
    for sample in samples {
        let sample = if sample.is_finite() { sample.clamp(-1.0, 1.0) } else { 0.0 };
        wav.extend(((sample * 32767.0).round() as i16).to_le_bytes());
    }
    wav
}

/// Whether `-o` names a WAV, the one kind of file written: `.wav` in any
/// case. On the Mac, the others go to its own `say` (`say`'s `handoff`).
pub fn is_named(path: &Path) -> bool {
    path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("wav"))
}

/// Writes `samples` to `path` as a WAV, in place of what's there, as the
/// Mac's `say -o` does.
pub fn write(path: &Path, samples: &[f32], rate: u32) -> io::Result<()> {
    std::fs::write(path, bytes(samples, rate))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_header_says_pcm_one_channel_sixteen_bits_at_the_rate() {
        let wav = bytes(&[0.0; 3], 24_000);
        assert_eq!(wav.len(), 44 + 6);
        assert_eq!(&wav[..4], b"RIFF");
        assert_eq!(u32::from_le_bytes(wav[4..8].try_into().unwrap()), 42);
        assert_eq!(&wav[8..16], b"WAVEfmt ");
        assert_eq!(wav[20..24], [1, 0, 1, 0]);
        assert_eq!(u32::from_le_bytes(wav[24..28].try_into().unwrap()), 24_000);
        assert_eq!(u32::from_le_bytes(wav[28..32].try_into().unwrap()), 48_000);
        assert_eq!(wav[32..36], [2, 0, 16, 0]);
        assert_eq!(&wav[36..40], b"data");
        assert_eq!(u32::from_le_bytes(wav[40..44].try_into().unwrap()), 6);
    }

    #[test]
    fn samples_are_scaled_to_sixteen_bits_and_kept_in_range() {
        let wav = bytes(&[0.0, 1.0, -1.0, 0.5, 2.0, -7.0, f32::NAN], 24_000);
        let samples: Vec<i16> = wav[44..].chunks(2).map(|pair| i16::from_le_bytes([pair[0], pair[1]])).collect();
        assert_eq!(samples, [0, 32767, -32767, 16384, 32767, -32767, 0]);
    }

    #[test]
    fn only_a_name_ending_in_wav_is_a_wav() {
        assert!(is_named(Path::new("out.wav")) && is_named(Path::new("OUT.WAV")));
        assert!(!is_named(Path::new("out.aiff")) && !is_named(Path::new("wav")) && !is_named(Path::new("out")));
    }
}
