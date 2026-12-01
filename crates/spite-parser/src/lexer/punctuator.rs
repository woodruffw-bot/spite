//! Maximal-munch scanning for ECMAScript punctuators (12.8).

use spite_unicode::is_identifier_start;

/// Returns the longest punctuator prefix at the current source position.
pub(super) fn scan(source: &str) -> Option<&'static str> {
    let (first, rest) = source.as_bytes().split_first()?;
    Some(match *first {
        b'>' => match rest {
            [b'>', b'>', b'=', ..] => ">>>=",
            [b'>', b'>', ..] => ">>>",
            [b'>', b'=', ..] => ">>=",
            [b'>', ..] => ">>",
            [b'=', ..] => ">=",
            _ => ">",
        },
        b'<' => match rest {
            [b'<', b'=', ..] => "<<=",
            [b'<', ..] => "<<",
            [b'=', ..] => "<=",
            _ => "<",
        },
        b'=' => match rest {
            [b'=', b'=', ..] => "===",
            [b'=', ..] => "==",
            [b'>', ..] => "=>",
            _ => "=",
        },
        b'!' => match rest {
            [b'=', b'=', ..] => "!==",
            [b'=', ..] => "!=",
            _ => "!",
        },
        b'&' => match rest {
            [b'&', b'=', ..] => "&&=",
            [b'&', ..] => "&&",
            [b'=', ..] => "&=",
            _ => "&",
        },
        b'|' => match rest {
            [b'|', b'=', ..] => "||=",
            [b'|', ..] => "||",
            [b'=', ..] => "|=",
            _ => "|",
        },
        b'?' => match rest {
            [b'?', b'=', ..] => "??=",
            [b'?', ..] => "??",
            // A decimal digit after `?.` leaves the dot in the numeric literal.
            [b'.', tail @ ..] if !tail.first().is_some_and(u8::is_ascii_digit) => "?.",
            _ => "?",
        },
        b'*' => match rest {
            [b'*', b'=', ..] => "**=",
            [b'*', ..] => "**",
            [b'=', ..] => "*=",
            _ => "*",
        },
        b'+' => match rest {
            [b'+', ..] => "++",
            [b'=', ..] => "+=",
            _ => "+",
        },
        b'-' => match rest {
            [b'-', ..] => "--",
            [b'=', ..] => "-=",
            _ => "-",
        },
        b'/' if rest.starts_with(b"=") => "/=",
        b'/' => "/",
        b'%' if rest.starts_with(b"=") => "%=",
        b'%' => "%",
        b'^' if rest.starts_with(b"=") => "^=",
        b'^' => "^",
        b'.' if rest.starts_with(b"..") => "...",
        b'.' => ".",
        b'(' => "(",
        b')' => ")",
        b'{' => "{",
        b'}' => "}",
        b'[' => "[",
        b']' => "]",
        b';' => ";",
        b',' => ",",
        b':' => ":",
        b'~' => "~",
        // PrivateIdentifier requires an IdentifierName immediately after '#'.
        b'#' if source[1..]
            .chars()
            .next()
            .is_some_and(|c| is_identifier_start(c) || c == '\\') =>
        {
            "#"
        }
        _ => return None,
    })
}
