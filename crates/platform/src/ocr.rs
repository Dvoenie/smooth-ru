use windows::core::*;
use windows::Graphics::Imaging::{BitmapAlphaMode, BitmapDecoder, BitmapPixelFormat};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::IRandomAccessStream;
use windows::Win32::Foundation::E_OUTOFMEMORY;
use windows::Win32::System::WinRT::{CreateRandomAccessStreamOverStream, BSOS_DEFAULT};
use windows::Win32::UI::Shell::SHCreateMemStream;

fn engine() -> Result<OcrEngine> {
    OcrEngine::TryCreateFromUserProfileLanguages().or_else(|e| {
        let installed = OcrEngine::AvailableRecognizerLanguages()?;
        installed.into_iter().find_map(|l| OcrEngine::TryCreateFromLanguage(&l).ok()).ok_or(e)
    })
}
pub fn ready() -> bool {
    engine().is_ok()
}
pub fn read(path: &str) -> Result<Vec<String>> {
    let bytes = crate::vault::read(path)?;
    let stream: IRandomAccessStream = unsafe {
        let s = SHCreateMemStream(Some(&bytes)).ok_or(Error::from(E_OUTOFMEMORY))?;
        CreateRandomAccessStreamOverStream(&s, BSOS_DEFAULT)?
    };
    let picture = BitmapDecoder::CreateAsync(&stream)?.join()?.GetSoftwareBitmapConvertedAsync(BitmapPixelFormat::Bgra8, BitmapAlphaMode::Premultiplied)?.join()?;
    let found = engine()?.RecognizeAsync(&picture)?.join()?;
    Ok(found.Lines()?.into_iter().filter_map(|l| l.Text().ok()).map(|t| t.to_string()).collect())
}
