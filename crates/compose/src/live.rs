use std::mem::size_of;
use windows::core::*;
use windows::Win32::Foundation::{E_FAIL, HMODULE, HWND};
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;

mod shader;

pub struct Motif {
    pub key: &'static str,
    pub name: &'static str,
    pub sharp: f32,
    source: &'static str,
    code: [&'static [u8]; 2],
    pub still: bool,
    pub preview: [&'static [u8]; 2],
}
macro_rules! motifs {
    ($($key:literal $name:literal $sharp:literal,)*) => {
        pub const ALL: &[Motif] = &[$(Motif { key: $key, name: $name, sharp: $sharp, source: include_str!(concat!("live/", $key, ".hlsl")), code: [include_bytes!(concat!(env!("OUT_DIR"), "/", $key, ".pixel")), include_bytes!(concat!(env!("OUT_DIR"), "/", $key, ".flow"))], still: false, preview: [include_bytes!(concat!("live/", $key, ".dark.jpg")), include_bytes!(concat!("live/", $key, ".light.jpg"))] }),*];
    };
}
motifs! {
    "eclipse" "Eclipse" 0.8,
    "molten" "Molten Metal" 0.7,
    "slick" "Oil Film" 0.85,
    "prism" "Prism Light" 0.5,
    "pearl" "Mother of Pearl" 0.9,
    "lacquer" "Lacquer" 0.7,
    "verde" "Green Glass" 0.75,
    "afterglow" "Afterglow" 0.6,
    "amber" "Amber" 1.0,
    "orchid" "Orchid" 1.0,
    "dusk" "Dusk" 1.0,
    "lagoon" "Lagoon" 1.0,
    "haze" "Haze" 0.35,
    "ink" "Ink" 0.6,
    "rain" "Rain" 0.85,
    "magnet" "Magnet" 0.85,
}
macro_rules! stills {
    ($($key:literal $name:literal,)*) => {
        pub const STILLS: &[Motif] = &[$(Motif { key: $key, name: $name, sharp: 1.0, source: "", code: [&[]; 2], still: true, preview: [include_bytes!(concat!("still/", $key, ".jpg")); 2] }),*];
    };
}
stills! {
    "tide" "Tide",
    "halo" "Halo",
    "comet" "Comet",
    "flare" "Flare",
    "opal" "Opal",
    "mercury" "Mercury",
    "rose" "Rose Glass",
}
impl Motif {
    pub fn uses(&self, input: &str) -> bool {
        self.source.contains(input)
    }
}
pub fn find(key: &str) -> Option<&'static Motif> {
    ALL.iter().chain(STILLS).find(|m| m.key == key)
}

pub const AWAY: [f32; 2] = [2.0; 2];
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Inputs {
    pub size: [f32; 2],
    pub time: f32,
    pub hour: f32,
    pub accent: [f32; 3],
    pub light: f32,
    pub pointer: [f32; 2],
    pub stir: [f32; 2],
    pub bands: [f32; 3],
    pub music: f32,
    pub beat: f32,
    pub lapse: f32,
    pub age: f32,
    pub surge: f32,
}
impl Default for Inputs {
    fn default() -> Self {
        Self { size: [1.0; 2], time: 0.0, hour: 12.0, accent: [0.0, 0.569, 1.0], light: 0.0, pointer: AWAY, stir: [0.0; 2], bands: [0.0; 3], music: 0.0, beat: 0.0, lapse: 0.0, age: 0.0, surge: 0.0 }
    }
}

pub struct Live {
    pub device: ID3D11Device,
    pub context: ID3D11DeviceContext,
    vertex: ID3D11VertexShader,
    inputs: ID3D11Buffer,
    soft: ID3D11SamplerState,
    shares: bool,
}

pub struct Program {
    pixel: ID3D11PixelShader,
    flow: Option<ID3D11PixelShader>,
}
pub struct Canvas {
    chain: IDXGISwapChain1,
    onto: ID3D11RenderTargetView,
    size: [f32; 2],
    pub pool: Option<Pool>,
}

type Side = ([Option<ID3D11RenderTargetView>; 2], [Option<ID3D11ShaderResourceView>; 2]);
pub struct Pool {
    sides: [Side; 2],
    size: [f32; 2],
    now: usize,
    age: f32,
}
const DEEP: u32 = 540;
const STEP: f32 = 1.0 / 60.0;
impl Live {
    pub fn canvas(&self, program: &Program, window: isize, w: u32, h: u32) -> Result<Canvas> {
        unsafe {
            let card: IDXGIDevice1 = self.device.cast()?;
            let _ = card.SetGPUThreadPriority(-7);
            card.SetMaximumFrameLatency(1)?;
            let about = DXGI_SWAP_CHAIN_DESC1 {
                Width: w,
                Height: h,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                BufferCount: 2,
                Scaling: DXGI_SCALING_STRETCH,
                SwapEffect: if self.shares { DXGI_SWAP_EFFECT_FLIP_DISCARD } else { DXGI_SWAP_EFFECT_DISCARD },
                AlphaMode: DXGI_ALPHA_MODE_IGNORE,
                ..Default::default()
            };
            let chain = card.GetAdapter()?.GetParent::<IDXGIFactory2>()?.CreateSwapChainForHwnd(&self.device, HWND(window as _), &about, None, None)?;
            let onto = self.target(&chain.GetBuffer(0)?)?;
            Ok(Canvas { chain, onto, size: [w as f32, h as f32], pool: self.pool(program, w, h)? })
        }
    }
    pub fn pool(&self, program: &Program, w: u32, h: u32) -> Result<Option<Pool>> {
        if program.flow.is_none() {
            return Ok(None);
        }
        let (w, h) = ((DEEP * w).div_ceil(h.max(1)), DEEP);
        let side = || -> Result<Side> {
            let mut s: Side = Default::default();
            for i in 0..2 {
                let t = self.texture(w, h, DXGI_FORMAT_R16G16B16A16_FLOAT, false)?;
                s.0[i] = Some(self.target(&t)?);
                unsafe { self.device.CreateShaderResourceView(&t, None, Some(&mut s.1[i]))? };
            }
            Ok(s)
        };
        Ok(Some(Pool { sides: [side()?, side()?], size: [w as f32, h as f32], now: 0, age: 0.0 }))
    }
    pub fn flow(&self, program: &Program, pool: &mut Option<Pool>, with: &Inputs, seconds: f32) {
        let (Some(flow), Some(pool)) = (&program.flow, pool) else { return };
        let steps = (seconds / STEP - 0.3).ceil().max(1.0);
        let lapse = seconds / steps;
        for i in 0..steps as u32 {
            let with = Inputs { size: pool.size, time: with.time - seconds + lapse * (i + 1) as f32, lapse, age: pool.age, ..*with };
            self.pass(flow, &pool.sides[1 - pool.now].0, &pool.sides[pool.now].1, &with);
            (pool.now, pool.age) = (1 - pool.now, pool.age + lapse);
        }
    }
    pub fn paint(&self, program: &Program, on: &mut Canvas, with: &Inputs) -> Result<()> {
        if with.lapse > 0.0 {
            self.flow(program, &mut on.pool, with, with.lapse);
        }
        self.draw(program, &on.onto, &on.pool, &Inputs { size: on.size, ..*with });
        unsafe { on.chain.Present(0, DXGI_PRESENT(0)).ok() }
    }
    pub fn new(card: Option<u32>) -> Result<Live> {
        unsafe {
            let adapter: Option<IDXGIAdapter> = match card {
                Some(n) => Some(CreateDXGIFactory1::<IDXGIFactory1>()?.EnumAdapters(n)?),
                None => None,
            };
            let kind = if adapter.is_some() { D3D_DRIVER_TYPE_UNKNOWN } else { D3D_DRIVER_TYPE_HARDWARE };
            let (mut device, mut context) = (None, None);
            D3D11CreateDevice(adapter.as_ref(), kind, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut device), None, Some(&mut context))?;
            let (device, context) = (device.ok_or(E_FAIL)?, context.ok_or(E_FAIL)?);
            let (mut vertex, mut inputs) = (None, None);
            let mut soft = None;
            let about = D3D11_SAMPLER_DESC {
                Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                ..Default::default()
            };
            device.CreateSamplerState(&about, Some(&mut soft))?;
            device.CreateVertexShader(include_bytes!(concat!(env!("OUT_DIR"), "/full")), None, Some(&mut vertex))?;
            let about = D3D11_BUFFER_DESC { ByteWidth: size_of::<Inputs>() as u32, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() };
            device.CreateBuffer(&about, None, Some(&mut inputs))?;
            let mut card = D3D11_FEATURE_DATA_D3D11_OPTIONS2::default();
            let shares = device.CheckFeatureSupport(D3D11_FEATURE_D3D11_OPTIONS2, &mut card as *mut _ as _, size_of_val(&card) as u32).is_ok() && card.UnifiedMemoryArchitecture.as_bool();
            Ok(Live { device, context, vertex: vertex.ok_or(E_FAIL)?, inputs: inputs.ok_or(E_FAIL)?, soft: soft.ok_or(E_FAIL)?, shares })
        }
    }
    pub fn sharp(&self, m: &Motif) -> f32 {
        if self.shares {
            m.sharp
        } else {
            1.0
        }
    }
    pub fn load(&self, m: &Motif) -> Result<Program> {
        self.made(m.code)
    }
    pub fn program(&self, source: &str) -> Result<Program> {
        let all = shader::text(source);
        let flow = if all.starts_with(shader::FLOW) { shader::compile(&all, s!("flowing"), s!("ps_5_0"))? } else { vec![] };
        self.made([&shader::compile(&all, s!("pixel"), s!("ps_5_0"))?, &flow])
    }
    fn made(&self, [pixel, flow]: [&[u8]; 2]) -> Result<Program> {
        let made = |code| {
            let mut shader = None;
            unsafe { self.device.CreatePixelShader(code, None, Some(&mut shader))? };
            shader.ok_or_else(|| Error::from(E_FAIL))
        };
        Ok(Program { pixel: made(pixel)?, flow: (!flow.is_empty()).then(|| made(flow)).transpose()? })
    }
    pub fn draw(&self, program: &Program, onto: &ID3D11RenderTargetView, pool: &Option<Pool>, with: &Inputs) {
        let from = pool.as_ref().map_or([None, None], |p| p.sides[p.now].1.clone());
        self.pass(&program.pixel, &[Some(onto.clone())], &from, &Inputs { age: pool.as_ref().map_or(0.0, |p| p.age), ..*with });
    }
    fn pass(&self, shader: &ID3D11PixelShader, onto: &[Option<ID3D11RenderTargetView>], from: &[Option<ID3D11ShaderResourceView>; 2], with: &Inputs) {
        unsafe {
            let c = &self.context;
            c.UpdateSubresource(&self.inputs, 0, None, with as *const _ as _, 0, 0);
            c.PSSetShaderResources(0, Some(&[None, None]));
            c.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: with.size[0], Height: with.size[1], MaxDepth: 1.0, ..Default::default() }]));
            c.OMSetRenderTargets(Some(onto), None);
            c.PSSetShaderResources(0, Some(from));
            c.PSSetSamplers(0, Some(&[Some(self.soft.clone())]));
            c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            c.VSSetShader(&self.vertex, None);
            c.PSSetShader(shader, None);
            c.PSSetConstantBuffers(0, Some(&[Some(self.inputs.clone())]));
            c.Draw(3, 0);
        }
    }
    pub fn target(&self, t: &ID3D11Texture2D) -> Result<ID3D11RenderTargetView> {
        let mut view = None;
        unsafe { self.device.CreateRenderTargetView(t, None, Some(&mut view))? };
        view.ok_or_else(|| E_FAIL.into())
    }
    fn texture(&self, w: u32, h: u32, format: DXGI_FORMAT, read: bool) -> Result<ID3D11Texture2D> {
        let (usage, bind, cpu) = if read { (D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0) } else { (D3D11_USAGE_DEFAULT, D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0, 0) };
        let about = D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            MipLevels: 1,
            ArraySize: 1,
            Format: format,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: usage,
            BindFlags: bind as u32,
            CPUAccessFlags: cpu as u32,
            ..Default::default()
        };
        let mut t = None;
        unsafe { self.device.CreateTexture2D(&about, None, Some(&mut t))? };
        t.ok_or_else(|| E_FAIL.into())
    }
    pub fn picture(&self, program: &Program, pool: &Option<Pool>, w: u32, h: u32, with: Inputs) -> Result<Vec<u8>> {
        unsafe {
            let (t, read) = (self.texture(w, h, DXGI_FORMAT_B8G8R8A8_UNORM, false)?, self.texture(w, h, DXGI_FORMAT_B8G8R8A8_UNORM, true)?);
            self.draw(program, &self.target(&t)?, pool, &Inputs { size: [w as f32, h as f32], ..with });
            self.context.CopyResource(&read, &t);
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            self.context.Map(&read, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
            let out = (0..h as usize).flat_map(|y| std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize), w as usize * 4)).copied().collect();
            self.context.Unmap(&read, 0);
            Ok(out)
        }
    }
    pub fn cost(&self, program: &Program, w: u32, h: u32) -> Result<f64> {
        unsafe {
            let t = self.texture(w, h, DXGI_FORMAT_B8G8R8A8_UNORM, false)?;
            let mut pool = self.pool(program, w, h)?;
            let onto = self.target(&t)?;
            let query = |q| -> Result<ID3D11Query> {
                let mut made = None;
                self.device.CreateQuery(&D3D11_QUERY_DESC { Query: q, MiscFlags: 0 }, Some(&mut made))?;
                made.ok_or_else(|| E_FAIL.into())
            };
            let (span, from, to) = (query(D3D11_QUERY_TIMESTAMP_DISJOINT)?, query(D3D11_QUERY_TIMESTAMP)?, query(D3D11_QUERY_TIMESTAMP)?);
            let mut all = vec![];
            for i in 0..60 {
                let c = &self.context;
                c.Begin(&span);
                c.End(&from);
                let with = Inputs { size: [w as f32, h as f32], time: i as f32 * 0.7, ..Default::default() };
                self.flow(program, &mut pool, &with, STEP);
                self.draw(program, &onto, &pool, &with);
                c.End(&to);
                c.End(&span);
                let wait = |q: &ID3D11Query, p: *mut std::ffi::c_void, n: usize| {
                    for _ in 0..4000 {
                        let _ = c.GetData(q, Some(p), n as u32, 0);
                        if std::ptr::read_volatile(p as *const u64) != 0 {
                            break;
                        }
                        std::thread::sleep(std::time::Duration::from_micros(200));
                    }
                };
                let mut d = D3D11_QUERY_DATA_TIMESTAMP_DISJOINT::default();
                let (mut a, mut b) = (0u64, 0u64);
                wait(&span, &mut d as *mut _ as _, size_of::<D3D11_QUERY_DATA_TIMESTAMP_DISJOINT>());
                wait(&from, &mut a as *mut _ as _, 8);
                wait(&to, &mut b as *mut _ as _, 8);
                if !d.Disjoint.as_bool() && b > a && d.Frequency > 0 {
                    all.push((b - a) as f64 * 1000.0 / d.Frequency as f64);
                }
            }
            all.sort_by(f64::total_cmp);
            all.get(all.len() / 2).copied().ok_or_else(|| E_FAIL.into())
        }
    }
}
