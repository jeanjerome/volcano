//! Lecture des bruitages : calculés par `synth`, puis joués par Web Audio.
use crate::synth::{Clip, RATE};
use wasm_bindgen::JsValue;
use web_sys::{AudioBuffer, AudioBufferOptions, AudioContext, GainNode};

pub struct Sound {
    /// Le contexte et le volume général, créés au premier son.
    out: Option<(AudioContext, GainNode)>,
    clips: Vec<(Clip, AudioBuffer)>,
    /// Dernier son lancé et son instant de départ.
    last: Option<(Clip, f64)>,
    on: bool,
}

impl Sound {
    pub fn new(on: bool) -> Self {
        Sound { out: None, clips: Vec::new(), last: None, on }
    }

    pub fn on(&self) -> bool {
        self.on
    }

    /// Couper le son fait taire aussi ce qui est en train de sonner.
    pub fn toggle(&mut self) {
        self.on = !self.on;
        if let Some((_, gain)) = &self.out {
            gain.gain().set_value(self.on as u8 as f32);
        }
    }

    /// Prépare un son de plus. Appelé à chaque image, pour que le calcul ne
    /// retarde jamais un coup joué.
    pub fn warm(&mut self) {
        if !self.on || self.clips.len() == Clip::ALL.len() {
            return;
        }
        if let Some(clip) = Clip::ALL.into_iter().find(|c| self.clips.iter().all(|(k, _)| k != c)) {
            let _ = self.buffer(clip);
        }
    }

    fn buffer(&mut self, clip: Clip) -> Result<AudioBuffer, JsValue> {
        if let Some((_, b)) = self.clips.iter().find(|(k, _)| *k == clip) {
            return Ok(b.clone());
        }
        let [left, right] = clip.render();
        let options = AudioBufferOptions::new(left.len() as u32, RATE);
        options.set_number_of_channels(2);
        let b = AudioBuffer::new(&options)?;
        b.copy_to_channel(&left, 0)?;
        b.copy_to_channel(&right, 1)?;
        self.clips.push((clip, b.clone()));
        Ok(b)
    }

    fn out(&mut self) -> Result<(AudioContext, GainNode), JsValue> {
        if self.out.is_none() {
            let c = AudioContext::new()?;
            let gain = c.create_gain()?;
            // Plusieurs sons à la fois ne doivent pas saturer.
            let limit = c.create_dynamics_compressor()?;
            limit.threshold().set_value(-8.0);
            limit.ratio().set_value(8.0);
            limit.attack().set_value(0.002);
            gain.connect_with_audio_node(&limit)?;
            // Le compresseur de Web Audio remonte aussi les sons faibles : ce réglage garde
            // les plus fortes superpositions sous 0,75.
            let level = c.create_gain()?;
            level.gain().set_value(0.9);
            limit.connect_with_audio_node(&level)?;
            level.connect_with_audio_node(&c.destination())?;
            self.out = Some((c, gain));
        }
        let (c, gain) = self.out.clone().unwrap();
        if c.state() == web_sys::AudioContextState::Suspended {
            let _ = c.resume()?;
        }
        Ok((c, gain))
    }

    /// `vary` écarte la hauteur au hasard, pour que deux chocs ne soient jamais identiques.
    fn play(&mut self, clip: Clip, delay: f64, vol: f32, vary: f32) {
        if self.on {
            let _ = self.start(clip, delay, vol, vary);
        }
    }

    fn start(&mut self, clip: Clip, delay: f64, vol: f32, vary: f32) -> Result<(), JsValue> {
        let buffer = self.buffer(clip)?;
        let (c, out) = self.out()?;
        let at = c.current_time() + delay;
        // Le même son deux fois au même instant ne ferait que doubler le volume.
        if self.last.is_some_and(|(k, t)| k == clip && (at - t).abs() < 0.04) {
            return Ok(());
        }
        self.last = Some((clip, at));
        let (s, g) = (c.create_buffer_source()?, c.create_gain()?);
        s.set_buffer(Some(&buffer));
        s.playback_rate().set_value(1.0 + vary * (js_sys::Math::random() as f32 * 2.0 - 1.0));
        g.gain().set_value(vol);
        s.connect_with_audio_node(&g)?;
        g.connect_with_audio_node(&out)?;
        s.start_with_when(at)
    }

    pub fn dice(&mut self) {
        self.play(Clip::Dice, 0.0, 0.85, 0.02);
    }
    pub fn card(&mut self, k: usize) {
        self.play(Clip::Card, k as f64 * 0.09, 0.22, 0.12);
    }
    pub fn bridge(&mut self) {
        self.play(Clip::Bridge, 0.0, 0.65, 0.05);
    }
    pub fn post(&mut self) {
        self.play(Clip::Post, 0.0, 0.65, 0.05);
    }
    pub fn citadel(&mut self) {
        self.play(Clip::Citadel, 0.0, 0.64, 0.04);
    }
    pub fn eruption(&mut self) {
        self.play(Clip::Eruption, 0.0, 0.68, 0.06);
    }
    pub fn chime(&mut self) {
        self.play(Clip::Chime, 0.0, 0.27, 0.0);
    }
    pub fn omen(&mut self) {
        self.play(Clip::Omen, 0.0, 0.48, 0.0);
    }
    pub fn turn(&mut self) {
        self.play(Clip::Turn, 0.0, 0.38, 0.0);
    }
    pub fn win(&mut self) {
        self.play(Clip::Win, 0.0, 0.63, 0.0);
    }
    pub fn no(&mut self) {
        self.play(Clip::No, 0.0, 0.52, 0.03);
    }
}
