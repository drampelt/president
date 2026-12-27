use bevy::{
    core_pipeline::tonemapping::Tonemapping,
    image::{CompressedImageFormats, ImageSampler, ImageType},
    prelude::*,
    render::{mesh::Indices, render_resource::PrimitiveTopology},
};
use std::collections::HashMap;

pub const BACK: u8 = 53;
#[derive(Clone, Copy)]
pub struct Pose {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
    pub angle: f32,
    pub tilt: f32,
}
impl Pose {
    pub fn at(x: f32, y: f32, z: f32, w: f32, angle: f32) -> Self {
        Self {
            x,
            y,
            z,
            w,
            angle,
            tilt: -0.12,
        }
    }
    pub fn hits(&self, x: f32, y: f32) -> bool {
        let (s, c) = self.angle.sin_cos();
        let (dx, dy) = (x - self.x, (y - self.y) / self.tilt.cos());
        (dx * c - dy * s).abs() <= self.w * 0.5 && (dx * s + dy * c).abs() <= self.w * 0.7032
    }
    fn transform(self, sz: Vec2) -> Transform {
        Transform {
            translation: Vec3::new(self.x - sz.x / 2., sz.y / 2. - self.y, self.z),
            rotation: Quat::from_rotation_x(self.tilt) * Quat::from_rotation_z(self.angle),
            scale: Vec3::splat(self.w),
        }
    }
}
pub struct Item {
    pub id: u64,
    pub face: u8,
    pub to: Pose,
    pub from: Option<Pose>,
    pub wait: f32,
}
#[derive(Default, Resource)]
pub struct Layout {
    pub size: Vec2,
    pub items: Vec<Item>,
}
impl Layout {
    pub fn add(&mut self, id: u64, face: u8, to: Pose, from: Option<Pose>, wait: f32) {
        self.items.push(Item {
            id,
            face,
            to,
            from,
            wait,
        });
    }
}

#[derive(Resource)]
pub(crate) struct Deck {
    cards: Vec<Handle<Mesh>>,
    material: Handle<StandardMaterial>,
    shade: Handle<StandardMaterial>,
}
#[derive(Component)]
pub(crate) struct Felt;
#[derive(Component)]
pub(crate) struct Moving {
    id: u64,
    shadow: bool,
    start: Transform,
    age: f32,
    duration: f32,
    leaving: bool,
}

fn mesh(id: usize) -> Mesh {
    // A rounded, double-sided card with a separate UV island for its back.
    let mut rim = vec![];
    for (j, (x, y)) in [(1., 1.), (-1., 1.), (-1., -1.), (1., -1.)]
        .into_iter()
        .enumerate()
    {
        for i in 0..=6 {
            let a = (j as f32 + i as f32 / 6.) * std::f32::consts::FRAC_PI_2;
            rim.push([x * 0.448 + a.cos() * 0.052, y * 0.651125 + a.sin() * 0.052]);
        }
    }
    let mut pos = vec![];
    let mut normals = vec![];
    let mut uv = vec![];
    let mut idx = vec![];
    let n = rim.len() as u32;
    for (face, z) in [(id, 1.), (53, -1.)] {
        for &[x, y] in &rim {
            pos.push([x, y, z * 0.004]);
            normals.push([0., 0., z]);
            uv.push([
                ((face % 8) as f32 + 0.5 + x * z * 0.99) / 8.,
                ((face / 8) as f32 + 0.5 - y * 0.705) / 7.,
            ]);
        }
    }
    for i in 1..n - 1 {
        idx.extend([0, i, i + 1, n, n + i + 1, n + i]);
    }
    for i in 0..n {
        let j = (i + 1) % n;
        let k = pos.len() as u32;
        for a in [i, i + n, j + n, j] {
            pos.push(pos[a as usize]);
            normals.push([0., 0., 1.]);
            uv.push([0.001, 0.001]);
        }
        idx.extend([k, k + 1, k + 2, k, k + 2, k + 3]);
    }
    Mesh::new(PrimitiveTopology::TriangleList, default())
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, normals)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
}

pub fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut mats: ResMut<Assets<StandardMaterial>>,
    mut images: ResMut<Assets<Image>>,
) {
    let mut png = |data: &[u8]| {
        images.add(
            Image::from_buffer(
                data,
                ImageType::Extension("png"),
                CompressedImageFormats::NONE,
                true,
                ImageSampler::linear(),
                default(),
            )
            .unwrap(),
        )
    };
    let felt = mats.add(StandardMaterial {
        base_color_texture: Some(png(include_bytes!("../assets/felt.png"))),
        unlit: true,
        ..default()
    });
    commands.spawn((
        Felt,
        Mesh3d(meshes.add(Rectangle::default())),
        MeshMaterial3d(felt),
        Transform::from_xyz(0., 0., -150.),
    ));
    commands.insert_resource(Deck {
        cards: (0..54).map(|i| meshes.add(mesh(i))).collect(),
        material: mats.add(StandardMaterial {
            base_color_texture: Some(png(include_bytes!("../assets/deck.png"))),
            perceptual_roughness: 0.86,
            reflectance: 0.18,
            ..default()
        }),
        shade: mats.add(StandardMaterial {
            base_color: Color::srgba(0.01, 0.05, 0.09, 0.31),
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            ..default()
        }),
    });
    commands.spawn((
        Camera3d::default(),
        Projection::Orthographic(OrthographicProjection {
            far: 3200.,
            ..OrthographicProjection::default_3d()
        }),
        Transform::from_xyz(0., 0., 1200.),
        Tonemapping::None,
        Msaa::Off,
    ));
    commands.insert_resource(AmbientLight {
        brightness: 310.,
        ..default()
    });
    commands.spawn((
        DirectionalLight {
            illuminance: 3000.,
            ..default()
        },
        Transform::from_xyz(-3., 5., 9.).looking_at(Vec3::ZERO, Vec3::Y),
    ));
}

pub fn animate(
    mut commands: Commands,
    time: Res<Time>,
    deck: Res<Deck>,
    layout: Res<Layout>,
    mut felt: Single<&mut Transform, (With<Felt>, Without<Moving>)>,
    mut moving: Query<(Entity, &mut Moving, &mut Transform, &mut Mesh3d)>,
) {
    let size = layout.size;
    if size.min_element() < 1. {
        return;
    }
    felt.scale = size.extend(1.);
    let dt = time.delta_secs().min(0.05);
    let mut targets: HashMap<_, _> = layout
        .items
        .iter()
        .flat_map(|item| [false, true].map(|s| ((item.id, s), item)))
        .collect();
    for (entity, mut m, mut t, mut shape) in &mut moving {
        let Some(item) = targets.remove(&(m.id, m.shadow)) else {
            if !m.leaving {
                m.leaving = true;
                m.age = 0.;
            }
            m.age += dt;
            t.translation.y += dt * size.y * 1.4;
            t.rotate_z(dt * 2.);
            t.scale *= (-dt * 14.).exp();
            if m.age > 0.24 {
                commands.entity(entity).despawn();
            }
            continue;
        };
        m.leaving = false;
        shape.0 = deck.cards[item.face as usize].clone();
        m.age += dt;
        let mut target = item.to.transform(size);
        if m.shadow {
            target.translation += Vec3::new(-3., -4., -1.35);
        }
        let f = (m.age / m.duration).clamp(0., 1.);
        let ease = 1. - (1. - f).powi(3);
        let start = if f < 1. { m.start } else { *t };
        let a = if f < 1. { ease } else { 1. - (-dt * 24.).exp() };
        t.translation = start.translation.lerp(target.translation, a);
        t.rotation = start.rotation.slerp(target.rotation, a);
        t.scale = start.scale.lerp(target.scale, a);
        if f < 1. && !m.shadow {
            t.translation.z += 80. * (f * std::f32::consts::PI).sin();
        }
    }
    for ((id, shadow), item) in targets {
        let mut start = item.from.unwrap_or(item.to).transform(size);
        if item.from.is_some() && item.face != BACK {
            start.rotation *= Quat::from_rotation_y(3.12);
        }
        if shadow {
            start.translation.z -= 2.;
        }
        commands.spawn((
            Moving {
                id,
                shadow,
                start,
                age: -item.wait,
                duration: 0.52,
                leaving: false,
            },
            Mesh3d(deck.cards[item.face as usize].clone()),
            MeshMaterial3d(if shadow {
                deck.shade.clone()
            } else {
                deck.material.clone()
            }),
            start,
        ));
    }
}
