//! The wire format of a SCIP index as far as the model reads it: the mirror
//! image of `crate::scip`, written by hand as the decoder is. The field
//! numbers are `scip.proto`'s.

/// A document of the index. Its text is not written: the model reads the file.
pub struct Document {
    pub path: String,
    pub language: &'static str,
    pub occurrences: Vec<Occurrence>,
    /// Each symbol the document defines, with its `scip.proto` kind.
    pub symbols: Vec<(String, u64)>,
}

pub struct Occurrence {
    /// `[start line, start column, end line, end column]`, columns in UTF-16 code units.
    pub range: [u32; 4],
    pub symbol: String,
    pub definition: bool,
    /// For a definition: the whole item, body included.
    pub enclosing: Option<[u32; 4]>,
}

const DOCUMENTS: u32 = 2;
const RELATIVE_PATH: u32 = 1;
const OCCURRENCES: u32 = 2;
const SYMBOLS: u32 = 3;
const LANGUAGE: u32 = 4;
const RANGE: u32 = 1;
const SYMBOL: u32 = 2;
const SYMBOL_ROLES: u32 = 3;
const ENCLOSING_RANGE: u32 = 7;
const DEFINITION: u64 = 1;
const INFORMATION_SYMBOL: u32 = 1;
const INFORMATION_KIND: u32 = 5;

/// The index of `documents`, in the byte order the decoder reads.
pub fn index(documents: &[Document]) -> Vec<u8> {
    let mut out = Vec::new();
    for document in documents {
        let mut written = Vec::new();
        bytes(&mut written, RELATIVE_PATH, document.path.as_bytes());
        bytes(&mut written, LANGUAGE, document.language.as_bytes());
        for occurrence in &document.occurrences {
            let mut inner = Vec::new();
            integers(&mut inner, RANGE, &occurrence.range);
            bytes(&mut inner, SYMBOL, occurrence.symbol.as_bytes());
            if occurrence.definition {
                varint(&mut inner, SYMBOL_ROLES, DEFINITION);
            }
            if let Some(enclosing) = occurrence.enclosing {
                integers(&mut inner, ENCLOSING_RANGE, &enclosing);
            }
            message(&mut written, OCCURRENCES, &inner);
        }
        let mut symbols: Vec<&(String, u64)> = document.symbols.iter().collect();
        symbols.sort_by(|a, b| a.0.cmp(&b.0));
        symbols.dedup_by(|a, b| a.0 == b.0);
        for (symbol, kind) in symbols {
            let mut inner = Vec::new();
            bytes(&mut inner, INFORMATION_SYMBOL, symbol.as_bytes());
            varint(&mut inner, INFORMATION_KIND, *kind);
            message(&mut written, SYMBOLS, &inner);
        }
        message(&mut out, DOCUMENTS, &written);
    }
    out
}

fn key(number: u32, wire: u8) -> u8 {
    ((number << 3) | u32::from(wire)) as u8
}

fn push_varint(mut value: u64, out: &mut Vec<u8>) {
    loop {
        let byte = (value & 0x7f) as u8;
        value >>= 7;
        if value == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

fn varint(out: &mut Vec<u8>, number: u32, value: u64) {
    out.push(key(number, 0));
    push_varint(value, out);
}

fn bytes(out: &mut Vec<u8>, number: u32, value: &[u8]) {
    out.push(key(number, 2));
    push_varint(value.len() as u64, out);
    out.extend_from_slice(value);
}

fn message(out: &mut Vec<u8>, number: u32, value: &[u8]) {
    bytes(out, number, value);
}

fn integers(out: &mut Vec<u8>, number: u32, values: &[u32; 4]) {
    let mut packed = Vec::new();
    for value in values {
        push_varint(u64::from(*value), &mut packed);
    }
    bytes(out, number, &packed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_written_is_what_the_decoder_reads() {
        let documents = [Document {
            path: "src/main/kotlin/net/Socket.kt".to_owned(),
            language: "kotlin",
            occurrences: vec![
                Occurrence {
                    range: [0, 8, 0, 11],
                    symbol: "deslop-jvm kotlin net 0 `net`/".to_owned(),
                    definition: true,
                    enclosing: None,
                },
                Occurrence {
                    range: [2, 6, 2, 12],
                    symbol: "deslop-jvm kotlin net 0 `net`/Socket#`listen`().".to_owned(),
                    definition: true,
                    enclosing: Some([2, 0, 4, 1]),
                },
                Occurrence {
                    range: [300, 260, 300, 272],
                    symbol: "deslop-jvm kotlin net 0 `net`/Stream#".to_owned(),
                    definition: false,
                    enclosing: None,
                },
            ],
            symbols: vec![
                (
                    "deslop-jvm kotlin net 0 `net`/Socket#`listen`().".to_owned(),
                    17,
                ),
                (
                    "deslop-jvm kotlin net 0 `net`/Socket#`listen`().".to_owned(),
                    17,
                ),
            ],
        }];
        let bytes = index(&documents);
        let read = crate::scip::read(&bytes).unwrap();
        assert_eq!(read.documents.len(), 1);
        let document = &read.documents[0];
        assert_eq!(document.path, "src/main/kotlin/net/Socket.kt");
        assert_eq!(document.language, Some("kotlin"));
        assert_eq!(document.occurrences.len(), 3);
        assert!(document.occurrences[0].definition);
        let first = document.occurrences[0].range;
        assert_eq!(
            (first.start.line, first.start.column, first.end.column),
            (0, 8, 11)
        );
        let second = &document.occurrences[1];
        assert_eq!((second.range.start.line, second.range.end.column), (2, 12));
        assert_eq!(
            second
                .enclosing
                .map(|whole| (whole.start.line, whole.end.line)),
            Some((2, 4))
        );
        assert!(!document.occurrences[2].definition);
        // A line and a column past 255 take more than one byte of varint.
        let third = document.occurrences[2].range;
        assert_eq!(
            (third.start.line, third.start.column, third.end.column),
            (300, 260, 272)
        );
        // A symbol defined twice is written once.
        assert_eq!(document.symbols.len(), 1);
        assert_eq!(document.symbols[0].kind, 17);
        let symbol = crate::scip::Symbol::parse(second.symbol).unwrap().unwrap();
        assert_eq!(symbol.item_name(), "Socket::listen");
    }
}
