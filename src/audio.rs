//! Motor de áudio: gera os sons de teste (lado e espacial) direto na saída escolhida.

use std::f32::consts::PI;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, StreamConfig};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Off,
    Left,
    Right,
    Center,
    /// Vai e volta de um lado para o outro passando pela frente.
    SweepLR,
    /// Dá a volta completa em torno da cabeça.
    Orbit,
    /// Som parado num ângulo (graus, 0 = frente, 90 = direita, 180 = trás, 270 = esquerda).
    Fixed(f32),
    /// Bipe curto do atalho: subindo = invertido, descendo = normal.
    Cue(bool),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Source {
    Pulses,
    Footsteps,
    Beep,
}

#[derive(Clone, Copy, Debug)]
pub struct Params {
    pub mode: Mode,
    pub source: Source,
    pub volume: f32,
    /// Processa tudo (radar continua andando) mas não toca nada. Usado no modo demo.
    pub mute: bool,
}

pub struct Shared {
    pub params: Mutex<Params>,
    angle: AtomicU32,
    level_l: AtomicU32,
    level_r: AtomicU32,
}

impl Shared {
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            params: Mutex::new(Params {
                mode: Mode::Off,
                source: Source::Pulses,
                volume: 0.5,
                mute: false,
            }),
            angle: AtomicU32::new(0f32.to_bits()),
            level_l: AtomicU32::new(0),
            level_r: AtomicU32::new(0),
        })
    }
    pub fn angle(&self) -> f32 {
        f32::from_bits(self.angle.load(Ordering::Relaxed))
    }
    pub fn levels(&self) -> (f32, f32) {
        (
            f32::from_bits(self.level_l.load(Ordering::Relaxed)),
            f32::from_bits(self.level_r.load(Ordering::Relaxed)),
        )
    }
}

pub struct DeviceInfo {
    pub id: String,
    pub name: String,
}

pub fn list_output_devices() -> Vec<DeviceInfo> {
    let host = cpal::default_host();
    let mut out = Vec::new();
    if let Ok(devs) = host.output_devices() {
        for d in devs {
            let Ok(id) = d.id() else { continue };
            let name = d
                .description()
                .map(|desc| desc.name().to_string())
                .unwrap_or_else(|_| id.to_string());
            out.push(DeviceInfo {
                id: id.to_string(),
                name,
            });
        }
    }
    out
}

/// ID da saída padrão do Windows (a que os jogos usam).
pub fn default_output_id() -> Option<String> {
    cpal::default_host().default_output_device()?.id().ok().map(|i| i.to_string())
}

pub struct Engine {
    _stream: Option<cpal::Stream>,
    pub device_name: String,
    pub error: Option<String>,
}

impl Engine {
    pub fn new(shared: Arc<Shared>, device_id: Option<&str>) -> Self {
        match start(shared, device_id) {
            Ok((stream, name)) => Self {
                _stream: Some(stream),
                device_name: name,
                error: None,
            },
            Err(e) => Self {
                _stream: None,
                device_name: String::new(),
                error: Some(e),
            },
        }
    }
}

fn start(shared: Arc<Shared>, device_id: Option<&str>) -> Result<(cpal::Stream, String), String> {
    let host = cpal::default_host();
    let device = match device_id {
        Some(id) => {
            let id = id
                .parse()
                .map_err(|_| "ID de dispositivo inválido".to_string())?;
            host.device_by_id(&id)
        }
        None => host.default_output_device(),
    }
    .ok_or_else(|| "Nenhuma saída de áudio encontrada".to_string())?;

    let name = device
        .description()
        .map(|d| d.name().to_string())
        .unwrap_or_else(|_| "Saída de áudio".into());
    let supported = device
        .default_output_config()
        .map_err(|e| format!("Não consegui ler o formato da saída: {e}"))?;
    let format = supported.sample_format();
    let config: StreamConfig = supported.into();

    let stream = match format {
        SampleFormat::F32 => build::<f32>(&device, config, shared),
        SampleFormat::I16 => build::<i16>(&device, config, shared),
        SampleFormat::I32 => build::<i32>(&device, config, shared),
        SampleFormat::U16 => build::<u16>(&device, config, shared),
        SampleFormat::F64 => build::<f64>(&device, config, shared),
        other => return Err(format!("Formato de áudio não suportado: {other}")),
    }?;
    stream
        .play()
        .map_err(|e| format!("Não consegui iniciar o áudio: {e}"))?;
    Ok((stream, name))
}

fn build<T>(
    device: &cpal::Device,
    config: StreamConfig,
    shared: Arc<Shared>,
) -> Result<cpal::Stream, String>
where
    T: SizedSample + FromSample<f32>,
{
    let channels = config.channels as usize;
    let mut synth = Synth::new(config.sample_rate as f32);
    let mut params = *shared.params.lock().unwrap();

    device
        .build_output_stream(
            config,
            move |data: &mut [T], _| {
                if let Ok(p) = shared.params.try_lock() {
                    params = *p;
                }
                let mut peak_l = 0f32;
                let mut peak_r = 0f32;
                for frame in data.chunks_mut(channels) {
                    let (l, r) = synth.next(&params);
                    let (l, r) = if params.mute { (0.0, 0.0) } else { (l, r) };
                    peak_l = peak_l.max(l.abs());
                    peak_r = peak_r.max(r.abs());
                    if channels == 1 {
                        frame[0] = T::from_sample((l + r) * 0.5);
                    } else {
                        frame[0] = T::from_sample(l);
                        frame[1] = T::from_sample(r);
                        for s in frame.iter_mut().skip(2) {
                            *s = T::from_sample(0.0f32);
                        }
                    }
                }
                shared
                    .angle
                    .store(synth.display_angle.to_bits(), Ordering::Relaxed);
                shared.level_l.store(peak_l.to_bits(), Ordering::Relaxed);
                shared.level_r.store(peak_r.to_bits(), Ordering::Relaxed);
            },
            |_err| {},
            None,
        )
        .map_err(|e| format!("Não consegui abrir a saída de áudio: {e}"))
}

const DELAY_LEN: usize = 1024;

/// Filtro passa-baixa de um polo.
#[derive(Default, Clone, Copy)]
struct OnePole {
    y: f32,
}

impl OnePole {
    fn run(&mut self, x: f32, c: f32) -> f32 {
        self.y += c * (x - self.y);
        self.y
    }
}

struct Comb {
    buf: Vec<f32>,
    idx: usize,
    store: f32,
}

impl Comb {
    fn new(len: usize) -> Self {
        Self {
            buf: vec![0.0; len.max(1)],
            idx: 0,
            store: 0.0,
        }
    }
    fn run(&mut self, x: f32, feedback: f32, damp: f32) -> f32 {
        let y = self.buf[self.idx];
        self.store = y * (1.0 - damp) + self.store * damp;
        self.buf[self.idx] = x + self.store * feedback;
        self.idx = (self.idx + 1) % self.buf.len();
        y
    }
}

struct Allpass {
    buf: Vec<f32>,
    idx: usize,
}

impl Allpass {
    fn new(len: usize) -> Self {
        Self {
            buf: vec![0.0; len.max(1)],
            idx: 0,
        }
    }
    fn run(&mut self, x: f32) -> f32 {
        let b = self.buf[self.idx];
        self.buf[self.idx] = x + b * 0.5;
        self.idx = (self.idx + 1) % self.buf.len();
        b - x
    }
}

/// Reverb curto de sala (estilo Freeverb), com L e R descorrelacionados.
/// Tira o som "seco, de dentro de uma caixa" e ajuda a cabeça a ouvir o som fora dela.
struct Room {
    combs: [Vec<Comb>; 2],
    allpasses: [Vec<Allpass>; 2],
    pre: Vec<f32>,
    pre_idx: usize,
}

impl Room {
    fn new(sr: f32) -> Self {
        let k = sr / 44100.0;
        let len = |n: f32, spread: f32| ((n + spread) * k) as usize;
        let make = |spread: f32| {
            (
                [1116.0, 1188.0, 1277.0, 1356.0, 1422.0, 1491.0]
                    .iter()
                    .map(|n| Comb::new(len(*n, spread)))
                    .collect::<Vec<_>>(),
                [556.0, 441.0, 341.0]
                    .iter()
                    .map(|n| Allpass::new(len(*n, spread)))
                    .collect::<Vec<_>>(),
            )
        };
        let (cl, al) = make(0.0);
        let (cr, ar) = make(23.0);
        Self {
            combs: [cl, cr],
            allpasses: [al, ar],
            pre: vec![0.0; (0.012 * sr) as usize + 1],
            pre_idx: 0,
        }
    }

    fn run(&mut self, x: f32) -> (f32, f32) {
        // pré-delay de 12 ms: separa o som direto da reflexão
        let delayed = self.pre[self.pre_idx];
        self.pre[self.pre_idx] = x;
        self.pre_idx = (self.pre_idx + 1) % self.pre.len();

        let input = delayed * 0.02;
        let mut out = [0.0f32; 2];
        for ch in 0..2 {
            let mut acc = 0.0;
            for c in self.combs[ch].iter_mut() {
                acc += c.run(input, 0.74, 0.35);
            }
            for a in self.allpasses[ch].iter_mut() {
                acc = a.run(acc);
            }
            out[ch] = acc;
        }
        (out[0], out[1])
    }
}

const WET: f32 = 0.9;

struct Synth {
    sr: f32,
    t: u64,
    rng: u32,
    pink: [f32; 7],
    last_mode: Mode,
    // fonte
    thump: OnePole,
    crunch_lp: OnePole,
    crunch_hp: OnePole,
    grain: OnePole,
    // espacialização
    delay: Vec<f32>,
    widx: usize,
    shadow: [OnePole; 2],
    back: [OnePole; 2],
    room: Room,
    angle: f32,
    display_angle: f32,
    gain_smooth: f32,
}

impl Synth {
    fn new(sr: f32) -> Self {
        Self {
            sr,
            t: 0,
            rng: 0x1234_5678,
            pink: [0.0; 7],
            last_mode: Mode::Off,
            thump: OnePole::default(),
            crunch_lp: OnePole::default(),
            crunch_hp: OnePole::default(),
            grain: OnePole::default(),
            delay: vec![0.0; DELAY_LEN],
            widx: 0,
            shadow: [OnePole::default(); 2],
            back: [OnePole::default(); 2],
            room: Room::new(sr),
            angle: 0.0,
            display_angle: 0.0,
            gain_smooth: 0.0,
        }
    }

    fn white(&mut self) -> f32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }

    fn pink(&mut self) -> f32 {
        let w = self.white();
        let b = &mut self.pink;
        b[0] = 0.99886 * b[0] + w * 0.055_517_9;
        b[1] = 0.99332 * b[1] + w * 0.075_075_9;
        b[2] = 0.96900 * b[2] + w * 0.153_852;
        b[3] = 0.86650 * b[3] + w * 0.310_485_6;
        b[4] = 0.55000 * b[4] + w * 0.532_952_2;
        b[5] = -0.7616 * b[5] - w * 0.016_898;
        let out = b[0] + b[1] + b[2] + b[3] + b[4] + b[5] + b[6] + w * 0.5362;
        b[6] = w * 0.115_926;
        out * 0.11
    }

    fn coef(&self, fc: f32) -> f32 {
        1.0 - (-2.0 * PI * fc / self.sr).exp()
    }

    fn source(&mut self, src: Source, time: f32) -> f32 {
        match src {
            Source::Pulses => {
                // rajadas de ruído rosa: ataque rápido e cauda natural
                let ph = time % 0.5;
                let env = if ph < 0.25 {
                    (ph / 0.004).min(1.0)
                } else {
                    (-(ph - 0.25) / 0.03).exp()
                };
                self.pink() * env * 1.6
            }
            Source::Beep => {
                let ph = time % 0.6;
                let env = (ph / 0.004).min(1.0) * (-ph / 0.09).exp();
                let w = 2.0 * PI * 880.0 * time;
                (w.sin() + 0.35 * (2.0 * w).sin() + 0.15 * (3.0 * w).sin()) * env * 0.85
            }
            Source::Footsteps => {
                // passo de bota no chão: calcanhar + ponta do pé, com "crocância" granulada
                let period = 0.48;
                let step = (time / period) as u32;
                let ph = time % period;
                let hit = |t: f32| {
                    if t < 0.0 {
                        0.0
                    } else {
                        (t / 0.002).min(1.0) * (-t / 0.05).exp()
                    }
                };
                let heel = hit(ph);
                let toe = hit(ph - 0.065) * 0.7;
                let env = heel + toe;
                let thump_env =
                    (if ph < 0.0 { 0.0 } else { (-ph / 0.02).exp() }) * (ph / 0.002).min(1.0);

                let w = self.white();
                let fc = if step % 2 == 0 { 140.0 } else { 165.0 };
                let c_thump = self.coef(fc);
                let thump = self.thump.run(w, c_thump) * thump_env * 8.0;

                let w2 = self.white();
                let c_lp = self.coef(7000.0);
                let c_hp = self.coef(900.0);
                let lp = self.crunch_lp.run(w2, c_lp);
                let band = lp - self.crunch_hp.run(lp, c_hp);
                let w3 = self.white();
                let c_g = self.coef(180.0);
                let grain = (self.grain.run(w3, c_g) * 6.0).abs().min(1.0);
                let crunch = band * env * (0.35 + 0.65 * grain) * 2.5;
                thump + crunch
            }
        }
    }

    fn read_delay(&self, d: f32) -> f32 {
        let d = d.clamp(0.0, (DELAY_LEN - 2) as f32);
        let i = d.floor() as usize;
        let frac = d - i as f32;
        let a = self.delay[(self.widx + DELAY_LEN - i) % DELAY_LEN];
        let b = self.delay[(self.widx + DELAY_LEN - i - 1) % DELAY_LEN];
        a + (b - a) * frac
    }

    fn next(&mut self, p: &Params) -> (f32, f32) {
        // recomeça do zero ao sair do silêncio ou a cada bipe novo do atalho
        let restart = (self.last_mode == Mode::Off && p.mode != Mode::Off)
            || (matches!(p.mode, Mode::Cue(_)) && p.mode != self.last_mode);
        if restart {
            self.t = 0;
        }
        self.last_mode = p.mode;

        if let Mode::Cue(up) = p.mode {
            let time = self.t as f32 / self.sr;
            self.t += 1;
            let (first, second) = if up { (660.0, 990.0) } else { (990.0, 660.0) };
            let blip = |t: f32, f: f32| {
                if !(0.0..0.09).contains(&t) {
                    return 0.0;
                }
                (2.0 * PI * f * t).sin() * (t / 0.003).min(1.0) * (-t / 0.03).exp()
            };
            let v = (blip(time, first) + blip(time - 0.11, second)) * 0.22;
            return (v, v);
        }

        // volume suave para não estalar ao ligar/desligar
        let target_gain = if p.mode == Mode::Off { 0.0 } else { p.volume };
        self.gain_smooth += (target_gain - self.gain_smooth) * 0.002;
        if p.mode == Mode::Off && self.gain_smooth < 1e-4 {
            self.gain_smooth = 0.0;
            return (0.0, 0.0);
        }

        let time = self.t as f32 / self.sr;
        self.t += 1;
        let s = self.source(p.source, time) * self.gain_smooth * 0.6;

        self.widx = (self.widx + 1) % DELAY_LEN;
        self.delay[self.widx] = s;

        let (l, r) = match p.mode {
            Mode::Off | Mode::Cue(_) => (0.0, 0.0),
            // Nos testes de lado o ambiente fica só no mesmo canal: o outro ouvido fica em silêncio total.
            Mode::Left => {
                self.display_angle = 270.0;
                let (wl, _) = self.room.run(s);
                (s + wl * WET, 0.0)
            }
            Mode::Right => {
                self.display_angle = 90.0;
                let (_, wr) = self.room.run(s);
                (0.0, s + wr * WET)
            }
            Mode::Center => {
                self.display_angle = 0.0;
                let (wl, wr) = self.room.run(s);
                let c = s * 0.8;
                (c + wl * WET, c + wr * WET)
            }
            Mode::SweepLR => {
                let a = 90.0 * (2.0 * PI * time / 5.0).sin();
                self.angle = a.rem_euclid(360.0);
                self.spatial(s)
            }
            Mode::Orbit => {
                self.angle = (time * 60.0).rem_euclid(360.0);
                self.spatial(s)
            }
            Mode::Fixed(target) => {
                // desliza até o ponto escolhido pelo caminho mais curto
                let diff = (target - self.angle + 540.0).rem_euclid(360.0) - 180.0;
                let max_step = 300.0 / self.sr;
                self.angle = (self.angle + diff.clamp(-max_step, max_step)).rem_euclid(360.0);
                self.spatial(s)
            }
        };
        // limitador suave: picos não estalam
        (l.tanh(), r.tanh())
    }

    /// Espacialização para fone estéreo: diferença de tempo entre os ouvidos (ITD),
    /// diferença de volume (ILD), sombra da cabeça como shelf de agudos no ouvido
    /// distante (o grave continua cheio), leve escurecimento atrás e ambiente de sala.
    fn spatial(&mut self, s: f32) -> (f32, f32) {
        self.display_angle = self.angle;
        let az = self.angle.to_radians();
        let lat = az.sin(); // -1 esquerda .. +1 direita
        let back = (-az.cos()).max(0.0); // 0 frente/lado .. 1 atrás

        let itd = 0.00066 * self.sr * lat.abs();
        let (dl, dr) = if lat > 0.0 { (itd, 0.0) } else { (0.0, itd) };
        let x = [
            if dl > 0.0 { self.read_delay(dl) } else { s },
            if dr > 0.0 { self.read_delay(dr) } else { s },
        ];

        let c_shadow = self.coef(1800.0);
        let c_back = self.coef(3500.0);
        let far = if lat > 0.0 { 0 } else { 1 };
        let mut out = [0.0f32; 2];
        for ch in 0..2 {
            let mut y = x[ch];
            // sombra da cabeça: corta só agudos no ouvido distante
            let low = self.shadow[ch].run(y, c_shadow);
            let hf_gain = if ch == far {
                1.0 - 0.7 * lat.abs()
            } else {
                1.0
            };
            y = low + (y - low) * hf_gain;
            // atrás: a orelha esconde um pouco dos agudos
            let low_b = self.back[ch].run(y, c_back);
            y = low_b + (y - low_b) * (1.0 - 0.45 * back);
            let level = if ch == far {
                1.0 - 0.35 * lat.abs()
            } else {
                1.0
            };
            out[ch] = y * level;
        }

        let (wl, wr) = self.room.run(s);
        (out[0] + wl * WET, out[1] + wr * WET)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rms(v: &[f32]) -> f32 {
        (v.iter().map(|x| x * x).sum::<f32>() / v.len() as f32).sqrt()
    }

    #[test]
    fn levels() {
        let sr = 48000.0;
        for src in [Source::Pulses, Source::Footsteps, Source::Beep] {
            for mode in [Mode::Left, Mode::Center, Mode::Fixed(90.0)] {
                let mut s = Synth::new(sr);
                let p = Params {
                    mode,
                    source: src,
                    volume: 1.0,
                    mute: false,
                };
                let mut l = Vec::new();
                let mut r = Vec::new();
                let mut clip = 0;
                for _ in 0..(sr as usize * 3) {
                    let (a, b) = s.next(&p);
                    if a.abs() >= 1.0 || b.abs() >= 1.0 {
                        clip += 1;
                    }
                    l.push(a);
                    r.push(b);
                }
                println!(
                    "{src:?} {mode:?}: rmsL={:.3} rmsR={:.3} clip={clip}",
                    rms(&l),
                    rms(&r)
                );
                if mode == Mode::Left {
                    assert_eq!(
                        rms(&r),
                        0.0,
                        "lado direito deve ficar mudo no teste esquerdo"
                    );
                }
            }
        }
        // proporção ambiente/direto
        let mut room = Room::new(sr);
        let mut dry = Synth::new(sr);
        let (mut d, mut w) = (Vec::new(), Vec::new());
        for i in 0..(sr as usize * 3) {
            let x = dry.source(Source::Pulses, i as f32 / sr);
            d.push(x);
            w.push(room.run(x).0 * WET);
        }
        println!(
            "dry={:.3} wet={:.3} ratio={:.2}",
            rms(&d),
            rms(&w),
            rms(&w) / rms(&d)
        );
    }
}

#[cfg(test)]
mod device_tests {
    use super::*;

    /// Diagnóstico: lista as saídas e tenta abrir cada uma pelo ID (cargo test -- --ignored).
    #[test]
    #[ignore]
    fn open_each_device() {
        let shared = Shared::new();
        for d in list_output_devices() {
            let e = Engine::new(shared.clone(), Some(&d.id));
            println!("{} | id={} | aberto em: {:?} | erro: {:?}", d.name, d.id, e.device_name, e.error);
        }
        let host = cpal::default_host();
        let def = host.default_output_device().map(|d| d.id().map(|i| i.to_string()));
        println!("padrão: {def:?}");
    }
}

#[cfg(test)]
mod loopback_tests {
    use super::*;
    use std::sync::Mutex as M;

    /// Diagnóstico: toca só o canal esquerdo na saída e grava o que sai dela (loopback).
    /// Se a inversão do Equalizer APO estiver agindo, o lado direito vem mais forte.
    #[test]
    #[ignore]
    fn loopback_side() {
        let id = std::env::var("FONEFPS_DEV").expect("FONEFPS_DEV");
        let shared = Shared::new();
        {
            let mut p = shared.params.lock().unwrap();
            p.mode = Mode::Left;
            p.source = Source::Pulses;
            p.volume = 0.25;
        }
        let host = cpal::default_host();
        let dev = host.device_by_id(&id.parse().unwrap()).unwrap();
        let cfg = dev.default_output_config().unwrap();
        let ch = cfg.channels() as usize;
        let acc = Arc::new(M::new([0f64; 2]));
        let acc2 = acc.clone();
        let input = dev
            .build_input_stream(
                cfg.config(),
                move |data: &[f32], _: &cpal::InputCallbackInfo| {
                    let mut a = acc2.lock().unwrap();
                    for f in data.chunks(ch) {
                        a[0] += (f[0] as f64).powi(2);
                        a[1] += (f[1] as f64).powi(2);
                    }
                },
                |_| {},
                None,
            )
            .unwrap();
        input.play().unwrap();
        let _e = Engine::new(shared.clone(), Some(&id));
        std::thread::sleep(std::time::Duration::from_millis(1200));
        let a = *acc.lock().unwrap();
        println!("energia gravada: esquerdo={:.3} direito={:.3}", a[0], a[1]);
    }
}

#[cfg(test)]
mod live_tests {
    use super::*;
    use std::sync::Mutex as M;

    /// Diagnóstico: com o som já tocando, troca o arquivo do Equalizer APO no meio
    /// e mede de que lado sai antes e depois (FONEFPS_DEV, FONEFPS_CFG, FONEFPS_CFG2).
    #[test]
    #[ignore]
    fn live_reload() {
        let id = std::env::var("FONEFPS_DEV").unwrap();
        let cfg_path = std::env::var("FONEFPS_CFG").unwrap();
        let second = std::fs::read_to_string(std::env::var("FONEFPS_CFG2").unwrap()).unwrap();
        let shared = Shared::new();
        {
            let mut p = shared.params.lock().unwrap();
            p.mode = Mode::Left;
            p.volume = 0.25;
        }
        let dev = cpal::default_host().device_by_id(&id.parse().unwrap()).unwrap();
        let cfg = dev.default_output_config().unwrap();
        let ch = cfg.channels() as usize;
        let acc = Arc::new(M::new([0f64; 2]));
        let a2 = acc.clone();
        let input = dev
            .build_input_stream(
                cfg.config(),
                move |d: &[f32], _: &cpal::InputCallbackInfo| {
                    let mut a = a2.lock().unwrap();
                    for f in d.chunks(ch) {
                        a[0] += (f[0] as f64).powi(2);
                        a[1] += (f[1] as f64).powi(2);
                    }
                },
                |_| {},
                None,
            )
            .unwrap();
        input.play().unwrap();
        let _e = Engine::new(shared.clone(), Some(&id));
        std::thread::sleep(std::time::Duration::from_millis(1000));
        let before = std::mem::take(&mut *acc.lock().unwrap());
        std::fs::write(&cfg_path, second).unwrap();
        let t0 = std::time::Instant::now();
        let mut flipped_at = None;
        for _ in 0..120 {
            std::thread::sleep(std::time::Duration::from_millis(100));
            let a = std::mem::take(&mut *acc.lock().unwrap());
            if flipped_at.is_none() && a[1] > a[0] * 2.0 && a[1] > 0.01 {
                flipped_at = Some(t0.elapsed());
            }
        }
        println!("antes: E={:.3} D={:.3} | depois de trocar o arquivo, o som foi para a direita em: {:?}", before[0], before[1], flipped_at);
    }
}
