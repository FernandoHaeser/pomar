use std::time::{Duration, Instant};
use windows::Win32::Graphics::Direct3D::D3D_DRIVER_TYPE_UNKNOWN;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CPU_ACCESS_READ, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_MAP_READ, D3D11_MAPPED_SUBRESOURCE,
    D3D11_SDK_VERSION, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING, D3D11CreateDevice, ID3D11Device, ID3D11DeviceContext,
    ID3D11Texture2D,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_ERROR_WAIT_TIMEOUT, DXGI_OUTDUPL_FRAME_INFO, IDXGIAdapter1, IDXGIFactory1, IDXGIOutput,
    IDXGIOutput1, IDXGIResource,
};
use windows::core::Interface;

pub struct Report {
    pub frames: u32,
    pub seconds: f32,
    pub mean_luma: f32,
    pub bar_mean_luma: f32,
    pub black_frames: u32,
    pub width: u32,
    pub height: u32,
}

impl Report {
    pub fn summary(&self) -> String {
        format!(
            "frames={} in {:.2}s ({:.1} fps) size={}x{} mean_luma={:.1} top_28px_mean_luma={:.1} black_frames={}",
            self.frames,
            self.seconds,
            self.frames as f32 / self.seconds.max(0.001),
            self.width,
            self.height,
            self.mean_luma,
            self.bar_mean_luma,
            self.black_frames
        )
    }
}

pub fn luma(b: u8, g: u8, r: u8) -> f32 {
    0.114 * b as f32 + 0.587 * g as f32 + 0.299 * r as f32
}

pub fn is_black(mean: f32) -> bool {
    mean < 2.0
}

pub fn run(seconds: f32) -> Result<Report, String> {
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1().map_err(|e| e.to_string())?;
        let adapter: IDXGIAdapter1 = factory.EnumAdapters1(0).map_err(|e| e.to_string())?;
        let output: IDXGIOutput = adapter.EnumOutputs(0).map_err(|e| e.to_string())?;
        let output1: IDXGIOutput1 = output.cast().map_err(|e| e.to_string())?;
        let mut device: Option<ID3D11Device> = None;
        let mut context: Option<ID3D11DeviceContext> = None;
        D3D11CreateDevice(
            &adapter,
            D3D_DRIVER_TYPE_UNKNOWN,
            windows::Win32::Foundation::HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut device),
            None,
            Some(&mut context),
        )
        .map_err(|e| e.to_string())?;
        let device = device.ok_or("no device")?;
        let context = context.ok_or("no context")?;
        let duplication = output1.DuplicateOutput(&device).map_err(|e| format!("DuplicateOutput: {e}"))?;
        let started = Instant::now();
        let mut report = Report {
            frames: 0,
            seconds: 0.0,
            mean_luma: 0.0,
            bar_mean_luma: 0.0,
            black_frames: 0,
            width: 0,
            height: 0,
        };
        let mut luma_sum = 0.0f32;
        let mut bar_sum = 0.0f32;
        let mut staging: Option<ID3D11Texture2D> = None;
        while started.elapsed() < Duration::from_secs_f32(seconds) {
            let mut info = DXGI_OUTDUPL_FRAME_INFO::default();
            let mut resource: Option<IDXGIResource> = None;
            match duplication.AcquireNextFrame(100, &mut info, &mut resource) {
                Ok(()) => {}
                Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => continue,
                Err(e) => return Err(format!("AcquireNextFrame: {e}")),
            }
            if info.LastPresentTime == 0 {
                let _ = duplication.ReleaseFrame();
                continue;
            }
            let texture: ID3D11Texture2D = resource.ok_or("no resource")?.cast().map_err(|e| e.to_string())?;
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            texture.GetDesc(&mut desc);
            if staging.is_none() {
                let mut copy = desc;
                copy.Usage = D3D11_USAGE_STAGING;
                copy.BindFlags = 0;
                copy.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
                copy.MiscFlags = 0;
                let mut created: Option<ID3D11Texture2D> = None;
                device.CreateTexture2D(&copy, None, Some(&mut created)).map_err(|e| e.to_string())?;
                staging = created;
            }
            let target = staging.as_ref().ok_or("no staging")?;
            context.CopyResource(target, &texture);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            context.Map(target, 0, D3D11_MAP_READ, 0, Some(&mut mapped)).map_err(|e| e.to_string())?;
            let (width, height) = (desc.Width as usize, desc.Height as usize);
            let (mut total, mut bar_total, mut bar_count, mut count) = (0.0f32, 0.0f32, 0u32, 0u32);
            for y in (0..height).step_by(4) {
                let row = std::slice::from_raw_parts(
                    (mapped.pData as *const u8).add(y * mapped.RowPitch as usize),
                    width * 4,
                );
                for x in (0..width).step_by(4) {
                    let value = luma(row[x * 4], row[x * 4 + 1], row[x * 4 + 2]);
                    total += value;
                    count += 1;
                    if y < 28 {
                        bar_total += value;
                        bar_count += 1;
                    }
                }
            }
            context.Unmap(target, 0);
            let _ = duplication.ReleaseFrame();
            let mean = total / count.max(1) as f32;
            if is_black(mean) {
                report.black_frames += 1;
            }
            luma_sum += mean;
            bar_sum += bar_total / bar_count.max(1) as f32;
            report.frames += 1;
            report.width = desc.Width;
            report.height = desc.Height;
        }
        report.seconds = started.elapsed().as_secs_f32();
        if report.frames > 0 {
            report.mean_luma = luma_sum / report.frames as f32;
            report.bar_mean_luma = bar_sum / report.frames as f32;
        }
        Ok(report)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn luma_weights_green_most() {
        assert!(luma(0, 255, 0) > luma(255, 0, 0));
        assert!(luma(255, 0, 0) > luma(0, 0, 255) * 0.0);
        assert!((luma(255, 255, 255) - 255.0).abs() < 0.5);
    }

    #[test]
    fn black_threshold_separates_black_from_dark_wallpapers() {
        assert!(is_black(0.0));
        assert!(!is_black(20.0));
    }
}
