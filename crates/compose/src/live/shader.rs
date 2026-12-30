use windows::core::*;
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::Graphics::Direct3D::Fxc::*;

pub const FLOW: &str = "#define FLOW\n";

pub fn text(source: &str) -> String {
    let flows = if source.contains("void flow(") { FLOW } else { "" };
    format!("{flows}{}\n#line 1\n{source}\n{}", include_str!("common.hlsl"), include_str!("main.hlsl"))
}
pub fn compile(all: &str, entry: PCSTR, target: PCSTR) -> Result<Vec<u8>> {
    unsafe {
        let (mut code, mut said) = (None, None);
        let made = D3DCompile(all.as_ptr() as _, all.len(), None, None, None, entry, target, D3DCOMPILE_OPTIMIZATION_LEVEL3, 0, &mut code, Some(&mut said));
        if let (Err(e), Some(s)) = (&made, &said) {
            let text = std::slice::from_raw_parts(s.GetBufferPointer() as *const u8, s.GetBufferSize());
            return Err(Error::new(e.code(), String::from_utf8_lossy(text).trim_end_matches('\0')));
        }
        made?;
        let code = code.ok_or(E_FAIL)?;
        Ok(std::slice::from_raw_parts(code.GetBufferPointer() as *const u8, code.GetBufferSize()).to_vec())
    }
}
