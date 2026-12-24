use core::fmt;

pub const SEP: char = ':';
pub const NEWLINE: &str = "\r\n";
pub const LEN_SIZE: usize = 10;
pub const VERSION: &str = "Version";
pub const START_FRAGMENT: &str = "StartFragment";
pub const END_FRAGMENT: &str = "EndFragment";
pub const START_HTML: &str = "StartHTML";
pub const END_HTML: &str = "EndHTML";
pub const BODY_HEADER: &str = "<html>\r\n<body>\r\n<!--StartFragment-->";
pub const BODY_FOOTER: &str = "<!--EndFragment-->\r\n</body>\r\n</html>";

pub struct LengthBuffer {
    inner: [u8; LEN_SIZE],
    cursor: u8,
}

impl LengthBuffer {
    #[inline(always)]
    pub const fn new() -> Self {
        Self {
            inner: [b'0'; LEN_SIZE],
            cursor: 0
        }
    }

    pub const fn clear(&mut self) {
        self.cursor = 0;
    }
    #[inline(always)]
    pub const fn len(&self) -> usize {
        self.cursor as _
    }

    #[inline(always)]
    pub const fn as_ptr(&self) -> *const u8 {
        self.inner.as_ptr()
    }

    #[inline(always)]
    pub fn as_slice(&self) -> &[u8] {
        &self.inner[..self.len()]
    }

    #[inline(always)]
    pub fn take(&mut self) -> LengthBufferGuard<'_> {
        LengthBufferGuard(self)
    }
}

impl AsRef<str> for LengthBuffer {
    #[inline(always)]
    fn as_ref(&self) -> &str {
        unsafe {
            core::str::from_utf8_unchecked(self.as_slice())
        }
    }
}

impl fmt::Display for LengthBuffer {
    #[inline(always)]
    fn fmt(&self, fmt: &mut fmt::Formatter) -> fmt::Result {
        fmt.write_str(self.as_ref())
    }
}

impl fmt::Write for LengthBuffer {
    #[inline(always)]
    fn write_str(&mut self, input: &str) -> fmt::Result {
        let remaining = self.inner.len().saturating_sub(self.len());
        debug_assert!(input.len() <= remaining, "writing more than 10 characters");

        let next_cursor = self.cursor + input.len() as u8;
        self.inner[self.cursor as usize..next_cursor as usize].copy_from_slice(&input.as_bytes());
        self.cursor = next_cursor;

        Ok(())
    }
}

pub(crate) struct LengthBufferGuard<'a>(&'a mut LengthBuffer);

impl core::ops::Deref for LengthBufferGuard<'_> {
    type Target = LengthBuffer;
    #[inline(always)]
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Drop for LengthBufferGuard<'_> {
    #[inline(always)]
    fn drop(&mut self) {
        self.0.clear()
    }
}

//Samples
//DATA=Version:0.9
//StartHTML:0000000187
//EndHTML:0000001902
//StartFragment:0000000223
//EndFragment:0000001866
//<html>
//<body>
//<!--StartFragment-->
//<table style="color: rgb(255, 255, 255); font-style: normal; font-variant-ligatures: normal; font-variant-caps: normal; font-weight: 400; letter-spacing: normal; orphans: 2; text-align: start; text-transform: none; widows: 2; word-spacing: 0px; -webkit-text-stroke-width: 0px; text-decoration-thickness: initial; text-decoration-style: initial; text-decoration-color: initial;"><tbody></tbody></table>
//<!--EndFragment-->
//</body>
//</html>

//Version:0.9\r\nStartHTML:0000000105\r\nEndHTML:0000000187\r\nStartFragment:0000000141\r\nEndFragment:0000000151\r\n<html>\r\n<body>\r\n<!--StartFragment--><tr>1</tr><!--EndFragment-->\r\n</body>\r\n</html>

#[cfg(test)]
mod tests {
    use core::fmt::Write;
    use super::LengthBuffer;

    #[test]
    fn should_correctly_write_html_length_buffer() {
        let mut buffer = LengthBuffer::new();
        let _ = write!(&mut buffer, "{:0>10}", 1000);
        assert_eq!(buffer.take().as_ref(), "0000001000");
        let _ = write!(&mut buffer, "{:0>10}", 114);
        assert_eq!(buffer.take().as_ref(), "0000000114");
    }
}
