// A recording's sound as numbers, in pure Rust: for finding the pauses in a recitation (quran.rs) and for taking a song
// apart (stems.rs). symphonia opens the files and decodes most of them, opus-decoder what YouTube's own files hold.
use rayon::prelude::*;
use std::path::Path;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{Decoder, DecoderOptions, CODEC_TYPE_NULL, CODEC_TYPE_OPUS};
use symphonia::core::errors::Error;
use symphonia::core::formats::{FormatOptions, Packet};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

/// Opus packets to sound; symphonia knows the containers they come in.
struct Opus {
    decoder: opus_decoder::OpusDecoder,
    channels: usize,
    /// samples the encoder put before the start
    skip: usize,
    out: Vec<f32>,
}

impl Opus {
    /// `head`: the "OpusHead" both Ogg and WebM keep.
    fn new(head: &[u8]) -> Option<Opus> {
        let channels = usize::from(*head.get(9)?);
        let skip = usize::from(u16::from_le_bytes(head.get(10..12)?.try_into().ok()?));
        let decoder = opus_decoder::OpusDecoder::new(48_000, channels).ok().filter(|_| head.starts_with(b"OpusHead"))?;
        let out = vec![0.0; decoder.max_frame_size_per_channel() * channels];
        Some(Opus { decoder, channels, skip: skip * channels, out })
    }
    fn decode(&mut self, packet: &[u8]) -> &[f32] {
        // (one damaged packet: skip it)
        let n = self.decoder.decode_float(packet, &mut self.out, false).unwrap_or(0) * self.channels;
        let from = self.skip.min(n);
        self.skip -= from;
        &self.out[from..n]
    }
}

enum Codec {
    Known(Box<dyn Decoder>, Option<(SampleBuffer<f32>, usize)>),
    Opus(Box<Opus>),
}

impl Codec {
    /// A packet's samples, all channels in turn, and how many channels that is.
    fn decode(&mut self, packet: &Packet) -> Result<(usize, &[f32]), String> {
        match self {
            Codec::Opus(o) => Ok((o.channels, o.decode(packet.buf()))),
            Codec::Known(decoder, buf) => {
                let decoded = match decoder.decode(packet) {
                    Ok(d) => d,
                    Err(Error::DecodeError(_)) => return Ok((1, &[])), // one damaged packet: skip it
                    Err(e) => return Err(e.to_string()),
                };
                let spec = *decoded.spec();
                if buf.as_ref().is_none_or(|(_, cap)| *cap < decoded.capacity()) {
                    *buf = Some((SampleBuffer::new(decoded.capacity() as u64, spec), decoded.capacity()));
                }
                let (b, _) = buf.as_mut().unwrap();
                b.copy_interleaved_ref(decoded);
                Ok((spec.channels.count().max(1), b.samples()))
            }
        }
    }
}

/// Decodes a file's first sound track and hands it over bit by bit: the sample rate, how many channels, and the samples of
/// all channels in turn. `each` says whether to go on.
pub fn decode(path: &Path, mut each: impl FnMut(u32, usize, &[f32]) -> bool) -> Result<(), String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    // gapless: without the silence an encoder puts around an MP3, as mpv plays it
    let options = FormatOptions { enable_gapless: true, ..Default::default() };
    let probed = symphonia::default::get_probe()
        .format(&hint, mss, &options, &MetadataOptions::default())
        .map_err(|e| format!("can't read this file's audio: {e}"))?;
    let mut format = probed.format;
    let track = format.tracks().iter().find(|t| t.codec_params.codec != CODEC_TYPE_NULL).ok_or("no audio track")?;
    let id = track.id;
    let p = &track.codec_params;
    let (rate, mut codec) = if p.codec == CODEC_TYPE_OPUS {
        let opus = p.extra_data.as_deref().and_then(Opus::new).ok_or("can't decode this file's audio: more than two channels of Opus")?;
        (48_000, Codec::Opus(Box::new(opus)))
    } else {
        let decoder = symphonia::default::get_codecs().make(p, &DecoderOptions::default()).map_err(|e| format!("can't decode this file's audio: {e}"))?;
        (p.sample_rate.ok_or("unknown sample rate")?, Codec::Known(decoder, None))
    };
    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(Error::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(()),
            Err(Error::ResetRequired) => return Ok(()),
            Err(e) => return Err(e.to_string()),
        };
        if packet.track_id() != id {
            continue;
        }
        let (channels, samples) = codec.decode(&packet)?;
        if !samples.is_empty() && !each(rate, channels, samples) {
            return Ok(());
        }
    }
}

/// Left and right, whatever a file has: one channel goes to both, what's beyond two is shared between them.
pub fn to_stereo(channels: usize, samples: &[f32], out: &mut [Vec<f32>; 2]) {
    for f in samples.chunks_exact(channels) {
        let rest = f.get(2..).map_or(0.0, |r| r.iter().sum::<f32>() * 0.5);
        out[0].push(f[0] + rest);
        out[1].push(f.get(1).unwrap_or(&f[0]) + rest);
    }
}

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// One channel at another sample rate: each new sample is a windowed sinc over the old ones around it, which lets
/// through what both rates can hold and nothing that would fold back.
pub fn resample(x: &[f32], from: u32, to: u32) -> Vec<f32> {
    if from == to {
        return x.to_vec();
    }
    use std::f64::consts::PI;
    let g = gcd(from, to);
    let (up, down) = ((to / g) as usize, (from / g) as usize);
    let cut = 0.95 * (f64::from(to) / f64::from(from)).min(1.0);
    let reach = (32.0 / cut).ceil();
    let taps = 2 * reach as usize;
    // the weights for each of the places a new sample can have between two old ones
    let table: Vec<f32> = (0..up)
        .flat_map(|p| {
            (0..taps).map(move |k| {
                let t = k as f64 - reach + 1.0 - p as f64 / up as f64;
                let sinc = if t == 0.0 { cut } else { (PI * cut * t).sin() / (PI * t) };
                let w = PI * t / reach;
                (sinc * (0.42 + 0.5 * w.cos() + 0.08 * (2.0 * w).cos())) as f32
            })
        })
        .collect();
    let first = reach as usize - 1;
    (0..(x.len() * up).div_ceil(down))
        .into_par_iter()
        .with_min_len(4096)
        .map(|n| {
            let (i, p) = (n * down / up, n * down % up);
            let w = &table[p * taps..][..taps];
            // (nothing before the start and after the end)
            let (skip, i) = (first.saturating_sub(i), i.saturating_sub(first));
            w[skip..].iter().zip(&x[i.min(x.len())..]).map(|(w, x)| w * x).sum()
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(hz: f64, rate: u32, seconds: f64) -> Vec<f32> {
        (0..(f64::from(rate) * seconds) as usize).map(|i| (0.5 * (2.0 * std::f64::consts::PI * hz * i as f64 / f64::from(rate)).sin()) as f32).collect()
    }

    #[test]
    fn a_new_rate_keeps_the_sound_and_folds_nothing_back() {
        for rate in [48_000, 96_000, 192_000, 88_200, 32_000, 22_050] {
            let y = resample(&tone(1000.0, rate, 0.5), rate, 44_100);
            assert_eq!(y.len(), 22_050, "{rate}");
            // the same tone, sample by sample, away from the edges
            let worst = y.iter().zip(tone(1000.0, 44_100, 0.5)).skip(2000).take(18_000).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
            assert!(worst < 1e-3, "{rate}: {worst}");
        }
        // 30 kHz can't be in 44.1 kHz: it mustn't turn into something else
        let y = resample(&tone(30_000.0, 96_000, 0.5), 96_000, 44_100);
        assert!(y[2000..20_000].iter().all(|v| v.abs() < 1e-3));
        assert_eq!(resample(&[1.0, 2.0], 44_100, 44_100), [1.0, 2.0]);
        assert!(resample(&[], 48_000, 44_100).is_empty() && resample(&[1.0], 48_000, 44_100).len() == 1);
    }

    #[test]
    fn decodes_what_the_library_and_youtube_hold() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        for (file, channels) in [("a.flac", 1..=2), ("b.mp3", 1..=2), ("c.m4a", 1..=2), ("tone.opus", 2..=2), ("tone.webm", 2..=2)] {
            let (mut all, mut hz) = ([vec![], vec![]], 0);
            decode(&dir.join(file), |rate, n, s| {
                assert!(channels.contains(&n), "{file}: {n} channels");
                hz = rate;
                to_stereo(n, s, &mut all);
                true
            })
            .unwrap();
            assert!(hz >= 8000 && all[0].len() == all[1].len() && all[0].len() > 1000, "{file}");
            if file.starts_with("tone") {
                // half a second of 440 Hz on the left and 880 on the right
                assert!((23_000..=25_000).contains(&all[0].len()), "{file}: {}", all[0].len());
                let crossings = |x: &[f32]| x[4000..20_000].windows(2).filter(|w| w[0] < 0.0 && w[1] >= 0.0).count();
                assert!((145..=148).contains(&crossings(&all[0])) && (292..=295).contains(&crossings(&all[1])), "{file}: {} {}", crossings(&all[0]), crossings(&all[1]));
            }
        }
        // stopped when it's told to
        let mut n = 0;
        decode(&dir.join("tone.opus"), |_, _, _| { n += 1; false }).unwrap();
        assert_eq!(n, 1);
        assert!(decode(&dir.join("nothing.flac"), |_, _, _| true).is_err());
    }

    #[test]
    fn makes_any_number_of_channels_two() {
        let mut out = [vec![], vec![]];
        to_stereo(1, &[0.25], &mut out);
        to_stereo(2, &[0.1, 0.2], &mut out);
        to_stereo(4, &[0.1, 0.2, 0.2, 0.2], &mut out);
        assert_eq!(out, [vec![0.25, 0.1, 0.1 + 0.2], vec![0.25, 0.2, 0.2 + 0.2]]);
    }
}
