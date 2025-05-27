use bevy::{
    asset::RenderAssetUsages,
    image::ImageSampler,
    prelude::*,
    render::render_resource::{Extent3d, TextureDimension, TextureFormat},
};

#[derive(Resource)]
pub struct UiTextures {
    /// Use with `NodeImageMode::Sliced` and `BorderRect::all(14.0)`.
    pub panel_chamfer: Handle<Image>,
    pub vignette_radial: Handle<Image>,
    pub damage_arc: Handle<Image>,
    pub threat_chevron: Handle<Image>,
    /// The chamfers and outline fit inside a 5 px slice border.
    pub keycap_frame: Handle<Image>,
}

impl FromWorld for UiTextures {
    fn from_world(world: &mut World) -> Self {
        let mut images = world.resource_mut::<Assets<Image>>();
        Self {
            panel_chamfer: images.add(rgba_image(64, 64, |x, y| {
                let edge = x
                    .min(y)
                    .min(64.0 - x)
                    .min(64.0 - y)
                    .min((64.0 - (x - y) - 10.0) * std::f32::consts::FRAC_1_SQRT_2)
                    .min((64.0 - (y - x) - 10.0) * std::f32::consts::FRAC_1_SQRT_2);
                let white = if edge <= 1.0 { 255 } else { 246 };
                [white, white, white, alpha(coverage(edge))]
            })),
            vignette_radial: images.add(rgba_image(256, 256, |x, y| {
                let radius = Vec2::new(x / 128.0 - 1.0, y / 128.0 - 1.0).length();
                let t = ((radius - 0.2) / (std::f32::consts::SQRT_2 - 0.2)).max(0.0);
                let opacity = (3.0 * t * t).exp_m1() / 3.0_f32.exp_m1();
                [255, 255, 255, alpha(opacity)]
            })),
            damage_arc: images.add(rgba_image(128, 64, |x, y| {
                let offset = Vec2::new(x - 64.0, 62.0 - y);
                let angle = offset.x.atan2(offset.y);
                let tip = (1.0 - (angle / 1.18).powi(2)).max(0.0).powi(2);
                let thickness = ((offset.length() - 52.0) / 4.5).powi(2);
                [255, 255, 255, alpha((-thickness).exp() * tip)]
            })),
            threat_chevron: images.add(rgba_image(32, 32, |x, y| {
                let side = (x - 16.0).abs();
                let slope = (y - side - 7.0) * std::f32::consts::FRAC_1_SQRT_2;
                let edge = slope.min(5.0 - slope).min(13.0 - side);
                [255, 255, 255, alpha(coverage(edge))]
            })),
            keycap_frame: images.add(rgba_image(32, 32, |x, y| {
                let x = x.min(32.0 - x);
                let y = y.min(32.0 - y);
                let edge = x
                    .min(y)
                    .min((x + y - 3.0) * std::f32::consts::FRAC_1_SQRT_2);
                [255, 255, 255, alpha(coverage(edge) - coverage(edge - 1.5))]
            })),
        }
    }
}

fn coverage(edge: f32) -> f32 {
    (edge + 0.5).clamp(0.0, 1.0)
}

fn alpha(opacity: f32) -> u8 {
    (opacity.clamp(0.0, 1.0) * 255.0).round() as u8
}

fn rgba_image(width: u32, height: u32, pixel: impl Fn(f32, f32) -> [u8; 4]) -> Image {
    let mut data = Vec::with_capacity((width * height * 4) as usize);
    for y in 0..height {
        for x in 0..width {
            data.extend_from_slice(&pixel(x as f32 + 0.5, y as f32 + 0.5));
        }
    }
    let mut image = Image::new(
        Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        data,
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::default(),
    );
    image.sampler = ImageSampler::linear();
    image
}
