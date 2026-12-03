use serde_json::Value;

#[derive(Debug, Default)]
pub struct ReportCallText {
    open: Option<usize>,
    streamed: bool,
}

impl ReportCallText {
    pub fn delta(&mut self, index: usize, text: &str) -> String {
        self.streamed = true;
        if self.open == Some(index) {
            return text.into();
        }
        let before = self.end();
        self.open = Some(index);
        format!("{before}\n\n```scterra-report\n{text}")
    }

    pub fn whole(&self, input: &Value) -> String {
        if self.streamed || !(input.is_object() || input.is_array()) {
            return String::new();
        }
        format!("\n\n```scterra-report\n{input}\n```")
    }

    pub fn end(&mut self) -> &'static str {
        if self.open.take().is_some() {
            "\n```"
        } else {
            ""
        }
    }
}
