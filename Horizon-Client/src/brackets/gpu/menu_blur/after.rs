// Helper du mixin `gpu-after` (menu_blur.mixins.toml) : compilé dans la copie de `MenuBlur::apply`,
// jamais dans la crate du client. Une seule fonction, sans attribut ni `use` (règles des helpers).
fn after(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    encoder: &mut wgpu::CommandEncoder,
    frame: &wgpu::Texture,
    target: &wgpu::TextureView,
    size: [u32; 2],
) {
    yuyu_horizon_mod::gpu_door::after_blur(device, queue, encoder, frame, target, size)
}
