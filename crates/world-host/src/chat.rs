//! Own bounded local chat requests; no retail protocol or external service.
use std::collections::VecDeque;
pub const MAX_TEXT: usize = 160;
pub const MAX_MESSAGES: usize = 32;
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub author: String,
    pub text: String,
}
#[derive(Clone, Default, Debug)]
pub struct Log {
    pub next_sequence: u64,
    pub messages: VecDeque<Message>,
}
#[derive(Debug, PartialEq, Eq)]
pub struct Request {
    pub sequence: u64,
    pub text: String,
}
impl Request {
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        validate(&self.text)?;
        let mut bytes = Vec::with_capacity(20 + self.text.len());
        bytes.extend_from_slice(b"FFXICHAT");
        bytes.extend_from_slice(&[1, 0]);
        bytes.extend_from_slice(&(self.text.len() as u16).to_le_bytes());
        bytes.extend_from_slice(&self.sequence.to_le_bytes());
        bytes.extend_from_slice(self.text.as_bytes());
        Ok(bytes)
    }
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if !(21..=20 + MAX_TEXT).contains(&bytes.len())
            || &bytes[..8] != b"FFXICHAT"
            || bytes[8..10] != [1, 0]
            || u16::from_le_bytes(bytes[10..12].try_into().unwrap()) as usize != bytes.len() - 20
        {
            return Err("Invalid chat packet.".into());
        }
        let text = std::str::from_utf8(&bytes[20..])
            .map_err(|_| "Invalid chat UTF-8.")?
            .to_owned();
        validate(&text)?;
        Ok(Self {
            sequence: u64::from_le_bytes(bytes[12..20].try_into().unwrap()),
            text,
        })
    }
}
fn validate(text: &str) -> Result<(), String> {
    if text.is_empty()
        || text.len() > MAX_TEXT
        || text.trim() != text
        || text.chars().any(char::is_control)
    {
        return Err(
            "Chat needs 1 to 160 UTF-8 bytes without control characters or edge spaces.".into(),
        );
    }
    Ok(())
}
impl Log {
    pub(crate) fn receive(&mut self, bytes: &[u8], author: &str) -> Result<(), String> {
        let request = Request::decode(bytes)?;
        if request.sequence != self.next_sequence {
            return Err("Unexpected chat sequence.".into());
        }
        let next = self
            .next_sequence
            .checked_add(1)
            .ok_or("Chat sequence exhausted.")?;
        if self.messages.len() == MAX_MESSAGES {
            self.messages.pop_front();
        }
        self.messages.push_back(Message {
            author: author.to_owned(),
            text: request.text,
        });
        self.next_sequence = next;
        Ok(())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bounded_utf8_protocol_replay_and_retention() {
        let mut log = Log::default();
        let bytes = Request {
            sequence: 0,
            text: "Hello, 世界!".into(),
        }
        .encode()
        .unwrap();
        assert_eq!(Request::decode(&bytes).unwrap().text, "Hello, 世界!");
        log.receive(&bytes, "Explorer").unwrap();
        assert!(log.receive(&bytes, "Spoof").is_err());
        for text in ["", " ", " edge", "edge ", "a\nb", "a\0b"] {
            assert!(Request {
                sequence: 1,
                text: text.into()
            }
            .encode()
            .is_err());
        }
        for offset in [0, 8, 9, 10, 20] {
            let mut bad = bytes.clone();
            bad[offset] = 255;
            assert!(log.receive(&bad, "Spoof").is_err());
        }
        assert!(Request {
            sequence: 1,
            text: "é".repeat(81)
        }
        .encode()
        .is_err());
        assert_eq!(log.next_sequence, 1);
        assert_eq!(log.messages[0].author, "Explorer");
        for sequence in 1..40 {
            log.receive(
                &Request {
                    sequence,
                    text: sequence.to_string(),
                }
                .encode()
                .unwrap(),
                "Explorer",
            )
            .unwrap();
        }
        assert_eq!(log.messages.len(), MAX_MESSAGES);
        assert_eq!(log.messages.front().unwrap().text, "8");
        assert_eq!(log.messages.back().unwrap().text, "39");
    }
}
