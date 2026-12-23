//! Bruitages synthétisés : aucun fichier audio.
use wasm_bindgen::JsValue;
use web_sys::{AudioContext, BiquadFilterType, OscillatorType};

pub struct Sound {
    ctx: Option<AudioContext>,
    pub on: bool,
}

impl Sound {
    pub fn new(on: bool) -> Self {
        Sound { ctx: None, on }
    }

    fn ctx(&mut self) -> Option<AudioContext> {
        if !self.on {
            return None;
        }
        if self.ctx.is_none() {
            self.ctx = AudioContext::new().ok();
        }
        let c = self.ctx.clone()?;
        if c.state() == web_sys::AudioContextState::Suspended {
            let _ = c.resume();
        }
        Some(c)
    }

    fn tone(&mut self, at: f64, freq: f32, len: f64, vol: f32, kind: OscillatorType) -> Result<(), JsValue> {
        let Some(c) = self.ctx() else { return Ok(()) };
        let t = c.current_time() + at;
        let (o, g) = (c.create_oscillator()?, c.create_gain()?);
        o.set_type(kind);
        o.frequency().set_value_at_time(freq, t)?;
        g.gain().set_value_at_time(0.0001, t)?;
        g.gain().exponential_ramp_to_value_at_time(vol, t + 0.012)?;
        g.gain().exponential_ramp_to_value_at_time(0.0001, t + len)?;
        o.connect_with_audio_node(&g)?;
        g.connect_with_audio_node(&c.destination())?;
        o.start_with_when(t)?;
        o.stop_with_when(t + len + 0.05)
    }

    fn noise(&mut self, at: f64, freq: f32, q: f32, len: f64, vol: f32) -> Result<(), JsValue> {
        let Some(c) = self.ctx() else { return Ok(()) };
        let t = c.current_time() + at;
        let n = (c.sample_rate() as f64 * len) as u32;
        let buf = c.create_buffer(1, n.max(1), c.sample_rate())?;
        let data: Vec<f32> = (0..n).map(|i| (js_sys::Math::random() as f32 * 2.0 - 1.0) * (1.0 - i as f32 / n as f32).powi(3)).collect();
        buf.copy_to_channel(&data, 0)?;
        let (s, f, g) = (c.create_buffer_source()?, c.create_biquad_filter()?, c.create_gain()?);
        s.set_buffer(Some(&buf));
        f.set_type(BiquadFilterType::Bandpass);
        f.frequency().set_value(freq);
        f.q().set_value(q);
        g.gain().set_value(vol);
        s.connect_with_audio_node(&f)?;
        f.connect_with_audio_node(&g)?;
        g.connect_with_audio_node(&c.destination())?;
        s.start_with_when(t)
    }

    pub fn dice(&mut self) {
        for t in [0.02, 0.5, 0.58, 0.86, 0.95, 1.12, 1.2] {
            let _ = self.noise(t, 1500.0 + 900.0 * js_sys::Math::random() as f32, 3.0, 0.09, 0.8 - 0.4 * t as f32);
        }
    }
    pub fn thunk(&mut self) {
        let _ = self.noise(0.2, 420.0, 1.6, 0.16, 1.2);
        let _ = self.tone(0.2, 130.0, 0.16, 0.16, OscillatorType::Sine);
    }
    pub fn card(&mut self, k: usize) {
        let _ = self.noise(k as f64 * 0.09, 3200.0, 0.8, 0.12, 0.22);
    }
    pub fn rumble(&mut self) {
        let _ = self.noise(0.0, 90.0, 0.7, 1.6, 3.0);
        let _ = self.noise(0.25, 260.0, 0.8, 1.0, 0.7);
    }
    pub fn omen(&mut self) {
        for (i, f) in [392.0, 523.3, 659.3, 880.0].into_iter().enumerate() {
            let _ = self.tone(i as f64 * 0.1, f, 0.7, 0.06, OscillatorType::Triangle);
        }
    }
    pub fn turn(&mut self) {
        let _ = self.tone(0.0, 587.3, 0.22, 0.09, OscillatorType::Triangle);
        let _ = self.tone(0.13, 880.0, 0.35, 0.09, OscillatorType::Triangle);
    }
    pub fn win(&mut self) {
        for (i, f) in [523.3, 659.3, 784.0, 1046.5, 784.0, 1046.5].into_iter().enumerate() {
            let _ = self.tone(i as f64 * 0.16, f, 0.6, 0.09, OscillatorType::Triangle);
        }
    }
    pub fn no(&mut self) {
        let _ = self.tone(0.0, 190.0, 0.16, 0.08, OscillatorType::Triangle);
    }
}
