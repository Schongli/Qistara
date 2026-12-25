// Vocals, drums, bass and everything else in a song, apart from each other: worked out on this computer with HTDemucs
// (github.com/adefossez/demucs). How the network computes is models/htdemucs.onnx.gz, made from Demucs' own MIT code by
// scripts/export-htdemucs.py. What it learned is fetched once from its author's repository and checked by its SHA-256;
// it isn't shipped with Qistara, because its licence isn't clear (the page says it's for personal use).
// A separated song is one FLAC of eight channels in app data/stems: vocals, drums, bass and the rest, left and right of
// each. mpv plays it in place of the song and mixes it live (mixer.svelte.ts); the song's own file is never touched.
use crate::sound;
use crate::Lib;
use lofty::config::WriteOptions;
use lofty::file::TaggedFileExt;
use lofty::probe::Probe;
use lofty::tag::{ItemKey, Tag, TagExt, TagType};
use rayon::prelude::*;
use realfft::{num_complex::Complex32, ComplexToReal, RealFftPlanner, RealToComplex};
use rten::{Model, ValueOrView};
use rten_tensor::prelude::*;
use rten_tensor::{NdTensorView, Tensor};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::VecDeque;
use std::io::{BufWriter, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::Instant;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_http::reqwest;

/// The author's own weights, at one fixed revision.
const WEIGHTS: &str = "https://huggingface.co/adefossez/HTDemucs/resolve/cbc8a9b1a87023b7fd74e7b3412e6321c0eab003/955717e8.safetensors";
const WEIGHTS_SHA: &str = "d9fa14133cfcc034a6758923bb3a8ca9f8dfd0b582134643bbf83f72c17576dd";
const WEIGHTS_SIZE: u64 = 84_025_440;
static GRAPH: &[u8] = include_bytes!("../models/htdemucs.onnx.gz");

const RATE: u32 = 44_100;
/// What the network takes at once: 7.8 seconds.
const LEN: usize = 343_980;
/// A new piece starts every three quarters of that; where two overlap, one fades into the other.
const STEP: usize = LEN / 4 * 3;
/// Its spectrum: windows of 4096 samples, a quarter apart.
const WINDOW: usize = 4096;
const HOP: usize = WINDOW / 4;
const BINS: usize = WINDOW / 2;
const FRAMES: usize = LEN.div_ceil(HOP);
const PAD: usize = HOP / 2 * 3;
/// Left and right of each part, in the order of a file: vocals, drums, bass, other.
const CHANNELS: usize = 8;
/// Where the network puts each of them.
const ORDER: [usize; 4] = [3, 0, 1, 2];
/// Parts are kept a little quieter than they are: one can be louder than the song it came from, and would be cut off
/// (mixer.ts undoes it with the same number).
const ROOM: f32 = std::f32::consts::FRAC_1_SQRT_2;
/// By then the song alone takes half a gigabyte of memory.
const LONGEST: usize = 20 * 60 * RATE as usize;

// ---- the network ----

/// A 16-bit number of the weights as a 32-bit one.
fn half(b: u16) -> f32 {
    let (sign, exp, frac) = (u32::from(b >> 15) << 31, u32::from(b >> 10 & 31), u32::from(b & 1023));
    match exp {
        // (too small for an exponent of its own)
        0 => f32::from_bits(sign | (frac as f32 / 16_777_216.0).to_bits()),
        31 => f32::from_bits(sign | 0x7f80_0000 | frac << 13),
        _ => f32::from_bits(sign | (exp + 112) << 23 | frac << 13),
    }
}

fn home(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().app_local_data_dir().map_err(|e| e.to_string())?.join("stems"))
}
fn model_dir(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(home(app)?.join("model"))
}
/// The weights as the graph wants them; named as rten wants it.
const DATA: &str = "htdemucs.data";

fn ready(app: &AppHandle) -> bool {
    model_dir(app).is_ok_and(|d| d.join(DATA).is_file())
}

/// safetensors: the length of a JSON header, the header, and then every number of every tensor in a row. The graph knows
/// where each tensor is, so only the numbers are written.
fn unpack(weights: &[u8], to: &Path) -> Result<(), String> {
    let from = weights.first_chunk::<8>().and_then(|n| usize::try_from(u64::from_le_bytes(*n)).ok()).and_then(|n| n.checked_add(8)).filter(|n| *n <= weights.len()).ok_or("a damaged download")?;
    let part = to.with_extension("part");
    let mut f = BufWriter::new(std::fs::File::create(&part).map_err(|e| e.to_string())?);
    for c in weights[from..].as_chunks::<2>().0 {
        f.write_all(&half(u16::from_le_bytes(*c)).to_le_bytes()).map_err(|e| e.to_string())?;
    }
    f.into_inner().map_err(|e| e.to_string())?.sync_all().map_err(|e| e.to_string())?;
    std::fs::rename(&part, to).map_err(|e| e.to_string())
}

fn load(dir: &Path) -> Result<Model, String> {
    let graph = crate::translate_local::gunzip(GRAPH, 4 << 20)?;
    let path = dir.join("htdemucs.onnx");
    std::fs::write(&path, graph).map_err(|e| e.to_string())?;
    Model::load_file(path).map_err(|e| format!("the separation model can't be read: {e}"))
}

/// What the network makes of a piece of sound and its spectrum: a spectrum and a sound for each part, which add up.
type Net<'a> = dyn Fn(&[f32], &[f32]) -> Result<(Vec<f32>, Vec<f32>), String> + Sync + 'a;

fn run(model: &Model, mix: &[f32], mag: &[f32]) -> Result<(Vec<f32>, Vec<f32>), String> {
    let ids = model.input_ids();
    let inputs: Vec<(_, ValueOrView)> = vec![(ids[0], NdTensorView::from_data([1, 2, LEN], mix).into()), (ids[1], NdTensorView::from_data([1, 4, BINS, FRAMES], mag).into())];
    let mut out = model.run(inputs, model.output_ids(), None).map_err(|e| e.to_string())?.into_iter().map(|v| Tensor::<f32>::try_from(v).map(|t| t.to_vec()).map_err(|e| e.to_string()));
    Ok((out.next().ok_or("nothing came out")??, out.next().ok_or("nothing came out")??))
}

// ---- sound and spectrum ----

struct Fourier {
    there: Arc<dyn RealToComplex<f32>>,
    back: Arc<dyn ComplexToReal<f32>>,
    window: Vec<f32>,
}

impl Fourier {
    fn new() -> Fourier {
        let mut plan = RealFftPlanner::new();
        let window = (0..WINDOW).map(|i| (0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / WINDOW as f64).cos()) as f32).collect();
        Fourier { there: plan.plan_fft_forward(WINDOW), back: plan.plan_fft_inverse(WINDOW), window }
    }

    /// The spectrum of a piece (left, then right), as the network reads it: real and imaginary parts are channels.
    fn spectrum(&self, mix: &[f32]) -> Vec<f32> {
        let mut out = vec![0.0; 4 * BINS * FRAMES];
        out.par_chunks_mut(2 * BINS * FRAMES).zip(mix.par_chunks(LEN)).for_each(|(out, x)| {
            let (re, im) = out.split_at_mut(BINS * FRAMES);
            let (mut buf, mut spec) = (vec![0.0; WINDOW], self.there.make_output_vec());
            for f in 0..FRAMES {
                for (i, b) in buf.iter_mut().enumerate() {
                    // the sound turns back on itself at both ends
                    let at = (f * HOP + i) as isize - PAD as isize;
                    let at = if at < 0 { -at } else { at.min(2 * (LEN as isize - 1) - at) };
                    *b = x[at as usize] * self.window[i];
                }
                self.there.process(&mut buf, &mut spec).expect("lengths that fit");
                for (b, z) in spec[..BINS].iter().enumerate() {
                    (re[b * FRAMES + f], im[b * FRAMES + f]) = (z.re / 64.0, z.im / 64.0);
                }
            }
        });
        out
    }

    /// One channel's spectrum as sound again.
    fn sound(&self, spec: &[f32]) -> Vec<f32> {
        let (re, im) = spec.split_at(BINS * FRAMES);
        let mut out = vec![0.0; FRAMES * HOP + WINDOW];
        let (mut z, mut buf) = (self.back.make_input_vec(), vec![0.0; WINDOW]);
        // (undoes the 1/64, the transform's own length, and the four windows that lie over each other everywhere)
        let scale = 64.0 / WINDOW as f32 / 1.5;
        for f in 0..FRAMES {
            for (b, z) in z[..BINS].iter_mut().enumerate() {
                *z = Complex32::new(re[b * FRAMES + f], im[b * FRAMES + f]) * scale;
            }
            z[0].im = 0.0;
            z[BINS] = Complex32::default();
            self.back.process(&mut z, &mut buf).expect("lengths that fit");
            for ((o, b), w) in out[f * HOP..].iter_mut().zip(&buf).zip(&self.window) {
                *o += b * w;
            }
        }
        out.drain(..PAD);
        out
    }
}

/// Takes a song apart, a piece at a time. `out` gets the finished moments in order (CHANNELS numbers each) and says
/// whether to go on. False: it was stopped.
fn separate(song: &[Vec<f32>; 2], net: &Net, mut out: impl FnMut(&[[f32; CHANNELS]]) -> Result<bool, String>) -> Result<bool, String> {
    let total = song[0].len();
    // the network knows sound around zero with a spread of one
    let mono = || song[0].iter().zip(&song[1]).map(|(l, r)| (f64::from(*l) + f64::from(*r)) / 2.0);
    let mean = mono().sum::<f64>() / total as f64;
    let spread = (mono().map(|x| (x - mean).powi(2)).sum::<f64>() / (total as f64 - 1.0).max(1.0)).sqrt().max(1e-8);
    let (mean, spread) = (mean as f32, spread as f32);
    let fourier = Fourier::new();
    // most in the middle of a piece, nothing at its ends
    let weight = |i: usize| (i + 1).min(LEN - i) as f32 / (LEN / 2) as f32;
    // from the start of this piece on: what isn't finished yet
    let mut sums = vec![([0f32; CHANNELS], 0f32); LEN];
    for at in (0..total).step_by(STEP) {
        let len = LEN.min(total - at);
        // the last piece is short: it gets the sound before it too, and silence after the end
        let lead = (LEN - len) / 2;
        let mix: Vec<f32> = song.iter().flat_map(|c| (0..LEN).map(move |i| (at + i).checked_sub(lead).and_then(|p| c.get(p)).map_or(0.0, |v| (v - mean) / spread))).collect();
        let (spec, wave) = net(&mix, &fourier.spectrum(&mix))?;
        let parts: Vec<Vec<f32>> = (0..CHANNELS)
            .into_par_iter()
            .map(|c| {
                let from = ORDER[c / 2] * 2 + c % 2;
                let mut y = fourier.sound(&spec[from * 2 * BINS * FRAMES..][..2 * BINS * FRAMES]);
                y.iter_mut().zip(&wave[from * LEN..][..LEN]).for_each(|(y, w)| *y += w);
                y
            })
            .collect();
        for (i, (sum, all)) in sums[..len].iter_mut().enumerate() {
            let w = weight(i);
            for (s, p) in sum.iter_mut().zip(&parts) {
                *s += p[lead + i] * w;
            }
            *all += w;
        }
        let last = at + LEN >= total;
        let done = if last { len } else { STEP };
        let finished: Vec<[f32; CHANNELS]> = sums[..done].iter().map(|(s, w)| s.map(|v| v / w * spread + mean)).collect();
        if !out(&finished)? {
            return Ok(false);
        }
        if last {
            break;
        }
        sums.copy_within(STEP.., 0);
        sums[LEN - STEP..].fill(([0.0; CHANNELS], 0.0));
    }
    Ok(true)
}

// ---- writing FLAC ----

/// A FLAC file, written as its sound arrives.
struct Flac {
    file: BufWriter<std::fs::File>,
    config: flacenc::error::Verified<flacenc::config::Encoder>,
    info: flacenc::component::StreamInfo,
    frame: usize,
    total: usize,
    waiting: Vec<i32>,
    md5: md5::Context,
}

const BLOCK: usize = 4096;

impl Flac {
    fn create(path: &Path, channels: usize) -> Result<Flac, String> {
        use flacenc::error::Verify;
        let mut file = BufWriter::new(std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?);
        // the header is written last, once it's known
        file.write_all(&[0; 42]).map_err(|e| e.to_string())?;
        let config = flacenc::config::Encoder::default().into_verified().map_err(|_| "FLAC settings")?;
        let info = flacenc::component::StreamInfo::new(RATE as usize, channels, 16).map_err(|e| e.to_string())?;
        Ok(Flac { file, config, info, frame: 0, total: 0, waiting: vec![], md5: md5::Context::new() })
    }

    /// Samples of all channels in turn.
    fn push(&mut self, samples: impl IntoIterator<Item = f32>) -> Result<(), String> {
        let from = self.waiting.len();
        self.waiting.extend(samples.into_iter().map(|s| (s * 32768.0).round().clamp(-32768.0, 32767.0) as i32));
        let bytes: Vec<u8> = self.waiting[from..].iter().flat_map(|s| (*s as i16).to_le_bytes()).collect();
        self.md5.consume(bytes);
        let whole = self.waiting.len() / (BLOCK * self.info.channels()) * BLOCK;
        self.write(whole)
    }

    fn write(&mut self, moments: usize) -> Result<(), String> {
        use flacenc::component::BitRepr;
        use flacenc::source::{Fill, FrameBuf};
        let channels = self.info.channels();
        let blocks: Vec<i32> = self.waiting.drain(..moments * channels).collect();
        let (config, info, first) = (&self.config, &self.info, self.frame);
        let frames = blocks
            .par_chunks(BLOCK * channels)
            .enumerate()
            .map(|(i, block)| {
                let mut buf = FrameBuf::with_size(channels, block.len() / channels).map_err(|e| e.to_string())?;
                buf.fill_interleaved(block).map_err(|e| e.to_string())?;
                let frame = flacenc::encode_fixed_size_frame(config, &buf, first + i, info).map_err(|e| e.to_string())?;
                let mut sink = flacenc::bitsink::ByteSink::new();
                frame.write(&mut sink).map_err(|e| e.to_string())?;
                Ok((frame, sink))
            })
            .collect::<Result<Vec<_>, String>>()?;
        for (frame, sink) in &frames {
            self.info.update_frame_info(frame);
            self.file.write_all(sink.as_slice()).map_err(|e| e.to_string())?;
        }
        self.frame += frames.len();
        self.total += moments;
        Ok(())
    }

    fn finish(mut self) -> Result<(), String> {
        use flacenc::component::BitRepr;
        let left = self.waiting.len() / self.info.channels();
        // (FLAC has no block shorter than 16 samples but the last, which this library doesn't make either)
        if (1..32).contains(&left) {
            let channels = self.info.channels();
            self.waiting.resize(32 * channels, 0);
            let more: Vec<u8> = vec![0; (32 - left) * channels * 2];
            self.md5.consume(more);
        }
        self.write(self.waiting.len() / self.info.channels())?;
        self.info.set_md5_digest(&self.md5.clone().finalize().0);
        self.info.set_total_samples(self.total);
        // every block but the last is this long
        let _ = self.info.set_block_sizes(BLOCK, BLOCK);
        let mut sink = flacenc::bitsink::ByteSink::new();
        flacenc::component::Stream::with_stream_info(self.info).write(&mut sink).map_err(|e| e.to_string())?;
        let mut file = self.file.into_inner().map_err(|e| e.to_string())?;
        file.rewind().map_err(|e| e.to_string())?;
        file.write_all(sink.as_slice()).map_err(|e| e.to_string())
    }
}

// ---- songs in line ----

/// What the page says of a song it wants taken apart.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Song {
    path: String,
    title: String,
    artist: String,
    #[serde(default)]
    album: String,
    art: Option<String>,
}

/// A song that was taken apart (kv `stems`, newest first).
#[derive(Serialize, Deserialize, Clone)]
pub struct Saved {
    #[serde(flatten)]
    song: Song,
    /// its file's name in app data/stems
    name: String,
    duration: f64,
    bytes: u64,
}

#[derive(Default)]
struct Line {
    waiting: VecDeque<Song>,
    /// the one being worked on
    now: Option<Song>,
    working: bool,
}

#[derive(Default)]
pub struct Stems {
    line: Mutex<Line>,
    stop: AtomicBool,
}

impl Stems {
    fn line(&self) -> std::sync::MutexGuard<'_, Line> {
        self.line.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Event `stems`: how a song is doing.
#[derive(Serialize, Clone, Default)]
struct Told {
    path: String,
    status: &'static str,
    percent: f64,
    /// seconds
    left: Option<f64>,
    error: Option<String>,
}

fn tell(app: &AppHandle, path: &str, status: &'static str, more: Told) {
    let _ = app.emit("stems", Told { path: path.into(), status, ..more });
}

/// The threads that work things out step back for the ones that play music and draw the page.
fn step_back() {
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        unsafe extern "system" {
            safe fn GetCurrentThread() -> isize;
            safe fn SetThreadPriority(thread: isize, priority: i32) -> i32;
        }
        SetThreadPriority(GetCurrentThread(), -1); // THREAD_PRIORITY_BELOW_NORMAL
    }
    #[cfg(target_os = "linux")]
    {
        unsafe extern "C" {
            safe fn setpriority(which: i32, who: u32, priority: i32) -> i32;
        }
        setpriority(0, 0, 10); // (this thread alone, on Linux)
    }
    #[cfg(target_os = "macos")]
    {
        unsafe extern "C" {
            safe fn pthread_set_qos_class_self_np(class: u32, relative: i32) -> i32;
        }
        pthread_set_qos_class_self_np(0x11, 0); // QOS_CLASS_UTILITY
    }
}

/// A song as a file on this computer: its own, or a copy fetched for this from your server or YouTube.
async fn bring(app: &AppHandle, path: &str, copy: &Path) -> Result<PathBuf, String> {
    let url = if path.starts_with("server://") {
        crate::servers::address(&app.state::<Lib>(), path)?
    } else if let Some(id) = path.strip_prefix("ytdl://https://www.youtube.com/watch?v=") {
        crate::ytstream::sound_url(app, id)?
    } else if crate::mpv::local_on(crate::mpv::OS, path) && Path::new(path).is_file() {
        return Ok(path.into());
    } else {
        return Err("The song's file isn't there any more.".into());
    };
    let client = reqwest::Client::builder().user_agent(crate::UA).connect_timeout(std::time::Duration::from_secs(15)).read_timeout(std::time::Duration::from_secs(60)).no_gzip().build().map_err(|e| e.to_string())?;
    let mut r = client.get(url).send().await.map_err(crate::servers::plain)?;
    if !r.status().is_success() {
        return Err("The song couldn't be fetched.".into());
    }
    let mut f = std::fs::File::create(copy).map_err(|e| e.to_string())?;
    let mut size = 0;
    while let Some(c) = r.chunk().await.map_err(crate::servers::plain)? {
        size += c.len();
        if size > 1 << 30 {
            return Err("Only songs of up to 20 minutes can be separated.".into());
        }
        f.write_all(&c).map_err(|e| e.to_string())?;
    }
    Ok(copy.into())
}

/// A file's left and right at 44.1 kHz.
fn listen(file: &Path, ffmpeg: Option<PathBuf>) -> Result<[Vec<f32>; 2], String> {
    let (mut song, mut rate, mut long) = ([vec![], vec![]], RATE, false);
    let read = sound::decode(file, |r, channels, samples| {
        rate = r;
        sound::to_stereo(channels, samples, &mut song);
        long = song[0].len() as u64 * u64::from(RATE) > LONGEST as u64 * u64::from(r);
        !long
    });
    if !long && (read.is_err() || song[0].is_empty()) {
        log::info!("taking apart: {read:?}, so ffmpeg reads it");
        // APE, WavPack, DSD, WMA, a film's surround sound…
        let exe = ffmpeg.ok_or("This kind of file needs ffmpeg to be separated. Get it in Downloads, under Tools.")?;
        let out = crate::ytdlp::command(&exe)
            .args(["-v", "error", "-nostdin", "-i"])
            .arg(file)
            .args(["-map", "0:a:0", "-ac", "2", "-ar", "44100", "-t", "1201", "-f", "f32le", "pipe:1"])
            .output()
            .map_err(|e| e.to_string())?;
        let samples: Vec<f32> = out.stdout.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b)).collect();
        if samples.is_empty() {
            return Err("This file's sound can't be read.".into());
        }
        (song, rate) = ([vec![], vec![]], RATE);
        sound::to_stereo(2, &samples, &mut song);
        long = song[0].len() > LONGEST;
    }
    if long {
        return Err("Only songs of up to 20 minutes can be separated.".into());
    }
    Ok(song.map(|c| sound::resample(&c, rate, RATE)))
}

/// What a song's tags say about how loud it is (ReplayGain). Its parts get the same, so Sound Check plays both alike.
fn loudness(file: &Path) -> Vec<(ItemKey, String)> {
    use ItemKey::{ReplayGainAlbumGain, ReplayGainAlbumPeak, ReplayGainTrackGain, ReplayGainTrackPeak};
    // (a copy's name says nothing about what it is)
    let Ok(file) = Probe::open(file).and_then(|p| p.guess_file_type()?.read()) else { return vec![] };
    [ReplayGainAlbumGain, ReplayGainAlbumPeak, ReplayGainTrackGain, ReplayGainTrackPeak].into_iter().filter_map(|k| file.tags().iter().find_map(|t| t.get_string(k).map(String::from)).map(|v| (k, v))).collect()
}
fn label(parts: &Path, loudness: Vec<(ItemKey, String)>) -> Result<(), String> {
    if loudness.is_empty() {
        return Ok(());
    }
    let mut tag = Tag::new(TagType::VorbisComments);
    for (key, value) in loudness {
        tag.insert_text(key, value);
    }
    tag.save_to_path(parts, WriteOptions::default()).map_err(|e| e.to_string())
}

/// A song on its way: a copy of one that isn't a file here, and the parts as they're written.
const LEFT: [&str; 2] = ["song.part", "parts.part"];
fn clean(dir: &Path) {
    for left in LEFT {
        let _ = std::fs::remove_file(dir.join(left));
    }
}

/// One song, from its file to its parts. None: it was cancelled.
fn apart(app: &AppHandle, stems: &Stems, model: &mut Option<Model>, song: &Song) -> Result<Option<Saved>, String> {
    let dir = home(app)?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let [copy, part] = LEFT.map(|l| dir.join(l));
    let file = tauri::async_runtime::block_on(bring(app, &song.path, &copy))?;
    let (sound, loudness) = (listen(&file, crate::ytdlp::ffmpeg(app)), loudness(&file));
    let _ = std::fs::remove_file(&copy);
    let sound = sound?;
    if stems.stop.load(SeqCst) {
        return Ok(None);
    }
    if model.is_none() {
        *model = Some(load(&model_dir(app)?)?);
    }
    let model = model.as_ref().expect("just loaded");
    let (total, start, mut done) = (sound[0].len(), Instant::now(), 0);
    let mut flac = Flac::create(&part, CHANNELS)?;
    let went = rten::thread_pool().run(|| {
        rayon::broadcast(|_| step_back());
        separate(&sound, &|mix, mag| run(model, mix, mag), |moments| {
            flac.push(moments.iter().flatten().map(|v| v * ROOM))?;
            done += moments.len();
            let took = start.elapsed().as_secs_f64();
            tell(app, &song.path, "running", Told { percent: done as f64 / total as f64 * 100.0, left: Some(took / done as f64 * (total - done) as f64), ..Default::default() });
            Ok(!stems.stop.load(SeqCst))
        })
    })?;
    if !went {
        return Ok(None);
    }
    flac.finish()?;
    label(&part, loudness)?;
    let name = format!("{}.flac", &format!("{:x}", Sha256::digest(song.path.as_bytes()))[..16]);
    std::fs::rename(&part, dir.join(&name)).map_err(|e| e.to_string())?;
    let duration = total as f64 / f64::from(RATE);
    log::info!("took {duration:.0} s of sound apart in {:.0} s", start.elapsed().as_secs_f64());
    let bytes = std::fs::metadata(dir.join(&name)).map_or(0, |m| m.len());
    let saved = Saved { song: song.clone(), name, duration, bytes };
    let lib = app.state::<Lib>();
    let _list = stems.line(); // (one change to the list at a time)
    let mut all = kept(&lib);
    all.retain(|s| s.song.path != song.path);
    all.insert(0, saved.clone());
    keep(&lib, &all)?;
    Ok(Some(saved))
}

/// Takes the songs in line apart, one after the other; the network is let go of after the last.
fn work(app: AppHandle) {
    step_back();
    let stems = app.state::<Stems>();
    let mut model = None;
    loop {
        let song = {
            let mut line = stems.line();
            line.now = line.waiting.front().cloned();
            stems.stop.store(false, SeqCst);
            match line.waiting.pop_front() {
                Some(s) => s,
                None => {
                    line.working = false;
                    break;
                }
            }
        };
        tell(&app, &song.path, "running", Told::default());
        match apart(&app, &stems, &mut model, &song) {
            Ok(Some(_)) => tell(&app, &song.path, "done", Told::default()),
            Ok(None) => tell(&app, &song.path, "cancelled", Told::default()),
            Err(e) => {
                log::warn!("a song couldn't be taken apart: {e}");
                tell(&app, &song.path, "failed", Told { error: Some(e), ..Default::default() });
            }
        }
        if let Ok(dir) = home(&app) {
            clean(&dir);
        }
    }
}

const KEPT: &str = "stems";

fn kept(lib: &Lib) -> Vec<Saved> {
    lib.kv_get(KEPT).ok().flatten().and_then(|v| serde_json::from_str(&v).ok()).unwrap_or_default()
}
fn keep(lib: &Lib, all: &[Saved]) -> Result<(), String> {
    lib.kv_set(KEPT, &serde_json::to_string(all).map_err(|e| e.to_string())?)
}

#[derive(Serialize)]
pub struct Shown {
    #[serde(flatten)]
    saved: Saved,
    file: PathBuf,
}

#[derive(Serialize)]
pub struct Overview {
    /// the network's weights are here
    model: bool,
    saved: Vec<Shown>,
    /// the songs in line, the one being worked on first
    line: Vec<Song>,
}

#[tauri::command(async)]
pub fn stems_state(app: AppHandle, lib: State<Lib>, stems: State<Stems>) -> Result<Overview, String> {
    let dir = home(&app)?;
    let saved = kept(&lib).into_iter().map(|saved| Shown { file: dir.join(&saved.name), saved }).filter(|s| s.file.is_file()).collect();
    let line = stems.line();
    if !line.working {
        clean(&dir); // (Qistara was closed in the middle of a song)
    }
    Ok(Overview { model: ready(&app), saved, line: line.now.iter().chain(&line.waiting).cloned().collect() })
}

/// Fetches a file, going on after what `bytes` has of it already.
async fn fetch(client: &reqwest::Client, url: &str, size: u64, bytes: &mut Vec<u8>, told: impl Fn(u64)) -> Result<(), reqwest::Error> {
    let mut r = client.get(url).header("Range", format!("bytes={}-", bytes.len())).send().await?.error_for_status()?;
    if r.status() != reqwest::StatusCode::PARTIAL_CONTENT {
        bytes.clear(); // (all of it again)
    }
    let mut last = bytes.len();
    while let Some(c) = r.chunk().await? {
        bytes.extend_from_slice(&c);
        if bytes.len() as u64 > size {
            break;
        }
        if bytes.len() - last > 1 << 20 {
            last = bytes.len();
            told(last as u64);
        }
    }
    Ok(())
}

/// Fetches what the network learned (84 MB), once.
#[tauri::command]
pub async fn stems_model(app: AppHandle) -> Result<(), String> {
    let client = reqwest::Client::builder()
        .user_agent(crate::UA)
        .no_gzip() // its SHA-256 is checked
        .connect_timeout(std::time::Duration::from_secs(15))
        .read_timeout(std::time::Duration::from_secs(60))
        .redirect(reqwest::redirect::Policy::custom(|a| if a.url().scheme() == "https" && a.previous().len() < 5 { a.follow() } else { a.stop() }))
        .build()
        .map_err(|e| e.to_string())?;
    let mut bytes = Vec::with_capacity(WEIGHTS_SIZE as usize);
    for wait in [2, 5, 15, 0] {
        let Err(e) = fetch(&client, WEIGHTS, WEIGHTS_SIZE, &mut bytes, |had| { let _ = app.emit("stems-model", (had, WEIGHTS_SIZE)); }).await else { break };
        let e = e.without_url();
        if wait == 0 {
            let busy = e.status() == Some(reqwest::StatusCode::TOO_MANY_REQUESTS);
            return Err(if busy { "Hugging Face, where the model is, gets too many requests from your network. Try again in a few minutes.".into() } else { format!("Couldn't fetch the model: {e}") });
        }
        log::warn!("the separation model stopped at {} bytes: {e}", bytes.len());
        let _ = tauri::async_runtime::spawn_blocking(move || std::thread::sleep(std::time::Duration::from_secs(wait))).await;
    }
    let dir = model_dir(&app)?;
    tauri::async_runtime::spawn_blocking(move || {
        if format!("{:x}", Sha256::digest(&bytes)) != WEIGHTS_SHA {
            return Err("The model didn't match its checksum, so it was deleted.".to_string());
        }
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        unpack(&bytes, &dir.join(DATA))
    })
    .await
    .map_err(|e| e.to_string())?
}

/// Puts songs in line to be taken apart.
#[tauri::command]
pub fn stems_start(app: AppHandle, stems: State<Stems>, songs: Vec<Song>) -> Result<(), String> {
    if !ready(&app) {
        return Err("The separation model isn't here yet.".into());
    }
    let mut line = stems.line();
    for s in songs.into_iter().take(500) {
        if !line.now.iter().chain(&line.waiting).any(|w| w.path == s.path) {
            tell(&app, &s.path, "queued", Told::default());
            line.waiting.push_back(s);
        }
    }
    if !line.working && !line.waiting.is_empty() {
        line.working = true;
        std::thread::spawn(move || work(app));
    }
    Ok(())
}

#[tauri::command]
pub fn stems_cancel(app: AppHandle, stems: State<Stems>, path: String) {
    let mut line = stems.line();
    if line.now.as_ref().is_some_and(|s| s.path == path) {
        // (says so itself, once the piece it's at is done)
        stems.stop.store(true, SeqCst);
    } else if line.waiting.iter().any(|s| s.path == path) {
        line.waiting.retain(|s| s.path != path);
        tell(&app, &path, "cancelled", Told::default());
    }
}

/// Deletes the parts of a song, or of all of them; the songs themselves stay.
#[tauri::command(async)]
pub fn stems_forget(app: AppHandle, lib: State<Lib>, stems: State<Stems>, path: Option<String>) -> Result<(), String> {
    let dir = home(&app)?;
    let _list = stems.line();
    let mut all = kept(&lib);
    for gone in all.extract_if(.., |s| path.as_ref().is_none_or(|p| *p == s.song.path)) {
        let _ = std::fs::remove_file(dir.join(gone.name));
    }
    keep(&lib, &all)
}

#[tauri::command(async)]
pub fn stems_forget_model(app: AppHandle, stems: State<Stems>) -> Result<(), String> {
    if stems.line().working {
        return Err("A song is being separated. Try again when it's done.".into());
    }
    std::fs::remove_dir_all(model_dir(&app)?).map_err(|e| e.to_string())
}

/// Two channels out of a file of parts: `levels` says how much of each. Turned down as a whole if it would be cut off.
fn mixed(file: &Path, levels: [f32; 4]) -> Result<Vec<f32>, String> {
    let mut out = Vec::new();
    sound::decode(file, |_, channels, samples| {
        out.extend(samples.chunks_exact(channels).flat_map(|m| [0, 1].map(|c| (0..4).map(|p| m.get(p * 2 + c).unwrap_or(&0.0) * levels[p]).sum::<f32>() / ROOM)));
        true
    })?;
    let peak = out.iter().fold(0f32, |a, v| a.max(v.abs()));
    if peak > 1.0 {
        out.iter_mut().for_each(|v| *v /= peak);
    }
    Ok(out)
}

/// Saves a mix of a separated song as a FLAC file of its own. `kind` is what it's called: "Instrumental", "Vocals"…
#[tauri::command]
pub async fn stems_save(app: AppHandle, path: String, levels: [f32; 4], kind: String, dest: String) -> Result<PathBuf, String> {
    use crate::server_files::safe;
    let lib = app.state::<Lib>();
    let s = kept(&lib).into_iter().find(|s| s.song.path == path).ok_or("This song isn't separated any more.")?;
    let (from, dest) = (home(&app)?.join(&s.name), PathBuf::from(dest));
    if !dest.is_absolute() || !levels.iter().all(|l| (0.0..=2.0).contains(l)) {
        return Err("Choose a folder to save into.".into());
    }
    let cover = Path::new(&path).is_file().then(|| lib.art.large(Path::new(&path))).flatten();
    tauri::async_runtime::spawn_blocking(move || {
        std::fs::create_dir_all(&dest).map_err(|e| format!("{}: {e}", dest.display()))?;
        let title = format!("{} ({kind})", s.song.title);
        let base = safe(&if s.song.artist.is_empty() { title.clone() } else { format!("{} - {title}", s.song.artist) }, "Mix");
        let to = (1..).map(|n| dest.join(if n == 1 { format!("{base}.flac") } else { format!("{base} ({n}).flac") })).find(|p| !p.exists()).expect("a free name");
        let sound = mixed(&from, levels)?;
        let mut flac = Flac::create(&to, 2)?;
        let made = flac.push(sound).and_then(|()| flac.finish());
        let edit = crate::tags::Edit { title: Some(title), artist: Some(s.song.artist), album: Some(s.song.album), cover: cover.map(|c| c.to_string_lossy().into_owned()), ..Default::default() };
        if let Err(e) = made {
            let _ = std::fs::remove_file(&to);
            return Err(e);
        }
        // (a cover that isn't a JPEG or PNG: the tags without it)
        crate::tags::write(&to, &edit).or_else(|_| crate::tags::write(&to, &crate::tags::Edit { cover: None, ..edit })).map(|()| to)
    })
    .await
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Something like music: a few tones that come and go, not the same on both sides.
    fn song(moments: usize) -> [Vec<f32>; 2] {
        let tone = |hz: f32, i: usize| (std::f32::consts::TAU * hz * i as f32 / RATE as f32).sin();
        let swell = |i: usize| 0.3 + 0.2 * (i as f32 / 30_000.0).sin();
        [(0..moments).map(|i| swell(i) * tone(220.0, i) + 0.1 * tone(3100.0, i) + 0.01).collect(), (0..moments).map(|i| swell(i) * tone(331.0, i)).collect()]
    }

    #[test]
    fn pieces_go_apart_and_together_again_unheard() {
        // a network that calls half of everything drums (as a spectrum) and the other half vocals (as sound)
        let net = |mix: &[f32], mag: &[f32]| -> Result<(Vec<f32>, Vec<f32>), String> {
            let (mut spec, mut wave) = (vec![0.0; 4 * mag.len()], vec![0.0; 4 * mix.len()]);
            spec[..mag.len()].iter_mut().zip(mag).for_each(|(s, m)| *s = m / 2.0);
            wave[3 * mix.len()..].iter_mut().zip(mix).for_each(|(w, m)| *w = m / 2.0);
            Ok((spec, wave))
        };
        // shorter than a piece, exactly one, and three with a short one at the end
        for moments in [30_000, LEN, 2 * STEP + 50_000] {
            let s = song(moments);
            let mut got: Vec<[f32; CHANNELS]> = vec![];
            assert!(separate(&s, &net, |m| { got.extend_from_slice(m); Ok(true) }).unwrap());
            assert_eq!(got.len(), moments);
            let mean = s[0].iter().zip(&s[1]).map(|(a, b)| (a + b) / 2.0).sum::<f32>() / moments as f32;
            let worst = got.iter().enumerate().flat_map(|(i, g)| {
                // (Demucs leaves out the two windows that reach over a piece's ends, and the network makes up for it: at the
                // song's own ends a spectrum alone doesn't come back whole)
                let whole = i >= WINDOW && i + WINDOW < moments || moments < LEN / 2;
                let drums = if whole { [g[2] * 2.0 - s[0][i] - mean, g[3] * 2.0 - s[1][i] - mean] } else { [0.0; 2] };
                // vocals and drums each hold half; bass and the rest are silent
                [g[0] * 2.0 - s[0][i] - mean, g[1] * 2.0 - s[1][i] - mean, drums[0], drums[1], g[4] - mean, g[7] - mean]
            }).fold(0f32, |a, v| a.max(v.abs()));
            assert!(worst < 2e-3, "{moments}: {worst}");
        }
        // stopped after the first piece
        let mut pieces = 0;
        assert!(!separate(&song(2 * STEP), &net, |_| { pieces += 1; Ok(false) }).unwrap());
        assert_eq!(pieces, 1);
    }

    #[test]
    fn silence_stays_silence() {
        let net = |mix: &[f32], mag: &[f32]| Ok((vec![0.0; 4 * mag.len()], mix.repeat(4)));
        let mut most = 0f32;
        separate(&[vec![0.0; 5000], vec![0.0; 5000]], &net, |m| { most = m.iter().flatten().fold(most, |a, v| a.max(v.abs())); Ok(true) }).unwrap();
        assert_eq!(most, 0.0);
    }

    #[test]
    fn a_broken_download_goes_on_where_it_stopped() {
        use std::io::{BufRead, BufReader};
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/m", server.local_addr().unwrap());
        // breaks off after four bytes, is busy, sends the rest; and one that knows no ranges sends everything
        let said = std::thread::spawn(move || {
            ["200 OK\r\nContent-Length: 10\r\n\r\n0123", "429 Too Many Requests\r\nContent-Length: 0\r\n\r\n", "206 Partial Content\r\nContent-Length: 6\r\n\r\n456789", "200 OK\r\nContent-Length: 3\r\n\r\nabc"].map(|reply| {
                let (mut s, _) = server.accept().unwrap();
                let range = BufReader::new(&s).lines().map(|l| l.unwrap().to_lowercase()).take_while(|l| !l.is_empty()).find(|l| l.starts_with("range")).unwrap();
                s.write_all(format!("HTTP/1.1 {}", reply.replacen("\r\n", "\r\nConnection: close\r\n", 1)).as_bytes()).unwrap();
                range
            })
        });
        let (client, mut bytes) = (reqwest::Client::builder().no_proxy().build().unwrap(), vec![]);
        let mut next = || tauri::async_runtime::block_on(fetch(&client, &url, 10, &mut bytes, |_| ())).map(|()| bytes.clone());
        assert!(next().is_err());
        assert_eq!(next().unwrap_err().status().unwrap(), 429);
        assert_eq!(next().unwrap(), b"0123456789");
        assert_eq!(next().unwrap(), b"abc");
        assert_eq!(said.join().unwrap(), ["range: bytes=0-", "range: bytes=4-", "range: bytes=4-", "range: bytes=10-"]);
    }

    #[test]
    fn parts_are_as_loud_as_their_song() {
        let dir = tempfile::tempdir().unwrap();
        let [song, parts] = ["song.flac", "parts.part"].map(|n| dir.path().join(n));
        for (path, channels) in [(&song, 2), (&parts, CHANNELS)] {
            let mut f = Flac::create(path, channels).unwrap();
            f.push(vec![0.25; channels * 10_000]).unwrap();
            f.finish().unwrap();
        }
        let said = vec![(ItemKey::ReplayGainAlbumGain, "-7.60 dB".to_string()), (ItemKey::ReplayGainTrackGain, "-8.12 dB".to_string())];
        assert!(loudness(&song).is_empty());
        label(&song, said.clone()).unwrap();
        label(&parts, loudness(&song)).unwrap();
        assert_eq!(loudness(&parts), said);
        let mut moments = 0;
        sound::decode(&parts, |_, n, s| { assert_eq!(n, CHANNELS); moments += s.len() / n; s.iter().all(|v| *v == 0.25) }).unwrap();
        assert_eq!(moments, 10_000);
    }

    #[test]
    fn writes_flac_that_reads_back_as_it_was() {
        let dir = tempfile::tempdir().unwrap();
        for (channels, moments) in [(8, 3 * BLOCK + 777), (2, BLOCK), (2, 5), (1, 100_000)] {
            let path = dir.path().join(format!("{channels}-{moments}.flac"));
            let sound: Vec<f32> = (0..channels * moments).map(|i| ((i * 7919) % 2003) as f32 / 2003.0 - 0.5).collect();
            let mut f = Flac::create(&path, channels).unwrap();
            // as it comes from separate(): in pieces of any length
            for piece in sound.chunks(channels * 1234) {
                f.push(piece.iter().copied()).unwrap();
            }
            f.finish().unwrap();
            let mut got = vec![];
            sound::decode(&path, |rate, n, s| { assert_eq!((rate, n), (RATE, channels)); got.extend_from_slice(s); true }).unwrap();
            assert!(got.len() >= sound.len() && got.len() <= sound.len().max(32 * channels), "{}", got.len());
            assert!(got.iter().zip(&sound).all(|(a, b)| (a - b).abs() <= 1.0 / 32768.0));
            let p = lofty::read_from_path(&path).unwrap();
            assert_eq!(lofty::file::AudioFile::properties(&p).channels(), Some(channels as u8));
        }
    }

    #[test]
    fn mixes_parts_at_their_levels() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("parts.flac");
        let mut f = Flac::create(&path, CHANNELS).unwrap();
        // vocals .4 / .2, drums .1, bass 0, other .3
        f.push((0..5000).flat_map(|_| [0.4, 0.2, 0.1, 0.1, 0.0, 0.0, 0.3, 0.3]).map(|v| v * ROOM)).unwrap();
        f.finish().unwrap();
        let near = |got: Vec<f32>, l: f32, r: f32| assert!(got.len() == 10_000 && got.chunks(2).all(|m| (m[0] - l).abs() < 1e-3 && (m[1] - r).abs() < 1e-3), "{:?}", &got[..2]);
        near(mixed(&path, [0.0, 1.0, 1.0, 1.0]).unwrap(), 0.4, 0.4);
        near(mixed(&path, [1.0, 0.0, 0.0, 0.0]).unwrap(), 0.4, 0.2);
        // too loud as it is: turned down as a whole, not cut off
        near(mixed(&path, [2.0, 2.0, 2.0, 2.0]).unwrap(), 1.0, 0.75);
    }

    #[test]
    fn reads_the_weights_numbers() {
        for (bits, value) in [(0x3c00, 1.0), (0xc000, -2.0), (0x3555, 0.333_251_95), (0x7bff, 65504.0), (0x0001, 5.960_464_5e-8), (0x83ff, -6.097_555e-5), (0x0000, 0.0)] {
            assert_eq!(half(bits), value, "{bits:x}");
        }
        assert!(half(0x7c00).is_infinite() && half(0x7e00).is_nan() && half(0x8000).is_sign_negative());
        let dir = tempfile::tempdir().unwrap();
        let to = dir.path().join(DATA);
        let mut file = 5u64.to_le_bytes().to_vec();
        file.extend_from_slice(b"{\"a\"}"); // (the header isn't read)
        file.extend_from_slice(&[0x00, 0x3c, 0x00, 0xc0]);
        unpack(&file, &to).unwrap();
        assert_eq!(std::fs::read(&to).unwrap(), [1f32.to_le_bytes(), (-2f32).to_le_bytes()].concat());
        for bad in [&b"abc"[..], &u64::MAX.to_le_bytes()[..], &99u64.to_le_bytes()[..]] {
            assert!(unpack(bad, &to).is_err());
        }
    }

    /// The model is still where Qistara looks for it: `cargo test the_model_is_there -- --ignored`
    #[test]
    #[ignore = "fetches 84 MB"]
    fn the_model_is_there() {
        // (the last megabyte first, as after a connection that broke; then the whole)
        let mut bytes = vec![0; WEIGHTS_SIZE as usize - (1 << 20)];
        let client = reqwest::Client::new();
        tauri::async_runtime::block_on(fetch(&client, WEIGHTS, WEIGHTS_SIZE, &mut bytes, |_| ())).unwrap();
        assert_eq!(bytes.len() as u64, WEIGHTS_SIZE);
        let end = bytes.split_off(bytes.len() - (1 << 20));
        bytes.clear();
        tauri::async_runtime::block_on(fetch(&client, WEIGHTS, WEIGHTS_SIZE, &mut bytes, |_| ())).unwrap();
        assert!(bytes.ends_with(&end));
        assert_eq!(format!("{:x}", Sha256::digest(&bytes)), WEIGHTS_SHA);
    }

    /// The real network on a real song: `QISTARA_STEMS=<folder with htdemucs.data> QISTARA_SONG=<file> cargo test --release real_song -- --ignored --nocapture`
    #[test]
    #[ignore = "needs the model"]
    fn real_song() {
        let (dir, file) = (std::env::var("QISTARA_STEMS").unwrap(), std::env::var("QISTARA_SONG").unwrap());
        let s = listen(Path::new(&file), crate::ytdlp::on_path("ffmpeg")).unwrap();
        let model = load(Path::new(&dir)).unwrap();
        let out = Path::new(&dir).join("parts.flac");
        let (mut flac, start, mut off, mut all) = (Flac::create(&out, CHANNELS).unwrap(), Instant::now(), 0f64, 0f64);
        let mut at = 0;
        separate(&s, &|a, b| run(&model, a, b), |m| {
            for (i, m) in m.iter().enumerate() {
                let mix = s[0][at + i];
                off += f64::from(mix - m[0] - m[2] - m[4] - m[6]).powi(2);
                all += f64::from(mix).powi(2);
            }
            at += m.len();
            flac.push(m.iter().flatten().map(|v| v * ROOM)).map(|()| true)
        })
        .unwrap();
        flac.finish().unwrap();
        println!("{:.0} s of sound in {:.1} s; the parts add up to the song to {:.1} dB; {} MB", at as f64 / 44_100.0, start.elapsed().as_secs_f64(), 10.0 * (all / off).log10(), std::fs::metadata(&out).unwrap().len() >> 20);
        assert!(off < all / 30.0);
    }
}
