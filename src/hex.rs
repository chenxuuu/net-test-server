use std::fmt::Write;

/// 字节数组转小写十六进制字符串
pub fn encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        write!(&mut out, "{byte:02x}").expect("写入 String 不会失败");
    }
    out
}

/// 十六进制字符串转字节数组，允许任意空白字符分隔
///
/// 长度为奇数或包含非十六进制字符时返回 `None`，不会 panic。
pub fn decode(input: &str) -> Option<Vec<u8>> {
    let digits: Vec<u8> = input
        .bytes()
        .filter(|byte| !byte.is_ascii_whitespace())
        .collect();
    if digits.len() % 2 != 0 {
        return None;
    }

    digits
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| {
            let high = (pair[0] as char).to_digit(16)?;
            let low = (pair[1] as char).to_digit(16)?;
            Some(((high << 4) | low) as u8)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip() {
        assert_eq!(encode(b"Hello"), "48656c6c6f");
        assert_eq!(decode("48656c6c6f").unwrap(), b"Hello");
    }

    #[test]
    fn accepts_uppercase_and_whitespace() {
        assert_eq!(decode("48 65 6C 6C 6F").unwrap(), b"Hello");
    }

    #[test]
    fn rejects_invalid_input() {
        assert!(decode("123").is_none());
        assert!(decode("zz").is_none());
        assert!(decode("你好").is_none());
    }

    #[test]
    fn empty_input() {
        assert!(decode("").unwrap().is_empty());
    }
}
