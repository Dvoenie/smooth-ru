pub type Wide = fn(u32, &[u8]) -> Option<String>;

const ISO_2: &str = "\u{80}\u{81}\u{82}\u{83}\u{84}\u{85}\u{86}\u{87}\u{88}\u{89}\u{8A}\u{8B}\u{8C}\u{8D}\u{8E}\u{8F}\u{90}\u{91}\u{92}\u{93}\u{94}\u{95}\u{96}\u{97}\u{98}\u{99}\u{9A}\u{9B}\u{9C}\u{9D}\u{9E}\u{9F}\u{A0}Ą˘Ł¤ĽŚ§¨ŠŞŤŹ\u{AD}ŽŻ°ą˛ł´ľśˇ¸šşťź˝žżŔÁÂĂÄĹĆÇČÉĘËĚÍÎĎĐŃŇÓÔŐÖ×ŘŮÚŰÜÝŢßŕáâăäĺćçčéęëěíîďđńňóôőö÷řůúűüýţ˙";
const ISO_15: &str = "\u{80}\u{81}\u{82}\u{83}\u{84}\u{85}\u{86}\u{87}\u{88}\u{89}\u{8A}\u{8B}\u{8C}\u{8D}\u{8E}\u{8F}\u{90}\u{91}\u{92}\u{93}\u{94}\u{95}\u{96}\u{97}\u{98}\u{99}\u{9A}\u{9B}\u{9C}\u{9D}\u{9E}\u{9F}\u{A0}¡¢£€¥Š§š©ª«¬\u{AD}®¯°±²³Žµ¶·ž¹º»ŒœŸ¿ÀÁÂÃÄÅÆÇÈÉÊËÌÍÎÏÐÑÒÓÔÕÖ×ØÙÚÛÜÝÞßàáâãäåæçèéêëìíîïðñòóôõö÷øùúûüýþÿ";
const WIN_1250: &str = "€\u{FFFD}‚\u{FFFD}„…†‡\u{FFFD}‰Š‹ŚŤŽŹ\u{FFFD}‘’“”•–—\u{FFFD}™š›śťžź\u{A0}ˇ˘Ł¤Ą¦§¨©Ş«¬\u{AD}®Ż°±˛ł´µ¶·¸ąş»Ľ˝ľżŔÁÂĂÄĹĆÇČÉĘËĚÍÎĎĐŃŇÓÔŐÖ×ŘŮÚŰÜÝŢßŕáâăäĺćçčéęëěíîďđńňóôőö÷řůúűüýţ˙";
const WIN_1251: &str = "ЂЃ‚ѓ„…†‡€‰Љ‹ЊЌЋЏђ‘’“”•–—\u{FFFD}™љ›њќћџ\u{A0}ЎўЈ¤Ґ¦§Ё©Є«¬\u{AD}®Ї°±Ііґµ¶·ё№є»јЅѕїАБВГДЕЖЗИЙКЛМНОПРСТУФХЦЧШЩЪЫЬЭЮЯабвгдежзийклмнопрстуфхцчшщъыьэюя";
const WIN_1252: &str = "€\u{FFFD}‚ƒ„…†‡ˆ‰Š‹Œ\u{FFFD}Ž\u{FFFD}\u{FFFD}‘’“”•–—˜™š›œ\u{FFFD}žŸ\u{A0}¡¢£¤¥¦§¨©ª«¬\u{AD}®¯°±²³´µ¶·¸¹º»¼½¾¿ÀÁÂÃÄÅÆÇÈÉÊËÌÍÎÏÐÑÒÓÔÕÖ×ØÙÚÛÜÝÞßàáâãäåæçèéêëìíîïðñòóôõö÷øùúûüýþÿ";
const WIN_1254: &str =
    "€\u{FFFD}‚ƒ„…†‡ˆ‰Š‹Œ\u{FFFD}\u{FFFD}\u{FFFD}\u{FFFD}‘’“”•–—˜™š›œ\u{FFFD}\u{FFFD}Ÿ\u{A0}¡¢£¤¥¦§¨©ª«¬\u{AD}®¯°±²³´µ¶·¸¹º»¼½¾¿ÀÁÂÃÄÅÆÇÈÉÊËÌÍÎÏĞÑÒÓÔÕÖ×ØÙÚÛÜİŞßàáâãäåæçèéêëìíîïğñòóôõö÷øùúûüışÿ";
const KOI8_R: &str = "─│┌┐└┘├┤┬┴┼▀▄█▌▐░▒▓⌠■∙√≈≤≥\u{A0}⌡°²·÷═║╒ё╓╔╕╖╗╘╙╚╛╜╝╞╟╠╡Ё╢╣╤╥╦╧╨╩╪╫╬©юабцдефгхийклмнопярстужвьызшэщчъЮАБЦДЕФГХИЙКЛМНОПЯРСТУЖВЬЫЗШЭЩЧЪ";

enum Set {
    Utf8,
    Table(&'static str),
    Windows(u32),
}
fn set(name: &str) -> Set {
    let name: String = name.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_lowercase()).collect();
    match name.as_str() {
        "iso88591" | "latin1" | "windows1252" | "cp1252" => Set::Table(WIN_1252),
        "iso88592" | "latin2" => Set::Table(ISO_2),
        "iso885915" | "latin9" => Set::Table(ISO_15),
        "iso88599" | "latin5" | "windows1254" | "cp1254" => Set::Table(WIN_1254),
        "windows1250" | "cp1250" => Set::Table(WIN_1250),
        "windows1251" | "cp1251" => Set::Table(WIN_1251),
        "koi8r" => Set::Table(KOI8_R),
        "koi8u" => Set::Windows(21866),
        "gb2312" | "gbk" | "gb18030" => Set::Windows(54936),
        "big5" => Set::Windows(950),
        "shiftjis" | "sjis" | "windows31j" => Set::Windows(932),
        "iso2022jp" => Set::Windows(50220),
        "eucjp" => Set::Windows(20932),
        "euckr" | "ksc56011987" => Set::Windows(949),
        "iso88595" => Set::Windows(28595),
        "iso88596" => Set::Windows(28596),
        "iso88597" => Set::Windows(28597),
        "iso88598" | "iso88598i" => Set::Windows(28598),
        "tis620" | "windows874" => Set::Windows(874),
        "windows1253" => Set::Windows(1253),
        "windows1255" => Set::Windows(1255),
        "windows1256" => Set::Windows(1256),
        "windows1257" => Set::Windows(1257),
        "windows1258" => Set::Windows(1258),
        _ => Set::Utf8,
    }
}
fn by_table(table: &str, b: &[u8]) -> String {
    let high: Vec<char> = table.chars().collect();
    b.iter().map(|b| if b.is_ascii() { *b as char } else { high.get(*b as usize - 128).copied().unwrap_or(char::REPLACEMENT_CHARACTER) }).collect()
}

pub fn decode(name: &str, b: &[u8], wide: Wide) -> String {
    match set(name) {
        Set::Table(t) => by_table(t, b),
        Set::Windows(page) => wide(page, b).unwrap_or_else(|| String::from_utf8_lossy(b).into_owned()),
        Set::Utf8 => match std::str::from_utf8(b) {
            Ok(s) => s.into(),
            Err(e) if name.is_empty() && e.error_len().is_some() => by_table(WIN_1252, b),
            Err(_) => String::from_utf8_lossy(b).into_owned(),
        },
    }
}
