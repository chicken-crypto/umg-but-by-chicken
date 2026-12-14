//! Assets: models/textures from the supplied packs (embedded in the binary), procedural helper
//! meshes and the shared material set. Everything is embedded with `include_bytes!`, so there is no
//! file lookup at run time and a missing file cannot crash start-up.
use bevy::asset::RenderAssetUsages;
use bevy::audio::AudioSource;
use bevy::image::{CompressedImageFormats, ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor, ImageType};
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::collections::HashMap;

/// Mesh from the compact `.bin` format written by the asset converter.
pub fn mesh_from_bin(b: &[u8]) -> Mesh {
    let rd = |o: usize| u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    let f = |o: usize| f32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]);
    let (n, m) = (rd(0) as usize, rd(4) as usize);
    let mut o = 8;
    let mut pos = Vec::with_capacity(n);
    for i in 0..n {
        pos.push([f(o + i * 12), f(o + i * 12 + 4), f(o + i * 12 + 8)]);
    }
    o += n * 12;
    let mut nor = Vec::with_capacity(n);
    for i in 0..n {
        nor.push([f(o + i * 12), f(o + i * 12 + 4), f(o + i * 12 + 8)]);
    }
    o += n * 12;
    let mut uv = Vec::with_capacity(n);
    for i in 0..n {
        uv.push([f(o + i * 8), 1.0 - f(o + i * 8 + 4)]);
    }
    o += n * 8;
    let idx: Vec<u32> = (0..m).map(|i| rd(o + i * 4)).collect();
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    mesh.insert_indices(Indices::U32(idx));
    mesh
}

fn add_mips(img: &mut Image) {
    let (w, h) = (img.width() as usize, img.height() as usize);
    let Some(base) = img.data.clone() else { return };
    if w != h || !w.is_power_of_two() || w < 8 || base.len() != w * h * 4 {
        return;
    }
    let mut data = base.clone();
    let (mut cur, mut sz, mut levels) = (base, w, 1u32);
    while sz > 4 {
        let nw = sz / 2;
        let mut next = vec![0u8; nw * nw * 4];
        for y in 0..nw {
            for x in 0..nw {
                for k in 0..4 {
                    let s: u32 = [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|&(dx, dy)| cur[((y * 2 + dy) * sz + x * 2 + dx) * 4 + k] as u32).sum();
                    next[(y * nw + x) * 4 + k] = (s / 4) as u8;
                }
            }
        }
        data.extend_from_slice(&next);
        cur = next;
        sz = nw;
        levels += 1;
    }
    img.data = Some(data);
    img.texture_descriptor.mip_level_count = levels;
}

/// Decode an embedded JPEG/PNG; falls back to a 1x1 grey pixel (never panics).
pub fn load_tex(bytes: &[u8], ext: &'static str, srgb: bool) -> Image {
    let sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        address_mode_w: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    });
    match Image::from_buffer(bytes, ImageType::Extension(ext), CompressedImageFormats::NONE, srgb, sampler, RenderAssetUsages::RENDER_WORLD) {
        Ok(mut img) => {
            add_mips(&mut img);
            img
        }
        Err(_) => Image::new_fill(
            Extent3d { width: 1, height: 1, depth_or_array_layers: 1 },
            TextureDimension::D2,
            &[128, 128, 128, 255],
            if srgb { TextureFormat::Rgba8UnormSrgb } else { TextureFormat::Rgba8Unorm },
            RenderAssetUsages::RENDER_WORLD,
        ),
    }
}

// --------------------------------------------------------------- meshes ----
/// Flat shaded triangle soup with triplanar UVs (world-consistent tiling).
pub fn flat_mesh(tris: &[[Vec3; 3]], uv_scale: f32) -> Mesh {
    let mut pos = Vec::with_capacity(tris.len() * 3);
    let mut nor = Vec::with_capacity(tris.len() * 3);
    let mut uv = Vec::with_capacity(tris.len() * 3);
    for t in tris {
        let n = (t[1] - t[0]).cross(t[2] - t[0]).normalize_or_zero();
        let a = n.abs();
        for p in t {
            pos.push(p.to_array());
            nor.push(n.to_array());
            let (u, v) = if a.y >= a.x && a.y >= a.z {
                (p.x, p.z)
            } else if a.x >= a.z {
                (p.z, p.y)
            } else {
                (p.x, p.y)
            };
            uv.push([u * uv_scale, v * uv_scale]);
        }
    }
    let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor);
    m.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    m
}

fn quad(a: Vec3, b: Vec3, c: Vec3, d: Vec3) -> [[Vec3; 3]; 2] {
    [[a, b, c], [a, c, d]]
}

pub fn box_mesh(size: Vec3, uv_scale: f32) -> Mesh {
    let h = size * 0.5;
    let (x0, x1, y0, y1, z0, z1) = (-h.x, h.x, -h.y, h.y, -h.z, h.z);
    let v = |x, y, z| Vec3::new(x, y, z);
    let mut t: Vec<[Vec3; 3]> = Vec::new();
    for q in [
        quad(v(x0, y1, z1), v(x1, y1, z1), v(x1, y1, z0), v(x0, y1, z0)), // +y
        quad(v(x0, y0, z0), v(x1, y0, z0), v(x1, y0, z1), v(x0, y0, z1)), // -y
        quad(v(x1, y0, z1), v(x1, y0, z0), v(x1, y1, z0), v(x1, y1, z1)), // +x
        quad(v(x0, y0, z0), v(x0, y0, z1), v(x0, y1, z1), v(x0, y1, z0)), // -x
        quad(v(x0, y0, z1), v(x1, y0, z1), v(x1, y1, z1), v(x0, y1, z1)), // +z
        quad(v(x1, y0, z0), v(x0, y0, z0), v(x0, y1, z0), v(x1, y1, z0)), // -z
    ] {
        t.extend_from_slice(&q);
    }
    flat_mesh(&t, uv_scale)
}

/// Ramp rising along local +X. Local origin is the centre of the footprint at y=0.
pub fn wedge_mesh(len: f32, height: f32, width: f32, uv_scale: f32) -> Mesh {
    let (l, w) = (len * 0.5, width * 0.5);
    let v = |x, y, z| Vec3::new(x, y, z);
    let mut t: Vec<[Vec3; 3]> = Vec::new();
    t.extend_from_slice(&quad(v(-l, 0.0, -w), v(l, 0.0, -w), v(l, 0.0, w), v(-l, 0.0, w))); // bottom (faces -y after winding fix below)
    // fix bottom winding to face down
    let n = t.len();
    for tri in &mut t[..n] {
        tri.swap(1, 2);
    }
    t.extend_from_slice(&quad(v(-l, 0.0, w), v(l, height, w), v(l, height, -w), v(-l, 0.0, -w))); // slope
    t.extend_from_slice(&quad(v(l, 0.0, w), v(l, 0.0, -w), v(l, height, -w), v(l, height, w))); // back (+x)
    t.push([v(-l, 0.0, w), v(l, 0.0, w), v(l, height, w)]); // side +z
    t.push([v(l, 0.0, -w), v(-l, 0.0, -w), v(l, height, -w)]); // side -z
    flat_mesh(&t, uv_scale)
}

fn uv_sphere_dirs(seg: usize, rings: usize) -> (Vec<Vec3>, Vec<u32>) {
    let mut d = Vec::new();
    for r in 0..=rings {
        let phi = std::f32::consts::PI * r as f32 / rings as f32;
        for s in 0..=seg {
            let th = std::f32::consts::TAU * s as f32 / seg as f32;
            d.push(Vec3::new(phi.sin() * th.cos(), phi.cos(), phi.sin() * th.sin()));
        }
    }
    let mut idx = Vec::new();
    for r in 0..rings {
        for s in 0..seg {
            let a = (r * (seg + 1) + s) as u32;
            let b = a + (seg + 1) as u32;
            idx.extend_from_slice(&[a, a + 1, b, b, a + 1, b + 1]);
        }
    }
    (d, idx)
}

/// Inside-out dome with vertex colours that the sky system rewrites every frame.
pub fn sky_dome(radius: f32) -> Mesh {
    let (dirs, idx) = uv_sphere_dirs(48, 28);
    let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, dirs.iter().map(|d| (*d * radius).to_array()).collect::<Vec<_>>());
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, dirs.iter().map(|d| (-*d).to_array()).collect::<Vec<_>>());
    m.insert_attribute(Mesh::ATTRIBUTE_UV_0, vec![[0.0f32, 0.0]; dirs.len()]);
    m.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![[0.1f32, 0.2, 0.5, 1.0]; dirs.len()]);
    m.insert_indices(Indices::U32(idx));
    m
}

pub fn dome_dirs(m: &Mesh) -> Vec<Vec3> {
    match m.attribute(Mesh::ATTRIBUTE_POSITION) {
        Some(VertexAttributeValues::Float32x3(p)) => p.iter().map(|v| Vec3::from(*v).normalize_or_zero()).collect(),
        _ => Vec::new(),
    }
}

/// A field of tiny camera-facing-ish quads scattered over the sphere = stars.
pub fn star_field(count: usize, radius: f32) -> Mesh {
    let mut pos = Vec::new();
    let mut nor = Vec::new();
    let mut uv = Vec::new();
    let mut idx = Vec::new();
    for i in 0..count {
        let d = crate::util::rdir();
        let d = Vec3::new(d.x, d.y.abs() * 0.9 + 0.05, d.z).normalize();
        let size = radius * crate::util::rr(0.0012, 0.0032);
        let up = if d.y.abs() > 0.95 { Vec3::X } else { Vec3::Y };
        let r = d.cross(up).normalize() * size;
        let u = d.cross(r).normalize() * size;
        let c = d * radius;
        let base = (i * 4) as u32;
        for p in [c - r - u, c + r - u, c + r + u, c - r + u] {
            pos.push(p.to_array());
            nor.push((-d).to_array());
            uv.push([0.0f32, 0.0]);
        }
        idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
    }
    let mut m = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor);
    m.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    m.insert_indices(Indices::U32(idx));
    m
}

// ------------------------------------------------------------ resources ----
#[derive(Resource)]
pub struct Gfx {
    pub cube: Handle<Mesh>,
    pub sphere: Handle<Mesh>,
    pub cyl: Handle<Mesh>,
    pub cone: Handle<Mesh>,
    pub m_ak: Handle<Mesh>,
    pub m_lamp: Handle<Mesh>,
    pub m_stairs: Handle<Mesh>,
    pub m_roller: Handle<Mesh>,
    pub m_wall: Handle<Mesh>,
    /// DejaVu (Cyrillic fallback)
    pub font: Handle<Font>,
    pub font_bold: Handle<Font>,
    /// Original game font (Comic Neue, Latin only) and the optional Bages display font
    pub game_bold: Handle<Font>,
    pub game_regular: Handle<Font>,
    pub bages: Handle<Font>,
    pub asphalt: Handle<StandardMaterial>,
    pub brick: Handle<StandardMaterial>,
    pub ramp: Handle<StandardMaterial>,
    pub crack: Handle<StandardMaterial>,
    pub lamp: Handle<StandardMaterial>,
    pub ak: Handle<StandardMaterial>,
    pub steel: Handle<StandardMaterial>,
    pub pad_jump: Handle<StandardMaterial>,
    pub pad_boost: Handle<StandardMaterial>,
    pub pad_bounce: Handle<StandardMaterial>,
    pub hook: Handle<StandardMaterial>,
    pub barrel: Handle<StandardMaterial>,
    pub spark: Handle<StandardMaterial>,
    pub fire: Handle<StandardMaterial>,
    pub smoke: Handle<StandardMaterial>,
    pub debris: Handle<StandardMaterial>,
    pub brass: Handle<StandardMaterial>,
    pub tracer: Handle<StandardMaterial>,
    pub tracer_alt: Handle<StandardMaterial>,
    pub enemy_glow: Handle<StandardMaterial>,
    pub rope: Handle<StandardMaterial>,
    pub flash: Handle<StandardMaterial>,
    pub icon_tip: Handle<Image>,
    pub icon_telegram: Handle<Image>,
    pub icon_discord: Handle<Image>,
    pub icon_github: Handle<Image>,
    pub cache: HashMap<u32, Handle<StandardMaterial>>,
}

impl Gfx {
    /// Cached opaque PBR material for a quantised colour.
    pub fn mat(&mut self, mats: &mut Assets<StandardMaterial>, rgb: [u8; 3], rough: f32, metal: f32) -> Handle<StandardMaterial> {
        let key = (rgb[0] as u32) << 24 | (rgb[1] as u32) << 16 | (rgb[2] as u32) << 8 | ((rough * 15.0) as u32) << 4 | (metal * 15.0) as u32;
        if let Some(h) = self.cache.get(&key) {
            return h.clone();
        }
        let h = mats.add(StandardMaterial { base_color: Color::srgb_u8(rgb[0], rgb[1], rgb[2]), perceptual_roughness: rough, metallic: metal, ..default() });
        self.cache.insert(key, h.clone());
        h
    }
}

fn unlit(c: LinearRgba) -> StandardMaterial {
    StandardMaterial { base_color: Color::LinearRgba(c), unlit: true, fog_enabled: false, ..default() }
}
fn emissive(base: Color, e: LinearRgba) -> StandardMaterial {
    StandardMaterial { base_color: base, emissive: e, ..default() }
}

#[derive(Resource)]
pub struct Sfx {
    pub shots: Vec<Handle<AudioSource>>,
    pub tail: Handle<AudioSource>,
}

pub fn setup_gfx(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut fonts: ResMut<Assets<Font>>,
    mut sounds: ResMut<Assets<AudioSource>>,
) {
    let mut tex = |b: &[u8], srgb: bool| images.add(load_tex(b, "jpg", srgb));
    let t_asp = tex(include_bytes!("../assets/tex/asphalt_albedo.jpg"), true);
    let t_asp_n = tex(include_bytes!("../assets/tex/asphalt_normal.jpg"), false);
    let t_asp_o = tex(include_bytes!("../assets/tex/asphalt_orm.jpg"), false);
    let t_wall = tex(include_bytes!("../assets/tex/wall_albedo.jpg"), true);
    let t_wall_n = tex(include_bytes!("../assets/tex/wall_normal.jpg"), false);
    let t_ramp = tex(include_bytes!("../assets/tex/ramp_albedo.jpg"), true);
    let t_ramp_n = tex(include_bytes!("../assets/tex/ramp_normal.jpg"), false);
    let t_crack = tex(include_bytes!("../assets/tex/crack.jpg"), true);
    let t_lamp = tex(include_bytes!("../assets/tex/lamp_albedo.jpg"), true);
    let t_lamp_e = tex(include_bytes!("../assets/tex/lamp_emissive.jpg"), true);
    let t_lamp_n = tex(include_bytes!("../assets/tex/lamp_normal.jpg"), false);
    let t_ak = tex(include_bytes!("../assets/tex/ak_albedo.jpg"), true);
    let t_ak_n = tex(include_bytes!("../assets/tex/ak_normal.jpg"), false);
    let t_ak_o = tex(include_bytes!("../assets/tex/ak_orm.jpg"), false);
    let png = |b: &[u8], images: &mut Assets<Image>| images.add(load_tex(b, "png", true));
    let icon_tip = png(include_bytes!("../assets/ui/tip_1.png"), &mut images);
    let icon_telegram = png(include_bytes!("../assets/ui/telegram.png"), &mut images);
    let icon_discord = png(include_bytes!("../assets/ui/discord.png"), &mut images);
    let icon_github = png(include_bytes!("../assets/ui/github.png"), &mut images);

    let font = fonts.add(Font::from_bytes(include_bytes!("../assets/fonts/DejaVuSans.ttf").to_vec()));
    let font_bold = fonts.add(Font::from_bytes(include_bytes!("../assets/fonts/DejaVuSans-Bold.ttf").to_vec()));
    let game_bold = fonts.add(Font::from_bytes(include_bytes!("../assets/fonts/ComicNeue-Bold.ttf").to_vec()));
    let game_regular = fonts.add(Font::from_bytes(include_bytes!("../assets/fonts/ComicNeue-Regular.ttf").to_vec()));
    let bages = fonts.add(Font::from_bytes(include_bytes!("../assets/fonts/Bages-ExtrudeRight.otf").to_vec()));

    let src = |b: &'static [u8]| AudioSource { bytes: b.into() };
    let sfx = Sfx {
        shots: vec![
            sounds.add(src(include_bytes!("../assets/audio/ak_shot1.ogg"))),
            sounds.add(src(include_bytes!("../assets/audio/ak_shot2.ogg"))),
            sounds.add(src(include_bytes!("../assets/audio/ak_shot3.ogg"))),
        ],
        tail: sounds.add(src(include_bytes!("../assets/audio/ak_tail.ogg"))),
    };
    commands.insert_resource(sfx);

    let pbr = |base: Handle<Image>, normal: Option<Handle<Image>>, orm: Option<Handle<Image>>, rough: f32| StandardMaterial {
        base_color_texture: Some(base),
        normal_map_texture: normal,
        occlusion_texture: orm.clone(),
        metallic_roughness_texture: orm,
        perceptual_roughness: rough,
        metallic: if rough < 0.0 { 0.0 } else { 1.0 },
        ..default()
    };
    let asphalt = mats.add(StandardMaterial { perceptual_roughness: 1.0, metallic: 1.0, ..pbr(t_asp, Some(t_asp_n), Some(t_asp_o), 1.0) });
    let brick = mats.add(StandardMaterial { perceptual_roughness: 0.9, metallic: 0.0, normal_map_texture: Some(t_wall_n), base_color_texture: Some(t_wall), ..default() });
    let ramp = mats.add(StandardMaterial { perceptual_roughness: 0.85, metallic: 0.0, normal_map_texture: Some(t_ramp_n), base_color_texture: Some(t_ramp), ..default() });
    let crack = mats.add(StandardMaterial { perceptual_roughness: 0.9, metallic: 0.0, base_color_texture: Some(t_crack), ..default() });
    let lamp = mats.add(StandardMaterial {
        perceptual_roughness: 0.6,
        metallic: 0.0,
        base_color_texture: Some(t_lamp),
        normal_map_texture: Some(t_lamp_n),
        emissive: LinearRgba::rgb(40.0, 34.0, 20.0),
        emissive_texture: Some(t_lamp_e),
        ..default()
    });
    let ak = mats.add(StandardMaterial { perceptual_roughness: 1.0, metallic: 1.0, ..pbr(t_ak, Some(t_ak_n), Some(t_ak_o), 1.0) });

    let g = Gfx {
        cube: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        sphere: meshes.add(Sphere::new(0.5).mesh().uv(20, 12)),
        cyl: meshes.add(Cylinder::new(0.5, 1.0).mesh().resolution(16)),
        cone: meshes.add(Cone::new(0.5, 1.0).mesh().resolution(12)),
        m_ak: meshes.add(mesh_from_bin(include_bytes!("../assets/models/ak.bin"))),
        m_lamp: meshes.add(mesh_from_bin(include_bytes!("../assets/models/lamp.bin"))),
        m_stairs: meshes.add(mesh_from_bin(include_bytes!("../assets/models/stairs.bin"))),
        m_roller: meshes.add(mesh_from_bin(include_bytes!("../assets/models/roller.bin"))),
        m_wall: meshes.add(mesh_from_bin(include_bytes!("../assets/models/wall.bin"))),
        font,
        font_bold,
        game_bold,
        game_regular,
        bages,
        asphalt,
        brick,
        ramp,
        crack,
        lamp,
        ak,
        steel: mats.add(StandardMaterial { base_color: Color::srgb(0.22, 0.24, 0.28), perceptual_roughness: 0.4, metallic: 0.85, ..default() }),
        pad_jump: mats.add(emissive(Color::srgb(0.1, 0.5, 0.15), LinearRgba::rgb(0.2, 3.0, 0.4) * 60.0)),
        pad_boost: mats.add(emissive(Color::srgb(0.6, 0.35, 0.05), LinearRgba::rgb(3.0, 1.2, 0.1) * 60.0)),
        pad_bounce: mats.add(emissive(Color::srgb(0.6, 0.1, 0.4), LinearRgba::rgb(3.0, 0.2, 1.8) * 60.0)),
        hook: mats.add(emissive(Color::srgb(0.1, 0.5, 0.6), LinearRgba::rgb(0.2, 2.0, 3.0) * 80.0)),
        barrel: mats.add(StandardMaterial { base_color: Color::srgb(0.75, 0.12, 0.08), perceptual_roughness: 0.4, metallic: 0.6, ..default() }),
        spark: mats.add(unlit(LinearRgba::rgb(14.0, 9.0, 2.5))),
        fire: mats.add(unlit(LinearRgba::rgb(10.0, 3.2, 0.5))),
        smoke: mats.add(StandardMaterial { base_color: Color::srgb(0.18, 0.18, 0.2), perceptual_roughness: 1.0, ..default() }),
        debris: mats.add(StandardMaterial { base_color: Color::srgb(0.42, 0.36, 0.3), perceptual_roughness: 1.0, ..default() }),
        brass: mats.add(StandardMaterial { base_color: Color::srgb(0.9, 0.65, 0.2), perceptual_roughness: 0.3, metallic: 1.0, ..default() }),
        tracer: mats.add(unlit(LinearRgba::rgb(12.0, 9.0, 3.0))),
        tracer_alt: mats.add(unlit(LinearRgba::rgb(3.0, 7.0, 14.0))),
        enemy_glow: mats.add(unlit(LinearRgba::rgb(9.0, 0.6, 0.4))),
        rope: mats.add(unlit(LinearRgba::rgb(1.5, 6.0, 9.0))),
        flash: mats.add(unlit(LinearRgba::rgb(20.0, 12.0, 4.0))),
        icon_tip,
        icon_telegram,
        icon_discord,
        icon_github,
        cache: HashMap::new(),
    };
    commands.insert_resource(g);
}

// --------------------------------------------------------------- text ----
/// Text that is drawn with the display font wherever the font has the glyphs
/// (Latin letters) and with DejaVu for digits, punctuation and Cyrillic.
#[derive(Component)]
pub struct RichLabel {
    pub text: String,
    pub size: f32,
    pub color: Color,
    pub regular: bool,
    built: String,
}

impl RichLabel {
    pub fn new(text: impl Into<String>, size: f32, color: Color) -> Self {
        Self { text: text.into(), size, color, regular: false, built: String::from("\u{1}") }
    }
    pub fn regular(mut self) -> Self {
        self.regular = true;
        self
    }
    pub fn set(&mut self, s: String) {
        if self.text != s {
            self.text = s;
        }
    }
    pub fn bundle(self) -> impl Bundle {
        let c = self.color;
        (self, Text::new(""), TextColor(c), Pickable::IGNORE)
    }
}

/// Which characters the chosen UI font can draw.
fn covered(ch: char, bages: bool) -> bool {
    if bages { ch.is_ascii_alphabetic() } else { (ch as u32) >= 0x21 && (ch as u32) <= 0xff }
}

fn runs(text: &str, bages: bool) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = Vec::new();
    for ch in text.chars() {
        let neutral = ch == ' ';
        let disp = covered(ch, bages);
        match out.last_mut() {
            Some((s, k)) if neutral || *k == disp => s.push(ch),
            _ => out.push((ch.to_string(), disp)),
        }
    }
    out
}

pub fn rich_label_system(
    mut c: Commands,
    g: Res<Gfx>,
    settings: Res<crate::settings::Settings>,
    mut q: Query<(Entity, &mut RichLabel, Option<&Children>)>,
    mut colors: Query<&mut TextColor, With<TextSpan>>,
) {
    let bages = settings.font == crate::settings::UiFont::Bages;
    let tag = if bages { "\u{2}" } else { "" };
    for (e, mut l, children) in &mut q {
        let want = format!("{tag}{}", l.text);
        if l.built != want {
            if let Some(ch) = children {
                for k in ch.iter() {
                    c.entity(k).despawn();
                }
            }
            let (size, color, regular) = (l.size, l.color, l.regular);
            let rs = runs(&l.text, bages);
            c.entity(e).with_children(|p| {
                for (s, disp) in rs {
                    let font = if disp {
                        if bages { g.bages.clone() } else if regular { g.game_regular.clone() } else { g.game_bold.clone() }
                    } else if regular {
                        g.font.clone()
                    } else {
                        g.font_bold.clone()
                    };
                    p.spawn((TextSpan::new(s), TextFont { font: font.into(), font_size: FontSize::Px(size), ..default() }, TextColor(color)));
                }
            });
            l.built = want;
        } else if let Some(ch) = children {
            for k in ch.iter() {
                if let Ok(mut tc) = colors.get_mut(k)
                    && tc.0 != l.color
                {
                    tc.0 = l.color;
                }
            }
        }
    }
}
