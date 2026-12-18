use bevy::prelude::*;
use bevy::{
    asset::RenderAssetUsages,
    camera_controller::free_camera::{FreeCamera, FreeCameraPlugin},
    dev_tools::infinite_grid::{InfiniteGrid, InfiniteGridPlugin, InfiniteGridSettings},
    mesh::{Indices, VertexAttributeValues},
    render::render_resource::PrimitiveTopology,
};
use bevy_egui::{EguiContexts, EguiPlugin, EguiPrimaryContextPass, egui};
use manifold_rust::manifold::Manifold;

#[derive(Component, Default)]
struct ManifoldComponent(Manifold);

fn main() {
    App::new()
        .add_plugins((
            DefaultPlugins,
            EguiPlugin::default(),
            FreeCameraPlugin,
            InfiniteGridPlugin,
        ))
        .insert_resource(NewShape(Shape::new(ShapeType::Sphere)))
        .add_systems(Startup, (setup,))
        .add_systems(EguiPrimaryContextPass, ui_example_system)
        .add_systems(Update, (generate_meshes_from_shapes, remesh))
        .run();
}

#[derive(Component)]
struct ManifoldMesh;

use manifold_rust::linalg::{Vec2 as MVec2, Vec3 as MVec3};

#[derive(Resource)]
struct NewShape(Shape);

enum ShapeType {
    Cuboid,
    Cylinder,
    Sphere,
    Extrusion,
}

#[derive(Component, Clone)]
enum Shape {
    Cuboid {
        size: MVec3,
        center: bool,
    },
    Cylinder {
        height: f64,
        radius_low: f64,
        radius_high: f64,
        circular_segments: i32,
        center: bool,
    },
    Sphere {
        radius: f64,
        circular_segments: i32,
    },
    Extrusion {
        cross_section: Vec<Vec<MVec2>>,
        height: f64,
        n_divisions: u32,
        twist_degrees: f64,
        scale_top: MVec2,
    },
}

impl Shape {
    fn new(ty: ShapeType) -> Self {
        match ty {
            ShapeType::Cuboid => Self::Cuboid {
                size: MVec3::splat(1.0),
                center: true,
            },
            ShapeType::Cylinder => Self::Cylinder {
                height: 1.0,
                radius_low: 0.5,
                radius_high: 0.5,
                circular_segments: 8,
                center: true,
            },
            ShapeType::Sphere => Self::Sphere {
                radius: 0.5,
                circular_segments: 8,
            },
            ShapeType::Extrusion => Self::slope([1.0; 3]),
        }
    }

    fn as_extrusion(&self) -> Option<Self> {
        todo!()
    }

    fn cone(height: f64, radius: f64, circular_segments: i32, center: bool) -> Self {
        Self::Cylinder {
            height,
            radius_low: 0.0,
            radius_high: radius,
            circular_segments,
            center,
        }
    }

    fn slope([x, y, z]: [f64; 3]) -> Self {
        Self::Extrusion {
            cross_section: vec![vec![
                MVec2::new(0.0, 0.0),
                MVec2::new(x, 0.0),
                MVec2::new(0.0, y),
            ]],
            height: z,
            n_divisions: 0,
            twist_degrees: 0.0,
            scale_top: MVec2::splat(1.0),
        }
    }

    fn manifold(&self) -> Manifold {
        match self {
            &Self::Cuboid { size, center } => Manifold::cube(size, center),
            &Self::Cylinder {
                height,
                radius_low,
                radius_high,
                circular_segments,
                center,
            } => Manifold::cylinder_centered(
                height,
                radius_low,
                radius_high,
                circular_segments,
                center,
            ),
            &Self::Sphere {
                radius,
                circular_segments,
            } => Manifold::sphere(radius, circular_segments),
            &Self::Extrusion {
                ref cross_section,
                height,
                n_divisions,
                twist_degrees,
                scale_top,
            } => Manifold::extrude(
                cross_section,
                height,
                n_divisions as i32,
                twist_degrees,
                scale_top,
            ),
        }
    }
}

fn remesh(
    mut meshes: ResMut<Assets<Mesh>>,
    manifolds: Query<&ManifoldComponent>,
    mesh_query: Query<&Mesh3d, With<ManifoldMesh>>,
) {
    let mesh_handle = mesh_query.single().expect("Query not successful");
    let mut mesh = meshes.get_mut(mesh_handle).unwrap();

    let manifolds: Vec<Manifold> = manifolds.iter().map(|m| m.0.clone()).collect();

    let manifold = Manifold::batch_boolean(&manifolds, manifold_rust::types::OpType::Add);

    let mut manifold = manifold.get_mesh_gl(0);
    // flip normals
    manifold.tri_verts.reverse();

    mesh.insert_attribute(
        Mesh::ATTRIBUTE_POSITION,
        VertexAttributeValues::Float32x3(
            manifold
                .vert_properties
                .chunks(3)
                .map(|chunk| <[f32; 3]>::try_from(chunk).unwrap())
                .collect(),
        ),
    );

    mesh.insert_indices(bevy::mesh::Indices::U32(manifold.tri_verts));

    mesh.compute_normals();
}

fn generate_meshes_from_shapes(mut query: Query<(&mut ManifoldComponent, &Shape)>) {
    for (mut manifold, shape) in query.iter_mut() {
        manifold.0 = shape.manifold();
    }
}

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    commands.spawn((
        Mesh3d(
            meshes.add(
                Mesh::new(
                    PrimitiveTopology::TriangleList,
                    RenderAssetUsages::MAIN_WORLD | RenderAssetUsages::RENDER_WORLD,
                )
                .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, Vec::<[f32; 3]>::new())
                .with_inserted_indices(Indices::U32(vec![])),
            ),
        ),
        MeshMaterial3d(materials.add(StandardMaterial { ..default() })),
        ManifoldMesh,
    ));

    commands.spawn((PointLight::default(), Transform::from_xyz(0.0, 0.0, 0.0)));

    commands.spawn((
        // You need to spawn an entity with this component
        InfiniteGrid,
        // Optional component you can use to configure the grid
        InfiniteGridSettings::default(),
    ));

    commands.spawn((
        Camera3d::default(),
        Transform::from_xyz(-5.0, 1.0, 0.0).looking_to(Vec3::X, Vec3::Y),
        // This component stores all camera settings and state, which is used by the FreeCameraPlugin to
        // control it. These properties can be changed at runtime, but beware the controller system is
        // constantly using and modifying those values unless the enabled field is false.
        FreeCamera {
            sensitivity: 0.2,
            friction: 25.0,
            walk_speed: 3.0,
            run_speed: 9.0,
            ..default()
        },
    ));
}
fn ui_example_system(
    mut contexts: EguiContexts,
    mut new_shape: ResMut<NewShape>,
    mut shapes: Query<(Entity, &mut Shape)>,
    mut commands: Commands,
) -> Result {
    egui::Window::new("Hello").show(contexts.ctx_mut()?, |ui| {
        shape_ui(&mut new_shape.0, ui);

        if ui.button("Add").clicked() {
            commands.spawn((new_shape.0.clone(), ManifoldComponent::default()));
        }

        for (entity, mut shape) in shapes.iter_mut() {
            shape_ui(&mut shape, ui);

            if ui.button("Delete").clicked() {
                commands.entity(entity).despawn();
            }
        }
    });
    Ok(())
}

fn shape_ui(shape: &mut Shape, ui: &mut egui::Ui) {
    match *shape {
        Shape::Sphere {
            ref mut radius,
            ref mut circular_segments,
        } => {
            ui.add(egui::Slider::new(radius, -10.0..=10.0));
            ui.add(egui::Slider::new(circular_segments, -10..=128));
        }
        _ => {}
    }
}
