//! Procedural assets: tileable textures, meshes and the shared material set.
//! Nothing is loaded from disk, so a missing/corrupt asset can never crash start-up.
use bevy::asset::RenderAssetUsages;
use bevy::image::{ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor};
use bevy::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use bevy::prelude::*;
use bevy::render::render_resource::{Extent3d, TextureDimension, TextureFormat};
use std::collections::HashMap;

// ---------------------------------------------------------------- noise ----
fn hash2(x: i32, y: i32, seed: u32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x27d4_eb2d) ^ (y as u32).wrapping_mul(0x1656_67b1) ^ seed.wrapping_mul(0x9e37_79b9);
    h ^= h >> 15;
    h = h.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 13;
    h = h.wrapping_mul(0xc2b2_ae35);
    h ^= h >> 16;
    (h & 0xffff) as f32 / 65535.0
}
/// Tileable value noise; `period` is the lattice size.
fn vnoise(x: f32, y: f32, period: i32, seed: u32) -> f32 {
    let (xi, yi) = (x.floor() as i32, y.floor() as i32);
    let (fx, fy) = (x - xi as f32, y - yi as f32);
    let (u, v) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let p = |a: i32, b: i32| hash2(a.rem_euclid(period), b.rem_euclid(period), seed);
    let (a, b, c, d) = (p(xi, yi), p(xi + 1, yi), p(xi, yi + 1), p(xi + 1, yi + 1));
    a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v
}
fn fbm(x: f32, y: f32, base: i32, oct: u32, seed: u32) -> f32 {
    let (mut sum, mut amp, mut norm, mut per) = (0.0, 0.5, 0.0, base);
    let mut f = 1.0;
    for o in 0..oct {
        sum += amp * vnoise(x * f, y * f, per, seed + o);
        norm += amp;
        amp *= 0.5;
        f *= 2.0;
        per *= 2;
    }
    sum / norm
}

#[derive(Clone, Copy)]
pub enum TexKind {
    Grass,
    Concrete,
    Rock,
    Metal,
    Wood,
    Lava,
}

/// 128x128 tileable RGBA texture with a full mip chain.
pub fn make_texture(kind: TexKind) -> Image {
    const N: usize = 128;
    let mut px = vec![0u8; N * N * 4];
    for y in 0..N {
        for x in 0..N {
            let (u, v) = (x as f32 / N as f32, y as f32 / N as f32);
            let big = fbm(u * 4.0, v * 4.0, 4, 4, 1);
            let fine = fbm(u * 16.0, v * 16.0, 16, 3, 7);
            let spec = hash2(x as i32, y as i32, 99);
            let c: [f32; 3] = match kind {
                TexKind::Grass => {
                    let g = 0.55 + 0.45 * big;
                    let blade = 0.85 + 0.3 * fine + 0.08 * spec;
                    [0.20 * g * blade + 0.04, 0.40 * g * blade + 0.05, 0.12 * g * blade]
                }
                TexKind::Concrete => {
                    let l = 0.62 + 0.25 * big + 0.12 * (fine - 0.5) + 0.06 * (spec - 0.5);
                    let seam = if x % 64 < 2 || y % 64 < 2 { 0.78 } else { 1.0 };
                    [l * seam, l * seam, l * 0.98 * seam]
                }
                TexKind::Rock => {
                    let strata = (v * 18.0 + big * 4.0).sin() * 0.5 + 0.5;
                    let l = 0.35 + 0.35 * big + 0.15 * strata + 0.1 * fine;
                    [l * 1.05, l * 0.95, l * 0.85]
                }
                TexKind::Metal => {
                    let brush = fbm(u * 2.0, v * 40.0, 2, 2, 5);
                    let l = 0.45 + 0.25 * brush + 0.08 * (spec - 0.5);
                    let rivet = {
                        let (fx, fy) = ((x % 32) as f32 - 16.0, (y % 32) as f32 - 16.0);
                        if (fx * fx + fy * fy).sqrt() < 2.2 && x % 32 < 32 { 1.25 } else { 1.0 }
                    };
                    [l * 0.95 * rivet, l * rivet, l * 1.05 * rivet]
                }
                TexKind::Wood => {
                    let ring = ((u * 10.0 + fbm(u * 3.0, v * 3.0, 3, 3, 3) * 3.0).sin() * 0.5 + 0.5) * 0.3;
                    let l = 0.45 + ring + 0.1 * fine;
                    [l * 0.85, l * 0.55, l * 0.32]
                }
                TexKind::Lava => {
                    let h = fbm(u * 4.0, v * 4.0, 4, 4, 11);
                    let crack = (h * 9.0).sin().abs();
                    let hot = (1.0 - crack * 2.2).clamp(0.0, 1.0);
                    [0.12 + hot * 1.0, 0.03 + hot * 0.45, 0.01 + hot * 0.05]
                }
            };
            let i = (y * N + x) * 4;
            for k in 0..3 {
                px[i + k] = (c[k].clamp(0.0, 1.0) * 255.0) as u8;
            }
            px[i + 3] = 255;
        }
    }
    // mip chain (box filter)
    let mut data = px.clone();
    let (mut w, mut cur) = (N, px);
    let mut levels = 1u32;
    while w > 4 {
        let nw = w / 2;
        let mut next = vec![0u8; nw * nw * 4];
        for y in 0..nw {
            for x in 0..nw {
                for k in 0..4 {
                    let s: u32 = [(0, 0), (1, 0), (0, 1), (1, 1)]
                        .iter()
                        .map(|&(dx, dy)| cur[((y * 2 + dy) * w + x * 2 + dx) * 4 + k] as u32)
                        .sum();
                    next[(y * nw + x) * 4 + k] = (s / 4) as u8;
                }
            }
        }
        data.extend_from_slice(&next);
        cur = next;
        w = nw;
        levels += 1;
    }
    let mut img = Image::new(
        Extent3d { width: N as u32, height: N as u32, depth_or_array_layers: 1 },
        TextureDimension::D2,
        data[..N * N * 4].to_vec(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.data = Some(data);
    img.texture_descriptor.mip_level_count = levels;
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        address_mode_w: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 8,
        ..default()
    });
    img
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
    pub font: Handle<Font>,
    pub font_bold: Handle<Font>,
    pub font_display: Handle<Font>,
    pub ground: Handle<StandardMaterial>,
    pub concrete: Handle<StandardMaterial>,
    pub rock: Handle<StandardMaterial>,
    pub metal: Handle<StandardMaterial>,
    pub wood: Handle<StandardMaterial>,
    pub lava: Handle<StandardMaterial>,
    pub pad_jump: Handle<StandardMaterial>,
    pub pad_boost: Handle<StandardMaterial>,
    pub pad_bounce: Handle<StandardMaterial>,
    pub hook: Handle<StandardMaterial>,
    pub barrel: Handle<StandardMaterial>,
    pub spark: Handle<StandardMaterial>,
    pub fire: Handle<StandardMaterial>,
    pub smoke: Handle<StandardMaterial>,
    pub tracer: Handle<StandardMaterial>,
    pub tracer_alt: Handle<StandardMaterial>,
    pub enemy_glow: Handle<StandardMaterial>,
    pub rope: Handle<StandardMaterial>,
    pub flash: Handle<StandardMaterial>,
    pub cache: HashMap<u32, Handle<StandardMaterial>>,
}

impl Gfx {
    /// Cached opaque PBR material for a quantised colour.
    pub fn mat(&mut self, mats: &mut Assets<StandardMaterial>, rgb: [u8; 3], rough: f32, metal: f32) -> Handle<StandardMaterial> {
        let key = (rgb[0] as u32) << 24 | (rgb[1] as u32) << 16 | (rgb[2] as u32) << 8 | ((rough * 15.0) as u32) << 4 | (metal * 15.0) as u32;
        if let Some(h) = self.cache.get(&key) {
            return h.clone();
        }
        let h = mats.add(StandardMaterial {
            base_color: Color::srgb_u8(rgb[0], rgb[1], rgb[2]),
            perceptual_roughness: rough,
            metallic: metal,
            ..default()
        });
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

pub fn setup_gfx(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
    mut fonts: ResMut<Assets<Font>>,
) {
    let tex = |images: &mut Assets<Image>, k| images.add(make_texture(k));
    let (t_grass, t_conc, t_rock, t_metal, t_wood, t_lava) = (
        tex(&mut images, TexKind::Grass),
        tex(&mut images, TexKind::Concrete),
        tex(&mut images, TexKind::Rock),
        tex(&mut images, TexKind::Metal),
        tex(&mut images, TexKind::Wood),
        tex(&mut images, TexKind::Lava),
    );
    let textured = |t: Handle<Image>, base: Color, rough: f32, metal: f32| StandardMaterial {
        base_color: base,
        base_color_texture: Some(t),
        perceptual_roughness: rough,
        metallic: metal,
        ..default()
    };
    let font = fonts.add(Font::from_bytes(include_bytes!("../assets/fonts/DejaVuSans.ttf").to_vec()));
    let font_bold = fonts.add(Font::from_bytes(include_bytes!("../assets/fonts/DejaVuSans-Bold.ttf").to_vec()));
    // Display font (Bages 3D, demo): Latin letters + space only; everything else falls back to DejaVu.
    let font_display = fonts.add(Font::from_bytes(include_bytes!("../assets/fonts/Bages-ExtrudeRight.otf").to_vec()));
    let g = Gfx {
        cube: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        sphere: meshes.add(Sphere::new(0.5).mesh().uv(20, 12)),
        cyl: meshes.add(Cylinder::new(0.5, 1.0).mesh().resolution(16)),
        cone: meshes.add(Cone::new(0.5, 1.0).mesh().resolution(12)),
        font,
        font_bold,
        font_display,
        ground: mats.add(textured(t_grass, Color::WHITE, 0.95, 0.0)),
        concrete: mats.add(textured(t_conc, Color::srgb(0.9, 0.9, 0.92), 0.85, 0.0)),
        rock: mats.add(textured(t_rock, Color::WHITE, 0.95, 0.0)),
        metal: mats.add(textured(t_metal, Color::srgb(0.8, 0.85, 0.95), 0.45, 0.75)),
        wood: mats.add(textured(t_wood, Color::WHITE, 0.8, 0.0)),
        lava: mats.add(StandardMaterial {
            base_color: Color::WHITE,
            base_color_texture: Some(t_lava.clone()),
            emissive: LinearRgba::rgb(1.4, 0.45, 0.08) * 90.0,
            emissive_texture: Some(t_lava),
            perceptual_roughness: 0.6,
            ..default()
        }),
        pad_jump: mats.add(emissive(Color::srgb(0.1, 0.5, 0.15), LinearRgba::rgb(0.2, 3.0, 0.4) * 60.0)),
        pad_boost: mats.add(emissive(Color::srgb(0.6, 0.35, 0.05), LinearRgba::rgb(3.0, 1.2, 0.1) * 60.0)),
        pad_bounce: mats.add(emissive(Color::srgb(0.6, 0.1, 0.4), LinearRgba::rgb(3.0, 0.2, 1.8) * 60.0)),
        hook: mats.add(emissive(Color::srgb(0.1, 0.5, 0.6), LinearRgba::rgb(0.2, 2.0, 3.0) * 80.0)),
        barrel: mats.add(StandardMaterial { base_color: Color::srgb(0.75, 0.12, 0.08), perceptual_roughness: 0.4, metallic: 0.6, ..default() }),
        spark: mats.add(unlit(LinearRgba::rgb(14.0, 9.0, 2.5))),
        fire: mats.add(unlit(LinearRgba::rgb(10.0, 3.2, 0.5))),
        smoke: mats.add(StandardMaterial { base_color: Color::srgb(0.18, 0.18, 0.2), perceptual_roughness: 1.0, ..default() }),
        tracer: mats.add(unlit(LinearRgba::rgb(12.0, 9.0, 3.0))),
        tracer_alt: mats.add(unlit(LinearRgba::rgb(3.0, 7.0, 14.0))),
        enemy_glow: mats.add(unlit(LinearRgba::rgb(9.0, 0.6, 0.4))),
        rope: mats.add(unlit(LinearRgba::rgb(1.5, 6.0, 9.0))),
        flash: mats.add(unlit(LinearRgba::rgb(20.0, 12.0, 4.0))),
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

fn runs(text: &str) -> Vec<(String, bool)> {
    let mut out: Vec<(String, bool)> = Vec::new();
    for ch in text.chars() {
        let neutral = ch == ' ';
        let disp = ch.is_ascii_alphabetic();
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
    mut q: Query<(Entity, &mut RichLabel, Option<&Children>)>,
    mut colors: Query<&mut TextColor, With<TextSpan>>,
) {
    for (e, mut l, children) in &mut q {
        if l.built != l.text {
            if let Some(ch) = children {
                for k in ch.iter() {
                    c.entity(k).despawn();
                }
            }
            let (size, color, regular) = (l.size, l.color, l.regular);
            let rs = runs(&l.text);
            c.entity(e).with_children(|p| {
                for (s, disp) in rs {
                    let font = if disp { g.font_display.clone() } else if regular { g.font.clone() } else { g.font_bold.clone() };
                    p.spawn((TextSpan::new(s), TextFont { font: font.into(), font_size: FontSize::Px(size), ..default() }, TextColor(color)));
                }
            });
            let t = l.text.clone();
            l.built = t;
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
