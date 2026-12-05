// Helper du mixin `gpu-door` (menu_blur.mixins.toml) : compilé dans la copie de `MenuBlur::apply`,
// jamais dans la crate du client. Une seule fonction, sans attribut ni `use` (règles des helpers).
fn door(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    encoder: &mut wgpu::CommandEncoder,
    frame: &wgpu::Texture,
    target: &wgpu::TextureView,
    size: [u32; 2],
    radius: f32,
) -> ::core::ops::ControlFlow<()> {
    yuyu_horizon_mod::gpu_door::at_blur(device, queue, encoder, frame, target, size, radius)
}
