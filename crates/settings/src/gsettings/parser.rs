//! Recursive-descent parser for the GVariant text subset used by `gsettings`.

use std::collections::BTreeMap;

use anyhow::{Result, anyhow, bail};

pub(super) struct Parser<'a> {
    input: &'a str,
    pos: usize,
}

impl<'a> Parser<'a> {
    pub(super) fn new(input: &'a str) -> Self {
        Self { input, pos: 0 }
    }

    fn rest(&self) -> &'a str {
        &self.input[self.pos..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += ch.len_utf8();
        Some(ch)
    }

    fn skip_ws(&mut self) {
        while let Some(ch) = self.peek() {
            if ch.is_whitespace() {
                self.bump();
            } else {
                break;
            }
        }
    }

    fn skip_type_annotation(&mut self) {
        self.skip_ws();
        if self.peek() == Some('@') {
            self.bump();
            while let Some(ch) = self.peek() {
                if ch.is_whitespace() {
                    break;
                }
                self.bump();
            }
            self.skip_ws();
        }
    }

    fn expect_char(&mut self, expected: char) -> Result<()> {
        self.skip_ws();
        match self.bump() {
            Some(ch) if ch == expected => Ok(()),
            other => bail!("expected {expected:?}, got {other:?}"),
        }
    }

    pub(super) fn expect_eof(&mut self) -> Result<()> {
        self.skip_ws();
        if self.pos == self.input.len() {
            Ok(())
        } else {
            bail!("unexpected trailing input: {:?}", self.rest())
        }
    }

    pub(super) fn parse_string(&mut self) -> Result<String> {
        self.skip_ws();
        let quote = match self.bump() {
            Some(q @ ('\'' | '"')) => q,
            other => bail!("expected quote for GVariant string, got {other:?}"),
        };
        let mut out = String::new();
        while let Some(ch) = self.bump() {
            if ch == quote {
                return Ok(out);
            }
            if ch == '\\' {
                let esc = self
                    .bump()
                    .ok_or_else(|| anyhow!("unterminated escape sequence"))?;
                match esc {
                    '\\' => out.push('\\'),
                    '\'' => out.push('\''),
                    '"' => out.push('"'),
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    'u' => out.push(self.parse_hex_unicode(4)?),
                    'U' => out.push(self.parse_hex_unicode(8)?),
                    other => out.push(other),
                }
            } else {
                out.push(ch);
            }
        }
        bail!("unterminated GVariant string")
    }

    pub(super) fn parse_strv(&mut self) -> Result<Vec<String>> {
        self.skip_type_annotation();
        self.expect_char('[')?;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(']') {
            self.bump();
            return Ok(items);
        }
        loop {
            items.push(self.parse_string()?);
            if self.consume_sep_or_end(']')? {
                break;
            }
        }
        Ok(items)
    }

    pub(super) fn parse_dict_array(&mut self) -> Result<Vec<BTreeMap<String, String>>> {
        self.skip_type_annotation();
        self.expect_char('[')?;
        let mut dicts = Vec::new();
        self.skip_ws();
        if self.peek() == Some(']') {
            self.bump();
            return Ok(dicts);
        }
        loop {
            dicts.push(self.parse_dict()?);
            if self.consume_sep_or_end(']')? {
                break;
            }
        }
        Ok(dicts)
    }

    fn parse_dict(&mut self) -> Result<BTreeMap<String, String>> {
        self.skip_type_annotation();
        self.expect_char('{')?;
        let mut map = BTreeMap::new();
        self.skip_ws();
        if self.peek() == Some('}') {
            self.bump();
            return Ok(map);
        }
        loop {
            let key = self.parse_string()?;
            self.expect_char(':')?;
            let val = self.parse_string()?;
            map.insert(key, val);
            if self.consume_sep_or_end('}')? {
                break;
            }
        }
        Ok(map)
    }

    fn consume_sep_or_end(&mut self, closing: char) -> Result<bool> {
        self.skip_ws();
        match self.peek() {
            Some(',') => {
                self.bump();
                self.skip_ws();
                if self.peek() == Some(closing) {
                    self.bump();
                    Ok(true)
                } else {
                    Ok(false)
                }
            }
            Some(ch) if ch == closing => {
                self.bump();
                Ok(true)
            }
            other => bail!("expected ',' or {closing:?}, got {other:?}"),
        }
    }

    fn parse_hex_unicode(&mut self, digits: usize) -> Result<char> {
        let mut hex = String::with_capacity(digits);
        for _ in 0..digits {
            hex.push(
                self.bump()
                    .ok_or_else(|| anyhow!("truncated unicode escape"))?,
            );
        }
        let code = u32::from_str_radix(&hex, 16)
            .map_err(|e| anyhow!("invalid unicode escape {hex:?}: {e}"))?;
        char::from_u32(code).ok_or_else(|| anyhow!("invalid unicode scalar {code:#x}"))
    }
}
