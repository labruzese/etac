use super::{Span, Token, current_span};
use etac_errors::{DiagBuilder, DiagCtx, LabelKind};

const VALID_ESCAPES: &str = "valid escapes: '\\n', '\\t', '\\r', '\\\\', '\\'', '\\\"', '\\0', '\\x{..}'";

struct Cursor<'a> {
    input: &'a [u8],
    base: u32, // in global space
    pos: u32,  // in global space
}

impl<'a> Cursor<'a> {
    fn new(s: &'a str, base: u32) -> Self {
        Self {
            input: s.as_bytes(),
            base,
            pos: base,
        }
    }
    fn peek(&self) -> Option<u8> {
        self.input.get((self.pos - self.base) as usize).copied()
    }
    fn next(&mut self) -> Option<u8> {
        let b = self.input.get((self.pos - self.base) as usize).copied();
        if b.is_some() {
            self.pos += 1;
        }
        b
    }
    /// `[start, self.pos)`.
    fn slice_from(&self, start: u32) -> &'a str {
        std::str::from_utf8(&self.input[(start - self.base) as usize..(self.pos - self.base) as usize]).unwrap()
    }
    /// Current absolute position (the offset of the next unread byte).
    fn loc(&self) -> u32 {
        self.pos
    }
    #[allow(clippy::cast_possible_truncation)]
    fn is_empty(&self) -> bool {
        self.pos - self.base >= self.input.len() as u32
    }
}
// move cursor to the end of the current char
fn finish_char(cursor: &mut Cursor, start: u32) -> (char, u32) {
    while cursor.peek().is_some_and(|b| b & 0b1100_0000 == 0b1000_0000) {
        cursor.next();
    }
    let s = cursor.slice_from(start);
    let c = s.chars().next().expect(
        "finish_char: slice_from(start) was empty -- caller must consume the first byte \
         of the character before calling finish_char",
    );
    (c, cursor.loc())
}

fn parse_hex<'dcx>(cursor: &mut Cursor, dcx: &'dcx DiagCtx, open: u32) -> Result<u32, DiagBuilder<'dcx>> {
    if cursor.next() != Some(b'{') {
        return Err(dcx
            .build_err(
                Span {
                    start: open,
                    end: open + 2,
                },
                "expected '{' after '\\x'".into(),
            )
            .add_label(LabelKind::Primary, "at this escape sequence".into()));
    }

    let mut value: u32 = 0;
    let mut digit_count: u32 = 0;
    let digits_start = cursor.loc();
    // Set once we've detected a problem (too many digits, or value out of
    // range) but want to keep consuming hex digits so the eventual error
    // span covers the *entire* run of digits the user typed, not just the
    // prefix up to the first offending digit.
    let mut pending_error: Option<DiagBuilder<'dcx>> = None;

    loop {
        match cursor.peek() {
            Some(b'}') => {
                let close = cursor.loc();
                cursor.next();

                if digit_count == 0 {
                    // No digits between `{` and `}`.
                    return Err(dcx
                        .build_err(
                            Span {
                                start: open,
                                end: close,
                            },
                            "empty unicode escape expected non-empty hex between '{' and '}'".into(),
                        )
                        .add_label(LabelKind::Primary, "expected non-empty hex here".into()));
                }

                if let Some(mut pending_error) = pending_error {
                    pending_error.span_mut().unwrap().end = close; // extend to '}'
                    return Err(pending_error);
                }

                return Ok(value);
            }
            Some(b @ (b'0'..=b'9' | b'a'..=b'f' | b'A'..=b'F')) => {
                cursor.next();
                digit_count += 1;

                if digit_count > 6 {
                    // keep scanning (without overflowing `value`, until `}` for better span.
                    pending_error.get_or_insert(dcx.build_err(Span { start: digits_start, end: cursor.pos }, "too many hex digits in unicode escape".into()).add_label(LabelKind::Primary, "too many hex digits here".into()).add_note("at most 6 hex digits are allowed between '{' and '}' (codepoints only go up to 10FFFF), e.g. '\\x{10FFFF}'".into()));
                    continue;
                }

                let digit = match b {
                    b'0'..=b'9' => b - b'0',
                    b'a'..=b'f' => b - b'a' + 10,
                    b'A'..=b'F' => b - b'A' + 10,
                    _ => unreachable!(),
                };
                value = (value << 4) | u32::from(digit);

                if value > 0x0010_FFFF {
                    // keep scanning (without overflowing `value`, until `}` for better span.
                    pending_error.get_or_insert(
                        dcx.build_err(
                            Span {
                                start: digits_start,
                                end: cursor.pos,
                            },
                            "unicode escape out of range".into(),
                        )
                        .add_label(LabelKind::Primary, "this isn't a valid codepoint".into())
                        .add_note("the maximum valid codepoint is U+10FFFF ('\\x{10FFFF}')".into()),
                    );
                }
            }
            Some(_) => {
                // Not a hex digit and not '}'
                let start = cursor.loc();
                cursor.next();
                let (ch, end) = finish_char(cursor, start);
                return Err(dcx
                    .build_err(
                        Span { start, end },
                        format!("invalid hex digit '{ch}' in unicode escape").into(),
                    )
                    .add_label(LabelKind::Primary, "inside this unicode escape".into())
                    .add_note("only the digits 0-9 and letters a-f/A-F are allowed inside '\\x{...}'".into()));
            }
            None => {
                // Ran off the end of the literal before finding a closing '}'.
                let end = cursor.loc();
                return Err(dcx
                    .build_err(Span { start: open, end }, "unterminated unicode escape".into())
                    .add_label(LabelKind::Primary, "unicode escape unclosed here".into())
                    .add_note("expected a closing '}' before the end of the literal".into()));
            }
        }
    }
}

fn decode_escape<'dcx>(cursor: &mut Cursor, dcx: &'dcx DiagCtx) -> Result<char, DiagBuilder<'dcx>> {
    // `esc_start` is the position of the backslash itself; callers call
    // `cursor.next()` to consume the `\` *before* calling `decode_escape`,
    // so we reconstruct that position here for span purposes.
    let esc_start = cursor.loc() - 1;

    let b_pos = cursor.loc();
    let b = cursor.next().ok_or_else(|| {
        dcx.build_err(
            Span {
                start: esc_start,
                end: esc_start,
            },
            "dangling backslash".into(),
        )
        .add_label(LabelKind::Primary, "closing quote is escaped here".into())
        .add_note("expected an escape character after '\\'".into())
    })?;

    let esc = match b {
        b'n' => '\n',
        b't' => '\t',
        b'r' => '\r',
        b'\\' => '\\',
        b'\'' => '\'',
        b'"' => '"',
        b'0' => '\0',

        b'x' => {
            let esc_span = Span {
                start: esc_start,
                end: cursor.loc(),
            };
            let cp = parse_hex(cursor, dcx, esc_start)?;
            let end = cursor.loc();

            // Reject UTF-16 surrogate halves (U+D800–U+DFFF). These are not valid Unicode scalar values and cannot be
            // represented as a `char`.
            if (0xD800..=0xDFFF).contains(&cp) {
                return Err(dcx
                    .build_err(Span { start: esc_start, end }, "invalid unicode escape".into())
                    .add_label(LabelKind::Primary, "this escape produces a surrogate half".into())
                    .add_note(
                        format!(
                            "U+{cp:04X} is a UTF-16 surrogate half and is not a valid \
                                    Unicode scalar value; surrogate halves (U+D800–U+DFFF) \
                                    cannot be used in escape sequences"
                        )
                        .into(),
                    ));
            }

            // char::from_u32 accepts all non-surrogate codepoints <= U+10FFFF so this unwrap cannot fail.
            let _ = esc_span; // span was only needed for the surrogate error above
            char::from_u32(cp).expect(
                "decode_escape: parse_hex returned a non-surrogate codepoint that char::from_u32 rejected \
                -- this is a bug",
            )
        }

        _ if b.is_ascii() => {
            let l = cursor.loc();
            return Err(dcx
                .build_err(
                    Span {
                        start: esc_start,
                        end: l,
                    },
                    format!("unknown escape: '\\{}' is not a recognized escape sequence", b as char).into(),
                )
                .add_label(LabelKind::Primary, "this isn't a recognized escape sequence".into())
                .add_note(VALID_ESCAPES.into()));
        }

        _ => {
            // The byte after `\` is the first byte of a multi-byte UTF-8
            // character. Walk the rest of that character so both the reported character and the error span are correct
            let (ch, end) = finish_char(cursor, b_pos);
            return Err(dcx
                .build_err(
                    Span { start: esc_start, end },
                    format!("unknown escape: '\\{ch}' is not a recognized escape sequence").into(),
                )
                .add_label(LabelKind::Primary, "this isn't a recognized escape sequence".into())
                .add_note(VALID_ESCAPES.into()));
        }
    };

    Ok(esc)
}

pub fn parse_char<'a, 's>(lex: &'a mut logos::Lexer<'s, Token>) -> Result<char, DiagBuilder<'s>> {
    let raw = lex.slice();
    let tok_span = current_span(lex);

    if raw == "''" {
        return Err(lex
            .extras
            .dcx
            .build_err(tok_span, "empty character literal".into())
            .add_label(LabelKind::Primary, "empty here".into())
            .add_note("a char literal must contain exactly one character".into()));
    }

    // Inner contents start 1 byte after the opening quote of the token.
    let inner_base = tok_span.start + 1;
    let inner = &raw[1..raw.len() - 1];
    let mut cursor = Cursor::new(inner, inner_base);

    let value = match cursor.peek() {
        Some(b'\\') => {
            cursor.next();
            decode_escape(&mut cursor, lex.extras.dcx)?
        }
        Some(_) => {
            let start = cursor.loc();
            // Advance past one full UTF-8 character
            cursor.next();
            let (c, _end) = finish_char(&mut cursor, start);
            c
        }
        None => {
            return Err(lex
                .extras
                .dcx
                .build_err(tok_span, "invalid char literal".into())
                .add_label(LabelKind::Primary, "this is not a valid char literal".into()));
        }
    };

    if !cursor.is_empty() {
        // Multiple characters (or a character plus trailing junk) inside a single-quoted literal:
        // span the *entire* literal, including both quotes
        return Err(lex.extras.dcx.build_err(
            tok_span,
            "too many characters in char literal".into())
            .add_label(LabelKind::Primary, "this literal contains more than one character".into())
            .add_note("a char literal must contain exactly one character; did you mean to use a string literal (\"...\") instead?".into()));
    }

    Ok(value)
}

pub fn parse_str<'s>(lex: &mut logos::Lexer<'s, Token>) -> Result<String, DiagBuilder<'s>> {
    let raw = lex.slice();
    let tok_span = current_span(lex);

    let inner_base = tok_span.start + 1;
    let inner = &raw[1..raw.len() - 1];

    let mut cursor = Cursor::new(inner, inner_base);
    let mut out = String::with_capacity(inner.len());

    while let Some(b) = cursor.next() {
        match b {
            b'\\' => {
                let esc = decode_escape(&mut cursor, lex.extras.dcx)?;
                out.push(esc);
            }

            // ASCII: push directly, no need to look at UTF-8 continuation bytes.
            b if b.is_ascii() => out.push(b as char),

            // Non-ASCII: walk back one byte (already consumed by `next()`) and re-decode the full UTF-8 sequence as a
            // `&str`
            _ => {
                let start = cursor.loc() - 1;
                let (c, _end) = finish_char(&mut cursor, start);
                out.push(c);
            }
        }
    }

    Ok(out)
}

/// A `"` with no closing `"` anywhere after it.
pub fn unterminated_str<'s>(lex: &mut logos::Lexer<'s, Token>) -> Result<etac_intern::Symbol, DiagBuilder<'s>> {
    Err(unterminated(lex, "string", '"'))
}

/// A `'` with no closing `'` anywhere after it.
pub fn unterminated_char<'s>(lex: &mut logos::Lexer<'s, Token>) -> Result<char, DiagBuilder<'s>> {
    Err(unterminated(lex, "character", '\''))
}

fn unterminated<'s>(lex: &logos::Lexer<'s, Token>, what: &str, quote: char) -> DiagBuilder<'s> {
    lex.extras.dcx.build_err(
        current_span(lex),
        format!("unterminated {what} literal").into())
        .add_label(LabelKind::Primary, format!("no closing {quote} after this one").into())
        .add_note(format!(
            "a {what} literal can run over several lines, so if this one looks closed, an earlier one is missing its {quote}")
        .into())
}
