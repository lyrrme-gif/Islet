// thumbs.rs: SMALL STILL PICTURES for the Wallpaper tab. Windows makes them (the same ones File Explorer shows) and keeps them in its own cache, so the page never has to open a whole video or a huge picture just to draw a little tile.

// base64 turns the PNG bytes into text ("Engine" gives the .encode function).
use base64::Engine as _;
// A text in the form Windows wants (PCWSTR points at it).
use windows::core::{HSTRING, PCWSTR};
// A width and a height.
use windows::Win32::Foundation::SIZE;
// The drawing functions that read the dots out of a Windows picture.
use windows::Win32::Graphics::Gdi::{CreateCompatibleDC, DeleteDC, DeleteObject, GetDIBits, GetObjectW, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, HBITMAP};
// COM must be switched on before the shell can be asked.
use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED};
// The shell's "give me a picture of this file" object.
use windows::Win32::UI::Shell::{IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_THUMBNAILONLY};

// The box the thumbnail must fit in (about twice a tile, so it stays sharp on a 125 percent screen).
const BOX: SIZE = SIZE { cx: 384, cy: 216 };

// Copy the dots of a Windows picture into a PNG.
unsafe fn to_png(bitmap: HBITMAP) -> Option<Vec<u8>> {
    // Ask how big the picture is.
    let mut info = BITMAP::default();
    if GetObjectW(bitmap.into(), std::mem::size_of::<BITMAP>() as i32, Some(&mut info as *mut _ as *mut _)) == 0 {
        return None;
    }
    let (width, height) = (info.bmWidth, info.bmHeight.abs());
    // Say how we want the dots: 32 bits each, top row first (the minus sign).
    let mut wanted = BITMAPINFO::default();
    wanted.bmiHeader = BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: width, biHeight: -height, biPlanes: 1, biBitCount: 32, ..Default::default() };
    // Room for all dots.
    let mut dots = vec![0u8; (width * height * 4) as usize];
    // A drawing surface is needed to read them; it is thrown away right after.
    let surface = CreateCompatibleDC(None);
    let rows = GetDIBits(surface, bitmap, 0, height as u32, Some(dots.as_mut_ptr() as *mut _), &mut wanted, DIB_RGB_COLORS);
    let _ = DeleteDC(surface);
    if rows == 0 {
        return None;
    }
    // Windows gives blue, green, red: swap to red, green, blue, and make every dot solid.
    for dot in dots.chunks_exact_mut(4) {
        dot.swap(0, 2);
        dot[3] = 255;
    }
    // Pack as PNG.
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, width as u32, height as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder.write_header().ok()?.write_image_data(&dots).ok()?;
    }
    Some(out)
}

// The thumbnail of one file as an address the page can show ("data:image/png;base64,..."), or nothing when Windows has none.
fn thumbnail(path: &str) -> Option<String> {
    unsafe {
        // Switch COM on for this thread (and remember whether we must switch it off again).
        let started = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        // A block, so the shell object is released before COM is switched off.
        let png = (|| {
            let name = HSTRING::from(path);
            let item: IShellItemImageFactory = SHCreateItemFromParsingName(PCWSTR(name.as_ptr()), None).ok()?;
            // THUMBNAILONLY: a real picture of the content or nothing, never a plain file icon.
            let bitmap = item.GetImage(BOX, SIIGBF_THUMBNAILONLY).ok()?;
            let png = to_png(bitmap);
            // The Windows picture is ours to delete.
            let _ = DeleteObject(bitmap.into());
            png
        })();
        if started {
            CoUninitialize();
        }
        png.map(|bytes| format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes)))
    }
}

// The page asks for one thumbnail. It is made on a side thread, so the island never waits for the disk.
#[tauri::command]
pub async fn wallpaper_thumb(path: String) -> Option<String> {
    tauri::async_runtime::spawn_blocking(move || thumbnail(&path)).await.ok().flatten()
}

// A check by hand on real files: set THUMB_DIR to a folder, then "cargo test thumbs -- --nocapture".
#[cfg(test)]
mod tests {
    #[test]
    fn thumbs_of_a_folder() {
        // No folder given: nothing to check.
        let Ok(dir) = std::env::var("THUMB_DIR") else { return };
        // Every file: how long it took and how much text came back.
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let start = std::time::Instant::now();
            let size = super::thumbnail(&entry.path().to_string_lossy()).map(|text| text.len());
            println!("{:?}  {:?}  {:?}", entry.file_name(), size, start.elapsed());
        }
    }
}
