//! Rendu WebGL2 : ombres portées, mer animée, étiquettes, particules.
use crate::{icons, math::*, mesh::Mesh, models};
use domain::Topology;
use std::cell::RefCell;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{
    CanvasRenderingContext2d, HtmlCanvasElement, Path2d, WebGl2RenderingContext as GL, WebGlBuffer, WebGlFramebuffer, WebGlProgram, WebGlTexture, WebGlUniformLocation,
    WebGlVertexArrayObject,
};

const HEAD: &str = "#version 300 es\nprecision highp float;\nprecision highp sampler2DShadow;\n";

const MAIN_VS: &str = "
layout(location=0) in vec3 a_pos; layout(location=1) in vec3 a_nor; layout(location=2) in vec4 a_col;
uniform mat4 u_vp, u_model, u_sun_vp; uniform float u_time;
out vec3 v_pos, v_loc, v_nor; out vec4 v_col; out vec4 v_sh;
void main(){
  vec3 p = a_pos;
  if (a_col.a > 3.5 && a_col.a < 4.5) {
    float w = u_time*1.5 + p.x*2.7 + p.z*2.1;
    p.x += sin(w)*0.028*p.y; p.z += cos(w*0.83)*0.02*p.y;
  }
  vec4 q = u_model*vec4(p,1.0);
  v_pos = q.xyz; v_loc = a_pos; v_col = a_col; v_nor = mat3(u_model)*a_nor;
  v_sh = u_sun_vp*(q + vec4(normalize(v_nor)*0.02, 0.0));
  gl_Position = u_vp*q;
}";
const MAIN_FS: &str = "
in vec3 v_pos, v_loc, v_nor; in vec4 v_col; in vec4 v_sh; out vec4 o;
uniform sampler2DShadow u_shadow; uniform float u_shadow_on, u_time; uniform vec3 u_sun, u_eye, u_tint; uniform vec4 u_glow;
float shade(){
  if (u_shadow_on < 0.5) return 1.0;
  vec3 s = v_sh.xyz/v_sh.w*0.5+0.5; float t = 0.0; const float k = 1.0/2048.0;
  if (s.x<0.0||s.x>1.0||s.y<0.0||s.y>1.0) return 1.0;
  for (int i=0;i<4;i++){ vec2 d = vec2(i&1, i>>1)*2.0-1.0; t += texture(u_shadow, vec3(s.xy+d*k*0.8, s.z-0.0012)); }
  return t*0.25;
}
float hash(vec2 p){ vec3 q = fract(p.xyx*0.1031); q += dot(q, q.yzx+33.33); return fract((q.x+q.y)*q.z); }
float noise(vec2 p){
  vec2 i = floor(p), f = fract(p); f = f*f*(3.0-2.0*f);
  return mix(mix(hash(i),hash(i+vec2(1,0)),f.x), mix(hash(i+vec2(0,1)),hash(i+vec2(1,1)),f.x), f.y);
}
// Chaleur de la lave, de 0 (croûte) à 1 (à vif). Le motif descend avec le temps, l'axe en
// avance sur les bords ; il refroidit vers les bords et vers le front.
float lava(vec3 k){
  float x = k.x, d = k.y + 0.09*x*x, s = k.z*7.3;
  float slab = noise(vec2(x*1.9+s, (d-u_time*0.085)*15.0));
  float grain = noise(vec2(x*4.5-s, (d-u_time*0.115)*34.0));
  float surge = 0.5+0.5*sin((d-u_time*0.15)*11.0+s);
  return clamp(0.93 - 0.42*x*x - 0.30*k.y + 0.20*surge - 0.85*smoothstep(0.42,0.78,slab*0.72+grain*0.28), 0.0, 1.0);
}
vec3 film(vec3 c){ c *= 1.04; return clamp((c*(2.51*c+0.03))/(c*(2.43*c+0.59)+0.14),0.0,1.0); }
void main(){
  float mat = v_col.a; vec3 base = v_col.rgb;
  vec3 n = normalize(v_nor); if (!gl_FrontFacing) n = -n;
  vec3 v = normalize(u_eye - v_pos);
  if (mat > 0.5 && mat < 1.5) base *= u_tint;
  if ((mat > 0.5 && mat < 1.5) || (mat > 4.5 && mat < 5.5)) {
    float g = sin(v_loc.x*46.0 + sin(v_loc.y*31.0+v_loc.z*37.0)*1.7) * sin(v_loc.z*52.0+v_loc.y*9.0);
    base *= 0.95 + 0.07*g;
  }
  vec3 c;
  if (mat > 5.5) {
    float k = lava(v_col.rgb);
    vec3 crust = vec3(0.060,0.026,0.024)*(0.5 + 1.1*max(dot(n,u_sun),0.0)*shade());
    c = mix(crust, vec3(0.62,0.035,0.008), smoothstep(0.08,0.38,k));
    c = mix(c, vec3(1.45,0.27,0.02), smoothstep(0.34,0.68,k));
    c = mix(c, vec3(2.0,0.95,0.16), smoothstep(0.74,1.0,k));
  } else if (mat > 1.5 && mat < 2.5) {
    c = base*(1.25 + 0.22*sin(u_time*2.3 + v_loc.x*7.0 + v_loc.z*9.0));
    if (u_glow.a > 0.5) c = u_glow.rgb;
  } else {
    float d = max(dot(n,u_sun),0.0)*shade();
    vec3 amb = mix(vec3(0.25,0.20,0.22), vec3(0.34,0.41,0.50), n.y*0.5+0.5);
    c = base*(amb + d*vec3(1.22,1.02,0.76));
    vec3 h = normalize(u_sun+v);
    if (mat > 2.5 && mat < 3.5) {
      float f = pow(1.0-max(dot(n,v),0.0),3.0);
      c += pow(max(dot(n,h),0.0),60.0)*vec3(1.1,1.0,0.85)*(0.3+0.7*d) + f*vec3(0.24,0.28,0.36);
      c += base*0.16*(0.5+0.5*sin(dot(n,vec3(3.0,5.0,4.0))*4.0+vec3(0.0,2.0,4.0)));
    } else c += pow(max(dot(n,h),0.0),22.0)*0.10*d*vec3(1.0,0.9,0.75);
    if (u_glow.a > 0.0 && u_glow.a <= 0.5) c = mix(c, u_glow.rgb, u_glow.a);
  }
  o = vec4(pow(film(c), vec3(1.0/2.2)), 1.0);
}";
const SHADOW_FS: &str = "void main(){}";

const WATER_VS: &str = "
layout(location=0) in vec3 a_pos; uniform mat4 u_vp; out vec3 v_pos;
void main(){ v_pos = a_pos; gl_Position = u_vp*vec4(a_pos,1.0); }";
const WATER_FS: &str = "
in vec3 v_pos; out vec4 o;
uniform sampler2D u_shore; uniform sampler2DShadow u_shadow; uniform mat4 u_sun_vp; uniform float u_time; uniform vec3 u_eye, u_sun;
void main(){
  vec2 p = v_pos.xz; float t = u_time;
  float d = texture(u_shore, p/24.0+0.5).r*3.0;
  float a = sin(p.x*1.9+t*0.9)+sin(p.y*2.3-t*0.7)+sin((p.x+p.y)*3.7+t*1.3)*0.5+sin((p.x-p.y)*5.9-t*1.7)*0.35;
  vec2 g = vec2(cos(p.x*1.9+t*0.9)*1.9+cos((p.x+p.y)*3.7+t*1.3)*1.85+cos((p.x-p.y)*5.9-t*1.7)*2.0,
                cos(p.y*2.3-t*0.7)*2.3+cos((p.x+p.y)*3.7+t*1.3)*1.85-cos((p.x-p.y)*5.9-t*1.7)*2.0);
  vec3 n = normalize(vec3(-g.x*0.035, 1.0, -g.y*0.035));
  vec3 shallow = vec3(0.17,0.62,0.60), mid = vec3(0.03,0.30,0.38), deep = vec3(0.012,0.105,0.19);
  vec3 c = mix(shallow, mid, smoothstep(0.0,0.75,d)); c = mix(c, deep, smoothstep(0.6,2.7,d));
  c *= 0.94 + 0.05*a;
  vec4 q = u_sun_vp*vec4(v_pos,1.0); vec3 s = q.xyz/q.w*0.5+0.5;
  float sh = (s.x>0.0&&s.x<1.0&&s.y>0.0&&s.y<1.0) ? texture(u_shadow, vec3(s.xy, s.z-0.001)) : 1.0;
  c *= 0.68 + 0.32*sh;
  float w = d*8.0 - t*0.8 + a*0.45;
  float foam = smoothstep(0.80,1.0,sin(w))*smoothstep(0.62,0.05,d)*0.75 + smoothstep(0.075,0.0,d+a*0.012)*0.9;
  c = mix(c, vec3(0.93,0.98,0.95), clamp(foam,0.0,1.0)*0.85);
  vec3 v = normalize(u_eye-v_pos), h = normalize(u_sun+v);
  c += pow(max(dot(n,h),0.0),340.0)*vec3(1.0,0.85,0.6)*0.3*sh;
  c = mix(c, vec3(0.008,0.055,0.105), smoothstep(8.0,22.0,length(p)));
  o = vec4(pow(c, vec3(1.0/2.2)),1.0);
}";

const DECAL_VS: &str = "
layout(location=0) in vec3 a_pos; layout(location=1) in vec2 a_uv; layout(location=2) in float a_al; uniform mat4 u_vp; out vec2 v_uv; out float v_al;
void main(){ v_uv=a_uv; v_al=a_al; gl_Position=u_vp*vec4(a_pos,1.0); gl_Position.z -= 0.0006*gl_Position.w; }";
const DECAL_FS: &str = "in vec2 v_uv; in float v_al; uniform sampler2D u_tex; out vec4 o; void main(){ o = texture(u_tex,v_uv)*v_al; }";

const SPRITE_VS: &str = "
layout(location=0) in vec3 a_pos; layout(location=1) in vec2 a_uv; layout(location=2) in vec4 a_col; uniform mat4 u_vp; out vec2 v_uv; out vec4 v_col;
void main(){ v_uv=a_uv; v_col=a_col; gl_Position=u_vp*vec4(a_pos,1.0); }";
const SPRITE_FS: &str = "in vec2 v_uv; in vec4 v_col; out vec4 o; void main(){ float r = dot(v_uv,v_uv); float k = smoothstep(1.0,0.0,r); o = v_col*k*k; }";

/// Modèle à dessiner, avec sa teinte et sa lueur.
#[derive(Clone, Copy)]
pub struct Draw {
    pub what: Model,
    pub at: M4,
    pub tint: [f32; 3],
    /// rgb + force : 1 remplace la couleur des parties lumineuses, ≤ 0,5 teinte tout l'objet.
    pub glow: [f32; 4],
}

impl Draw {
    pub fn new(what: Model, at: M4) -> Self {
        Draw { what, at, tint: [1.0; 3], glow: [0.0; 4] }
    }
    pub fn tint(mut self, t: [f32; 3]) -> Self {
        self.tint = t;
        self
    }
    pub fn glow(mut self, c: [f32; 3], k: f32) -> Self {
        self.glow = [c[0], c[1], c[2], k];
        self
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Model {
    Board,
    Bridge,
    Post,
    Citadel,
    Boat,
    Dolphin,
    Shark,
    Die,
    Dot,
    Halo,
    Frame(models::Face),
    Scene(models::Face),
}

impl Model {
    fn slot(self) -> usize {
        match self {
            Model::Board => 0,
            Model::Bridge => 1,
            Model::Post => 2,
            Model::Citadel => 3,
            Model::Boat => 4,
            Model::Die => 5,
            Model::Dot => 6,
            Model::Halo => 7,
            Model::Frame(f) => 8 + f.index(),
            Model::Scene(f) => 18 + f.index(),
            Model::Dolphin => 28,
            Model::Shark => 29,
        }
    }
}

#[derive(Clone, Copy)]
pub enum Label {
    Number(u8),
    Mooring(usize),
    Title(models::Face),
    Back,
}

impl Label {
    /// Rectangle dans l'atlas, en pixels.
    fn rect(self) -> [f32; 4] {
        let r = match self {
            Label::Number(n) => [(n as usize - 2) % 8 * 128, (n as usize - 2) / 8 * 128, 128, 128],
            Label::Mooring(k) => [k * 128, 256, 128, 128],
            Label::Title(f) => [f.index() % 4 * 256, 384 + f.index() / 4 * 64, 256, 64],
            Label::Back => [0, 600, 208, 292],
        };
        r.map(|v| v as f32)
    }
}

/// Étiquette imprimée : coin bas-gauche, axe horizontal, axe vertical.
#[derive(Clone, Copy)]
pub struct Decal {
    pub label: Label,
    pub at: M4,
    pub w: f32,
    pub h: f32,
    pub alpha: f32,
}

#[derive(Clone, Copy)]
pub struct Sprite {
    pub p: V3,
    pub size: f32,
    pub col: [f32; 3],
    pub alpha: f32,
    /// 0 : fumée opaque, 1 : lumière additive.
    pub light: f32,
}

#[derive(Default)]
pub struct Frame {
    pub world: Vec<Draw>,
    pub world_decals: Vec<Decal>,
    pub world_sprites: Vec<Sprite>,
    pub over: Vec<Draw>,
    pub over_decals: Vec<Decal>,
    pub over_sprites: Vec<Sprite>,
    pub vp: Option<M4>,
    pub eye: V3,
    pub time: f32,
}

struct Part {
    vao: WebGlVertexArrayObject,
    buf: WebGlBuffer,
    count: i32,
}

struct Program {
    p: WebGlProgram,
    at: RefCell<Vec<(&'static str, Option<WebGlUniformLocation>)>>,
}

pub struct Renderer {
    gl: GL,
    canvas: HtmlCanvasElement,
    main: Program,
    shadow: Program,
    water: Program,
    decal: Program,
    sprite: Program,
    parts: Vec<Option<Part>>,
    sea: Part,
    flat: Part,
    puff: Part,
    depth_fb: WebGlFramebuffer,
    depth_tex: WebGlTexture,
    shore: WebGlTexture,
    atlas: WebGlTexture,
    /// Distance du centre au plus lointain îlot : l'ombre du soleil doit tout couvrir.
    reach: f32,
    pub size: (f32, f32),
}

const SHADOW: i32 = 2048;
pub const SUN: V3 = V3(-0.52, 0.74, 0.42);

impl Renderer {
    pub fn new(canvas: HtmlCanvasElement) -> Result<Self, JsValue> {
        let opts = web_sys::WebGlContextAttributes::new();
        opts.set_antialias(true);
        opts.set_alpha(false);
        opts.set_preserve_drawing_buffer(false);
        let gl: GL = canvas.get_context_with_context_options("webgl2", &opts)?.ok_or("WebGL2 indisponible")?.dyn_into()?;
        let prog = |vs: &str, fs: &str| compile(&gl, vs, fs);
        let (main, shadow, water) = (prog(MAIN_VS, MAIN_FS)?, prog(MAIN_VS, SHADOW_FS)?, prog(WATER_VS, WATER_FS)?);
        let (decal, sprite) = (prog(DECAL_VS, DECAL_FS)?, prog(SPRITE_VS, SPRITE_FS)?);

        let depth_tex = gl.create_texture().unwrap();
        gl.bind_texture(GL::TEXTURE_2D, Some(&depth_tex));
        gl.tex_storage_2d(GL::TEXTURE_2D, 1, GL::DEPTH_COMPONENT24, SHADOW, SHADOW);
        for (k, v) in [
            (GL::TEXTURE_MIN_FILTER, GL::LINEAR),
            (GL::TEXTURE_MAG_FILTER, GL::LINEAR),
            (GL::TEXTURE_COMPARE_MODE, GL::COMPARE_REF_TO_TEXTURE),
            (GL::TEXTURE_COMPARE_FUNC, GL::LEQUAL),
            (GL::TEXTURE_WRAP_S, GL::CLAMP_TO_EDGE),
            (GL::TEXTURE_WRAP_T, GL::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameteri(GL::TEXTURE_2D, k, v as i32);
        }
        let depth_fb = gl.create_framebuffer().unwrap();
        gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&depth_fb));
        gl.framebuffer_texture_2d(GL::FRAMEBUFFER, GL::DEPTH_ATTACHMENT, GL::TEXTURE_2D, Some(&depth_tex), 0);
        gl.draw_buffers(&js_sys::Array::of1(&GL::NONE.into()));
        gl.read_buffer(GL::NONE);
        gl.bind_framebuffer(GL::FRAMEBUFFER, None);

        let shore = shore_texture(&gl, &[])?;
        let atlas = atlas_texture(&gl)?;
        let (sea, flat, puff) = (part(&gl, &[3]), part(&gl, &[3, 2, 1]), part(&gl, &[3, 2, 4]));
        let r = 60.0;
        upload(&gl, &sea, &[-r, -0.06, -r, r, -0.06, -r, r, -0.06, r, -r, -0.06, -r, r, -0.06, r, -r, -0.06, r], GL::STATIC_DRAW);

        let mut me = Renderer {
            gl,
            canvas,
            main,
            shadow,
            water,
            decal,
            sprite,
            parts: (0..30).map(|_| None).collect(),
            sea,
            flat,
            puff,
            depth_fb,
            depth_tex,
            shore,
            atlas,
            reach: models::REACH_REF,
            size: (1.0, 1.0),
        };
        me.set(Model::Bridge, &models::bridge());
        me.set(Model::Post, &models::post());
        me.set(Model::Citadel, &models::citadel());
        me.set(Model::Boat, &models::boat());
        me.set(Model::Dolphin, &models::dolphin());
        me.set(Model::Shark, &models::shark());
        me.set(Model::Die, &models::die());
        me.set(Model::Dot, &models::ring(0.0, 0.15, 18));
        me.set(Model::Halo, &models::ring(0.80, 0.90, 6));
        for f in models::Face::ALL {
            me.set(Model::Frame(f), &models::card_frame(f));
            me.set(Model::Scene(f), &models::card_scene(f));
        }
        Ok(me)
    }

    /// Côtes du nouvel archipel : écume, couleur de l'eau et étendue des ombres.
    pub fn coast(&mut self, t: &Topology) -> Result<(), JsValue> {
        let centers: Vec<(f32, f32)> = (0..t.hexes.len()).map(|i| models::tile_pos(t, i)).map(|p| (p.0, p.2)).collect();
        let shore = shore_texture(&self.gl, &centers)?;
        self.gl.delete_texture(Some(&std::mem::replace(&mut self.shore, shore)));
        self.reach = models::reach(t);
        Ok(())
    }

    /// Repeint les titres des cartes dans la langue courante.
    pub fn reletter(&mut self) -> Result<(), JsValue> {
        let atlas = atlas_texture(&self.gl)?;
        self.gl.delete_texture(Some(&std::mem::replace(&mut self.atlas, atlas)));
        Ok(())
    }

    pub fn set(&mut self, m: Model, mesh: &Mesh) {
        let slot = m.slot();
        let mut p = self.parts[slot].take().unwrap_or_else(|| part(&self.gl, &[3, 3, 4]));
        upload(&self.gl, &p, &mesh.v, GL::STATIC_DRAW);
        p.count = (mesh.v.len() / 10) as i32;
        self.parts[slot] = Some(p);
    }

    /// Ajuste la toile à la fenêtre ; rend la taille en pixels CSS.
    pub fn fit(&mut self) -> (f32, f32) {
        let ratio = web_sys::window().unwrap().device_pixel_ratio().min(2.0);
        let (w, h) = (self.canvas.client_width().max(1), self.canvas.client_height().max(1));
        let (pw, ph) = ((w as f64 * ratio) as u32, (h as f64 * ratio) as u32);
        if self.canvas.width() != pw || self.canvas.height() != ph {
            self.canvas.set_width(pw);
            self.canvas.set_height(ph);
        }
        self.size = (w as f32, h as f32);
        self.size
    }

    fn loc(&self, p: &Program, name: &'static str) -> Option<WebGlUniformLocation> {
        if let Some((_, l)) = p.at.borrow().iter().find(|(n, _)| *n == name) {
            return l.clone();
        }
        let l = self.gl.get_uniform_location(&p.p, name);
        p.at.borrow_mut().push((name, l.clone()));
        l
    }
    fn m4(&self, p: &Program, n: &'static str, m: &M4) {
        self.gl.uniform_matrix4fv_with_f32_array(self.loc(p, n).as_ref(), false, &m.0);
    }
    fn v3(&self, p: &Program, n: &'static str, v: V3) {
        self.gl.uniform3f(self.loc(p, n).as_ref(), v.0, v.1, v.2);
    }
    fn f1(&self, p: &Program, n: &'static str, v: f32) {
        self.gl.uniform1f(self.loc(p, n).as_ref(), v);
    }
    fn tex(&self, p: &Program, n: &'static str, unit: u32, t: &WebGlTexture) {
        self.gl.active_texture(GL::TEXTURE0 + unit);
        self.gl.bind_texture(GL::TEXTURE_2D, Some(t));
        self.gl.uniform1i(self.loc(p, n).as_ref(), unit as i32);
    }

    fn draw(&self, p: &Program, list: &[Draw], paint: bool) {
        for d in list {
            let Some(part) = &self.parts[d.what.slot()] else { continue };
            self.m4(p, "u_model", &d.at);
            if paint {
                self.gl.uniform3f(self.loc(p, "u_tint").as_ref(), d.tint[0], d.tint[1], d.tint[2]);
                self.gl.uniform4f(self.loc(p, "u_glow").as_ref(), d.glow[0], d.glow[1], d.glow[2], d.glow[3]);
            }
            self.gl.bind_vertex_array(Some(&part.vao));
            self.gl.draw_arrays(GL::TRIANGLES, 0, part.count);
        }
    }

    pub fn render(&self, f: &Frame) {
        let gl = &self.gl;
        let sun = SUN.norm();
        let sun_vp = M4::ortho(self.reach + 4.0, 1.0, 40.0) * M4::look(sun * 20.0, V3(0., 0., 0.));
        let vp = f.vp.unwrap_or(M4::ID);

        gl.enable(GL::DEPTH_TEST);
        gl.disable(GL::BLEND);
        gl.depth_mask(true);
        gl.use_program(Some(&self.shadow.p));
        gl.active_texture(GL::TEXTURE0);
        gl.bind_texture(GL::TEXTURE_2D, None);
        gl.bind_framebuffer(GL::FRAMEBUFFER, Some(&self.depth_fb));
        gl.viewport(0, 0, SHADOW, SHADOW);
        gl.clear(GL::DEPTH_BUFFER_BIT);
        gl.enable(GL::POLYGON_OFFSET_FILL);
        gl.polygon_offset(1.5, 2.0);
        self.m4(&self.shadow, "u_vp", &sun_vp);
        self.f1(&self.shadow, "u_time", f.time);
        let solid: Vec<Draw> = f.world.iter().filter(|d| !matches!(d.what, Model::Dot | Model::Halo)).copied().collect();
        self.draw(&self.shadow, &solid, false);
        gl.disable(GL::POLYGON_OFFSET_FILL);
        gl.bind_framebuffer(GL::FRAMEBUFFER, None);

        gl.viewport(0, 0, self.canvas.width() as i32, self.canvas.height() as i32);
        gl.clear_color(0.03, 0.14, 0.22, 1.0);
        gl.clear(GL::COLOR_BUFFER_BIT | GL::DEPTH_BUFFER_BIT);

        let w = &self.water;
        gl.use_program(Some(&w.p));
        self.m4(w, "u_vp", &vp);
        self.m4(w, "u_sun_vp", &sun_vp);
        self.v3(w, "u_eye", f.eye);
        self.v3(w, "u_sun", sun);
        self.f1(w, "u_time", f.time);
        self.tex(w, "u_shadow", 0, &self.depth_tex);
        self.tex(w, "u_shore", 1, &self.shore);
        gl.bind_vertex_array(Some(&self.sea.vao));
        gl.draw_arrays(GL::TRIANGLES, 0, 6);

        let m = &self.main;
        gl.use_program(Some(&m.p));
        self.m4(m, "u_vp", &vp);
        self.m4(m, "u_sun_vp", &sun_vp);
        self.v3(m, "u_eye", f.eye);
        self.v3(m, "u_sun", sun);
        self.f1(m, "u_time", f.time);
        self.f1(m, "u_shadow_on", 1.0);
        self.tex(m, "u_shadow", 0, &self.depth_tex);
        self.draw(m, &f.world, true);
        self.decals(&vp, &f.world_decals);
        self.sprites(&vp, &f.world_sprites, false);

        if f.over.is_empty() && f.over_sprites.is_empty() {
            return;
        }
        // Second plan : cartes et dés, dans un espace gradué en pixels.
        gl.clear(GL::DEPTH_BUFFER_BIT);
        let screen = M4::screen(self.size.0, self.size.1);
        self.sprites(&screen, &f.over_sprites.iter().filter(|s| s.p.2 < -200.0).copied().collect::<Vec<_>>(), true);
        gl.use_program(Some(&m.p));
        self.m4(m, "u_vp", &screen);
        self.v3(m, "u_eye", V3(0., 150., 1400.));
        self.v3(m, "u_sun", V3(-0.42, 0.66, 0.62).norm());
        self.f1(m, "u_shadow_on", 0.0);
        self.tex(m, "u_shadow", 0, &self.depth_tex);
        self.draw(m, &f.over, true);
        self.decals(&screen, &f.over_decals);
        self.sprites(&screen, &f.over_sprites.iter().filter(|s| s.p.2 >= -200.0).copied().collect::<Vec<_>>(), true);
    }

    fn decals(&self, vp: &M4, list: &[Decal]) {
        if list.is_empty() {
            return;
        }
        let mut v = Vec::with_capacity(list.len() * 36);
        for d in list {
            let [x, y, w, h] = d.label.rect();
            let (u0, v0, u1, v1) = (x / 1024., y / 1024., (x + w) / 1024., (y + h) / 1024.);
            let c = |a: f32, b: f32| d.at.point(V3(a * d.w / 2., b * d.h / 2., 0.));
            let q = [(c(-1., -1.), u0, v1), (c(1., -1.), u1, v1), (c(1., 1.), u1, v0), (c(-1., 1.), u0, v0)];
            for i in [0, 1, 2, 0, 2, 3] {
                let (p, s, t) = q[i];
                v.extend([p.0, p.1, p.2, s, t, d.alpha]);
            }
        }
        let gl = &self.gl;
        gl.use_program(Some(&self.decal.p));
        self.m4(&self.decal, "u_vp", vp);
        self.tex(&self.decal, "u_tex", 0, &self.atlas);
        upload(gl, &self.flat, &v, GL::DYNAMIC_DRAW);
        gl.enable(GL::BLEND);
        gl.blend_func(GL::ONE, GL::ONE_MINUS_SRC_ALPHA);
        gl.depth_mask(false);
        gl.bind_vertex_array(Some(&self.flat.vao));
        gl.draw_arrays(GL::TRIANGLES, 0, (v.len() / 6) as i32);
        gl.depth_mask(true);
        gl.disable(GL::BLEND);
    }

    fn sprites(&self, vp: &M4, list: &[Sprite], screen: bool) {
        if list.is_empty() {
            return;
        }
        // Axes de l'écran exprimés dans la scène : les bouffées font toujours face.
        let m = &vp.0;
        let (rx, up) = if screen { (V3(1., 0., 0.), V3(0., 1., 0.)) } else { (V3(m[0], m[4], m[8]).norm(), V3(m[1], m[5], m[9]).norm()) };
        let mut v = Vec::with_capacity(list.len() * 54);
        for s in list {
            let a = s.alpha;
            let col = [s.col[0] * a, s.col[1] * a, s.col[2] * a, a * (1.0 - s.light)];
            for (x, y) in [(-1., -1.), (1., -1.), (1., 1.), (-1., -1.), (1., 1.), (-1., 1.)] {
                let p = s.p + rx * (x * s.size) + up * (y * s.size);
                v.extend([p.0, p.1, p.2, x, y, col[0], col[1], col[2], col[3]]);
            }
        }
        let gl = &self.gl;
        gl.use_program(Some(&self.sprite.p));
        self.m4(&self.sprite, "u_vp", vp);
        upload(gl, &self.puff, &v, GL::DYNAMIC_DRAW);
        gl.enable(GL::BLEND);
        gl.blend_func(GL::ONE, GL::ONE_MINUS_SRC_ALPHA);
        gl.depth_mask(false);
        gl.bind_vertex_array(Some(&self.puff.vao));
        gl.draw_arrays(GL::TRIANGLES, 0, (v.len() / 9) as i32);
        gl.depth_mask(true);
        gl.disable(GL::BLEND);
    }
}

fn compile(gl: &GL, vs: &str, fs: &str) -> Result<Program, JsValue> {
    let p = gl.create_program().unwrap();
    for (kind, src) in [(GL::VERTEX_SHADER, vs), (GL::FRAGMENT_SHADER, fs)] {
        let s = gl.create_shader(kind).unwrap();
        gl.shader_source(&s, &format!("{HEAD}{src}"));
        gl.compile_shader(&s);
        if !gl.get_shader_parameter(&s, GL::COMPILE_STATUS).is_truthy() {
            return Err(gl.get_shader_info_log(&s).unwrap_or_default().into());
        }
        gl.attach_shader(&p, &s);
    }
    gl.link_program(&p);
    if !gl.get_program_parameter(&p, GL::LINK_STATUS).is_truthy() {
        return Err(gl.get_program_info_log(&p).unwrap_or_default().into());
    }
    Ok(Program { p, at: RefCell::default() })
}

fn part(gl: &GL, layout: &[i32]) -> Part {
    let (vao, buf) = (gl.create_vertex_array().unwrap(), gl.create_buffer().unwrap());
    gl.bind_vertex_array(Some(&vao));
    gl.bind_buffer(GL::ARRAY_BUFFER, Some(&buf));
    let stride = layout.iter().sum::<i32>() * 4;
    let mut off = 0;
    for (i, &n) in layout.iter().enumerate() {
        gl.enable_vertex_attrib_array(i as u32);
        gl.vertex_attrib_pointer_with_i32(i as u32, n, GL::FLOAT, false, stride, off);
        off += n * 4;
    }
    gl.bind_vertex_array(None);
    Part { vao, buf, count: 0 }
}

fn upload(gl: &GL, p: &Part, v: &[f32], usage: u32) {
    gl.bind_buffer(GL::ARRAY_BUFFER, Some(&p.buf));
    // La vue n'est valable que le temps de la copie ; rien n'alloue entre-temps.
    let view = unsafe { js_sys::Float32Array::view(v) };
    gl.buffer_data_with_array_buffer_view(GL::ARRAY_BUFFER, &view, usage);
}

/// Largeur de mer couverte par la texture des côtes, centrée sur l'archipel.
const SHORE_SPAN: f32 = 24.0;

/// Distance à la côte, précalculée : elle guide l'écume et la couleur de l'eau.
fn shore_texture(gl: &GL, centers: &[(f32, f32)]) -> Result<WebGlTexture, JsValue> {
    const N: usize = 256;
    let mut px = vec![0u8; N * N];
    for y in 0..N {
        for x in 0..N {
            let p = (((x as f32 + 0.5) / N as f32 - 0.5) * SHORE_SPAN, ((y as f32 + 0.5) / N as f32 - 0.5) * SHORE_SPAN);
            let d = centers
                .iter()
                .map(|c| {
                    let (dx, dy) = ((p.0 - c.0).abs(), (p.1 - c.1).abs());
                    dx.max(dx * 0.5 + dy * 0.866) - 1.05
                })
                .fold(f32::MAX, f32::min);
            px[y * N + x] = (d.max(0.0) / 3.0 * 255.0).min(255.0) as u8;
        }
    }
    let t = gl.create_texture().unwrap();
    gl.bind_texture(GL::TEXTURE_2D, Some(&t));
    gl.pixel_storei(GL::UNPACK_ALIGNMENT, 1);
    gl.tex_image_2d_with_i32_and_i32_and_i32_and_format_and_type_and_opt_u8_array(GL::TEXTURE_2D, 0, GL::R8 as i32, N as i32, N as i32, 0, GL::RED, GL::UNSIGNED_BYTE, Some(&px))?;
    for (k, v) in [(GL::TEXTURE_MIN_FILTER, GL::LINEAR), (GL::TEXTURE_MAG_FILTER, GL::LINEAR), (GL::TEXTURE_WRAP_S, GL::CLAMP_TO_EDGE), (GL::TEXTURE_WRAP_T, GL::CLAMP_TO_EDGE)] {
        gl.tex_parameteri(GL::TEXTURE_2D, k, v as i32);
    }
    Ok(t)
}

/// Numéros, taux d'échange, titres et dos des cartes, dessinés puis envoyés en texture.
fn atlas_texture(gl: &GL) -> Result<WebGlTexture, JsValue> {
    let doc = web_sys::window().unwrap().document().unwrap();
    let cv: HtmlCanvasElement = doc.create_element("canvas")?.dyn_into()?;
    cv.set_width(1024);
    cv.set_height(1024);
    let g: CanvasRenderingContext2d = cv.get_context("2d")?.unwrap().dyn_into()?;
    let font = "\"Bricolage Grotesque\", sans-serif";
    g.set_text_align("center");
    g.set_text_baseline("middle");

    for n in (2..=12u8).filter(|&n| n != 7) {
        let [x, y, ..] = Label::Number(n).rect();
        let (cx, hot) = (x as f64 + 64.0, n == 6 || n == 8);
        let chances = 6 - (7i32 - n as i32).abs();
        g.set_fill_style_str(if hot { "#c2370f" } else { "#33272a" });
        g.set_font(&format!("800 {}px {font}", if hot { 92 } else { 82 }));
        g.fill_text(&n.to_string(), cx, y as f64 + 58.0)?;
        // Une petite flamme par combinaison favorable.
        for i in 0..chances {
            let fx = cx + (i as f64 - (chances - 1) as f64 / 2.0) * 14.0;
            icon(&g, icons::EMBER, fx - 8.0, y as f64 + 95.0, 16.0)?;
        }
    }
    for k in 0..6 {
        let [x, y, ..] = Label::Mooring(k).rect();
        let (x, y) = (x as f64, y as f64);
        g.set_fill_style_str("#3a2418");
        g.set_font(&format!("800 40px {font}"));
        g.fill_text(if k < 5 { "2:1" } else { "3:1" }, x + 64.0, y + 98.0)?;
        if k < 5 {
            g.set_fill_style_str(icons::RES_INK[k]);
            icon(&g, icons::RES[k], x + 35.0, y + 14.0, 58.0)?;
        } else {
            g.set_font(&format!("800 66px {font}"));
            g.fill_text("?", x + 64.0, y + 46.0)?;
        }
    }
    for f in models::Face::ALL {
        let [x, y, ..] = Label::Title(f).rect();
        g.set_fill_style_str(if f.index() < 5 { "#2b1f22" } else { "#ffe2b0" });
        g.set_font(&format!("800 34px {font}"));
        g.fill_text_with_max_width(f.title(), x as f64 + 128.0, y as f64 + 34.0, 240.0)?;
    }
    // Dos des cartes : la triskèle de l'archipel.
    let [x, y, w, h] = Label::Back.rect().map(|v| v as f64);
    g.set_stroke_style_str("#f0a24a");
    g.set_line_width(5.0);
    g.stroke_rect(x + 16.0, y + 16.0, w - 32.0, h - 32.0);
    g.set_line_width(12.0);
    g.set_line_cap("round");
    for k in 0..3 {
        g.save();
        g.translate(x + w / 2.0, y + h / 2.0)?;
        g.rotate(k as f64 * std::f64::consts::TAU / 3.0)?;
        g.begin_path();
        g.move_to(0.0, -8.0);
        g.bezier_curve_to(6.0, -46.0, 52.0, -74.0, 66.0, -30.0);
        g.stroke();
        g.restore();
    }
    g.set_fill_style_str("#ff7a2a");
    g.begin_path();
    g.arc(x + w / 2.0, y + h / 2.0, 17.0, 0.0, 7.0)?;
    g.fill();

    let t = gl.create_texture().unwrap();
    gl.bind_texture(GL::TEXTURE_2D, Some(&t));
    gl.pixel_storei(GL::UNPACK_PREMULTIPLY_ALPHA_WEBGL, 1);
    gl.tex_image_2d_with_u32_and_u32_and_html_canvas_element(GL::TEXTURE_2D, 0, GL::RGBA as i32, GL::RGBA, GL::UNSIGNED_BYTE, &cv)?;
    gl.pixel_storei(GL::UNPACK_PREMULTIPLY_ALPHA_WEBGL, 0);
    gl.generate_mipmap(GL::TEXTURE_2D);
    gl.tex_parameteri(GL::TEXTURE_2D, GL::TEXTURE_MIN_FILTER, GL::LINEAR_MIPMAP_LINEAR as i32);
    Ok(t)
}

fn icon(g: &CanvasRenderingContext2d, path: &str, x: f64, y: f64, size: f64) -> Result<(), JsValue> {
    g.save();
    g.translate(x, y)?;
    g.scale(size / 24.0, size / 24.0)?;
    g.fill_with_path_2d_and_winding(&Path2d::new_with_path_string(path)?, web_sys::CanvasWindingRule::Evenodd);
    g.restore();
    Ok(())
}
