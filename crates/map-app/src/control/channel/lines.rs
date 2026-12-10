//! Lines from a reader, with their length limited (the same reader the sound side's MCP server uses).
//!
//! A line longer than the limit is not buffered: its bytes are read and
//! dropped up to the newline, so a client that sends twenty megabytes costs
//! the server a buffer's worth of memory and is answered, and the server goes
//! on with the next line.

use std::io::{self, BufRead};

/// What reading the next line came to.
#[derive(Debug, PartialEq, Eq)]
pub enum Line {
    /// A line, without its newline (and without a carriage return before it).
    Text(Vec<u8>),
    /// A line longer than the limit, read to its end and dropped.
    TooLong,
    /// The input has ended.
    End,
}

/// The next line of `input`, of at most `limit` bytes.
pub fn read_line(input: &mut impl BufRead, limit: usize) -> io::Result<Line> {
    let mut line = Vec::new();
    let mut too_long = false;
    loop {
        let available = match input.fill_buf() {
            Ok(available) => available,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };
        if available.is_empty() {
            return Ok(if too_long {
                Line::TooLong
            } else if line.is_empty() {
                Line::End
            } else {
                Line::Text(line)
            });
        }
        let end = available.iter().position(|byte| *byte == b'\n');
        let piece = &available[..end.unwrap_or(available.len())];
        if !too_long {
            if line.len() + piece.len() > limit {
                too_long = true;
                line = Vec::new();
            } else {
                line.extend_from_slice(piece);
            }
        }
        let used = end.map_or(available.len(), |end| end + 1);
        input.consume(used);
        if end.is_some() {
            if too_long {
                return Ok(Line::TooLong);
            }
            if line.last() == Some(&b'\r') {
                line.pop();
            }
            return Ok(Line::Text(line));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufReader, Cursor};

    /// Lines are cut at the newline, a line past the limit is dropped whole
    /// and the one after it is read, a last line without a newline is a line,
    /// and an empty input is the end.
    #[test]
    fn lines_are_read_and_the_long_one_is_dropped() {
        // A small buffer, so a line is read in several pieces.
        let text = b"one\r\n\nthis line is far too long\nlast".to_vec();
        let mut input = BufReader::with_capacity(4, Cursor::new(text));
        assert_eq!(
            read_line(&mut input, 10).unwrap(),
            Line::Text(b"one".to_vec())
        );
        assert_eq!(read_line(&mut input, 10).unwrap(), Line::Text(Vec::new()));
        assert_eq!(read_line(&mut input, 10).unwrap(), Line::TooLong);
        assert_eq!(
            read_line(&mut input, 10).unwrap(),
            Line::Text(b"last".to_vec())
        );
        assert_eq!(read_line(&mut input, 10).unwrap(), Line::End);
    }

    /// A line of exactly the limit is a line; one byte more is not.
    #[test]
    fn the_limit_is_in_bytes_of_the_line_not_its_newline() {
        let mut input = Cursor::new(b"12345\n123456\n".to_vec());
        assert_eq!(
            read_line(&mut input, 5).unwrap(),
            Line::Text(b"12345".to_vec())
        );
        assert_eq!(read_line(&mut input, 5).unwrap(), Line::TooLong);
    }

    /// A long line with no newline at the end of the input is still answered.
    #[test]
    fn a_long_last_line_is_too_long_then_the_end() {
        let mut input = Cursor::new(vec![b'x'; 100]);
        assert_eq!(read_line(&mut input, 10).unwrap(), Line::TooLong);
        assert_eq!(read_line(&mut input, 10).unwrap(), Line::End);
    }
}
