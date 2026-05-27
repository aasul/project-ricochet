use bevy::{
    animation::AnimationPlugin,
    asset::{AssetPlugin, LoadState, RecursiveDependencyLoadState},
    gltf::{Gltf, GltfPlugin},
    image::ImagePlugin,
    mesh::MeshPlugin,
    prelude::*,
    scene::ScenePlugin,
    world_serialization::WorldSerializationPlugin,
};
use std::{
    path::Path,
    thread,
    time::{Duration, Instant},
};

fn main() {
    let mut app = App::new();
    app.add_plugins((
        MinimalPlugins,
        AssetPlugin {
            file_path: String::from("assets"),
            ..default()
        },
        TransformPlugin,
        ScenePlugin,
        WorldSerializationPlugin,
        ImagePlugin::default(),
        MeshPlugin,
        AnimationPlugin,
        GltfPlugin::default(),
    ));
    app.init_asset::<StandardMaterial>();
    app.finish();
    app.cleanup();
    let server = app.world().resource::<AssetServer>().clone();
    let mut list = Vec::new();
    for file in std::env::args().skip(1) {
        let path = Path::new(&file).strip_prefix("assets").unwrap();
        list.push((file.clone(), server.load::<Gltf>(path.to_path_buf())));
    }
    let deadline = Instant::now() + Duration::from_secs(45);
    loop {
        app.update();
        let mut pending = 0;
        for (path, handle) in &list {
            match (
                server.load_state(handle.id()),
                server.recursive_dependency_load_state(handle.id()),
            ) {
                (LoadState::Loaded, RecursiveDependencyLoadState::Loaded) => (),
                (LoadState::Failed(error), _) => panic!("{path} failed: {error}"),
                (_, RecursiveDependencyLoadState::Failed(error)) => {
                    panic!("{path} dependency failed: {error}")
                }
                _ => pending += 1,
            }
        }
        if pending == 0 {
            break;
        }
        assert!(Instant::now() < deadline, "{pending} assets pending");
        thread::sleep(Duration::from_millis(16));
    }
    let loaded = app.world().resource::<Assets<Gltf>>();
    for (file, handle) in list {
        let gltf = loaded.get(&handle).unwrap();
        println!(
            "{file}: {} nodes, {} meshes, {} named clips",
            gltf.named_nodes.len(),
            gltf.meshes.len(),
            gltf.named_animations.len()
        );
    }
}
