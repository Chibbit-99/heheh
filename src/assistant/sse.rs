// Buffers bytes up to a line boundary so UTF-8 sequences and CRLF can cross network chunks.
const MAX_EVENT_BYTES: usize = 8 * 1024 * 1024;

#[derive(Default)]
pub struct Decoder {
    line: Vec<u8>,
    data: Vec<String>,
    data_bytes: usize,
    skip_lf: bool,
    saw_first_line: bool,
}

impl Decoder {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, bytes: &[u8]) -> Result<Vec<String>, EventTooLarge> {
        let mut events = Vec::new();
        for &byte in bytes {
            if self.skip_lf {
                self.skip_lf = false;
                if byte == b'\n' {
                    continue;
                }
            }

            if matches!(byte, b'\r' | b'\n') {
                self.skip_lf = byte == b'\r';
                self.end_line(&mut events)?;
            } else {
                if self.line.len() == MAX_EVENT_BYTES {
                    return Err(EventTooLarge);
                }
                self.line.push(byte);
            }
        }
        Ok(events)
    }

    pub fn finish(mut self) -> Result<Vec<String>, EventTooLarge> {
        let mut events = Vec::new();
        if !self.line.is_empty() {
            self.end_line(&mut events)?;
        }
        self.flush(&mut events);
        Ok(events)
    }

    fn end_line(&mut self, events: &mut Vec<String>) -> Result<(), EventTooLarge> {
        let line = if !self.saw_first_line {
            self.saw_first_line = true;
            self.line
                .strip_prefix(b"\xef\xbb\xbf")
                .unwrap_or(&self.line)
        } else {
            &self.line
        };

        if line.is_empty() {
            self.flush(events);
        } else if let Some(value) = line.strip_prefix(b"data:") {
            let value = value.strip_prefix(b" ").unwrap_or(value);
            self.data_bytes += value.len() + 1;
            if self.data_bytes > MAX_EVENT_BYTES {
                return Err(EventTooLarge);
            }
            self.data.push(String::from_utf8_lossy(value).into_owned());
        }
        self.line.clear();
        Ok(())
    }

    fn flush(&mut self, events: &mut Vec<String>) {
        if !self.data.is_empty() {
            events.push(self.data.join("\n"));
        }
        self.data.clear();
        self.data_bytes = 0;
    }
}

#[derive(Clone, Copy, Debug)]
pub struct EventTooLarge;
