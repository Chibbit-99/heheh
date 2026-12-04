//! Which tabs are playing sound, as Chromium's `audible` state the original reads, so unused tabs
//! that are playing something are never archived. CEF has no such event (its audio handler takes the
//! sound away from the speakers), so each frame of a web page reports whether one of its media
//! elements is playing out loud through a console message the browser keeps to itself.

use std::collections::BTreeSet;

/// The start of the message a frame sends; the browser hides these from the page's console.
pub const PREFIX: &str = "\u{1}scterra-audible:";

/// Runs in every frame of a web page once it has loaded. Media events don't bubble, so it listens
/// while they travel down to the element. A frame going away says it's quiet now.
pub const SCRIPT: &str = r#"(() => {
  if (window.__scAudible) return
  const token = Math.random().toString(36).slice(2)
  let last = false
  const say = (on) => {
    if (on === last) return
    last = on
    console.debug('\u0001scterra-audible:' + token + ':' + (on ? 1 : 0))
  }
  const check = () => say([...document.querySelectorAll('video, audio')].some((media) => !media.paused && !media.ended && !media.muted && media.volume > 0))
  window.__scAudible = check
  for (const name of ['play', 'playing', 'pause', 'ended', 'volumechange', 'emptied']) document.addEventListener(name, check, true)
  addEventListener('pagehide', () => say(false))
  setInterval(check, 5000)
  check()
})()"#;

/// A frame's report: its token and whether it is playing sound now.
pub fn parse(message: &str) -> Option<(&str, bool)> {
    let (token, on) = message.strip_prefix(PREFIX)?.split_once(':')?;
    let token_ok =
        !token.is_empty() && token.len() <= 16 && token.bytes().all(|b| b.is_ascii_alphanumeric());
    match on {
        "1" if token_ok => Some((token, true)),
        "0" if token_ok => Some((token, false)),
        _ => None,
    }
}

/// The frames of one tab now playing sound.
#[derive(Debug, Default)]
pub struct Frames(BTreeSet<String>);

/// No page has a reason to report more frames than this; anything past it is ignored.
const MAX_FRAMES: usize = 64;

impl Frames {
    /// Notes a frame's report and says whether the tab's state changed.
    pub fn report(&mut self, token: &str, on: bool) -> bool {
        let before = self.audible();
        if on {
            if self.0.len() < MAX_FRAMES {
                self.0.insert(token.to_owned());
            }
        } else {
            self.0.remove(token);
        }
        before != self.audible()
    }

    /// The tab left its page, so nothing on it plays any more.
    pub fn clear(&mut self) {
        self.0.clear();
    }

    pub fn audible(&self) -> bool {
        !self.0.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_are_read_strictly() {
        assert_eq!(parse("\u{1}scterra-audible:k3x9:1"), Some(("k3x9", true)));
        assert_eq!(parse("\u{1}scterra-audible:k3x9:0"), Some(("k3x9", false)));
        assert_eq!(parse("scterra-audible:k3x9:1"), None);
        assert_eq!(parse("\u{1}scterra-audible::1"), None);
        assert_eq!(parse("\u{1}scterra-audible:a b:1"), None);
        assert_eq!(parse("\u{1}scterra-audible:k3x9:2"), None);
        assert_eq!(parse("\u{1}scterra-audible:k3x9"), None);
        assert!(SCRIPT.contains("'\\u0001scterra-audible:'"));
    }

    #[test]
    fn a_tab_is_audible_while_any_frame_plays() {
        let mut frames = Frames::default();
        assert!(!frames.audible());
        assert!(frames.report("top", true));
        assert!(!frames.report("embed", true));
        assert!(!frames.report("top", false));
        assert!(frames.audible());
        assert!(frames.report("embed", false));
        assert!(!frames.audible());
        assert!(!frames.report("gone", false));
        frames.report("top", true);
        frames.clear();
        assert!(!frames.audible());
    }
}
