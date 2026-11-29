//! Proof that an installed image decodes, uploads and reaches the GPU preview.
use renderer::{texture::TextureRenderer, Headless};

#[test]
fn installed_texture_renders_with_alpha() {
    let Some(root) = std::env::var_os("FFXI_DATA_DIR") else {
        return;
    };
    let bytes = std::fs::read(std::path::Path::new(&root).join("ROM/0/126.DAT")).unwrap();
    let images = formats::texture::textures(&bytes).unwrap();
    let image = &images[4]; // observed grass image, with a substantial alpha mask
    assert_eq!(&image.name, b"model   kusa_02c");
    let rgba = image.decode_rgba();
    assert!(rgba.as_chunks::<4>().0.iter().any(|p| p[3] == 0));
    assert!(rgba.as_chunks::<4>().0.iter().any(|p| p[3] > 0));
    let Some(gpu) = Headless::new() else {
        return;
    };
    let mut renderer = TextureRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8UnormSrgb);
    renderer
        .upload(&gpu.device, &gpu.queue, image.width, image.height, &rgba)
        .unwrap();
    let frame = renderer.render_offscreen(&gpu.device, &gpu.queue, 512, 512);
    assert!(frame.non_background_count() > 100_000);
    frame
        .write_png(std::path::Path::new("/tmp/ffxi-texture-viewer.png"))
        .unwrap();
}
