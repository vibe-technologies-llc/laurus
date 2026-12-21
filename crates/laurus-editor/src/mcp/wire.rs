use std::io::{self, BufRead};

use serde_json::{Map, Number, Value, error::Category, json};

pub const MOST_BYTES_OF_A_MESSAGE: usize = 4 << 20;

const JSONRPC: &str = "jsonrpc";
const TWO: &str = "2.0";
const ID: &str = "id";
const METHOD: &str = "method";
const PARAMS: &str = "params";
const RESULT: &str = "result";
const ERROR: &str = "error";

#[derive(Debug, PartialEq, Eq)]
pub enum Line {
    Whole(Vec<u8>),
    TooLong,
}

#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub enum RequestId {
    Number(Number),
    Text(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Request {
    pub id: RequestId,
    pub method: String,
    pub params: Map<String, Value>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Message {
    Asks(Request),
    Cancels(RequestId),
    AsksForNothing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Misread {
    #[error("a message is at most {most} bytes, and this one is longer")]
    TooLong { most: usize },
    #[error("this is no JSON at column {column}, or is nested deeper than is read")]
    NoJson { column: usize },
    #[error("the JSON ends before it is whole")]
    CutShort,
    #[error(
        "a message is one JSON object that says jsonrpc 2.0 and a method, and its id is a whole number or a text"
    )]
    NoRequest,
    #[error("params is an object")]
    ParamsOfAnotherKind,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Broken {
    pub id: Option<RequestId>,
    pub misread: Misread,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Failure {
    pub code: Code,
    pub says: String,
    pub data: Option<Value>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Code {
    NoJson,
    NoRequest,
    NoSuchMethod,
    WrongParams,
    NoSuchRevision,
}

impl Code {
    pub const fn number(self) -> i32 {
        match self {
            Self::NoJson => -32_700,
            Self::NoRequest => -32_600,
            Self::NoSuchMethod => -32_601,
            Self::WrongParams => -32_602,
            Self::NoSuchRevision => -32_022,
        }
    }
}

impl Misread {
    pub const fn code(self) -> Code {
        match self {
            Self::NoJson { .. } | Self::CutShort => Code::NoJson,
            Self::TooLong { .. } | Self::NoRequest => Code::NoRequest,
            Self::ParamsOfAnotherKind => Code::WrongParams,
        }
    }
}

impl From<Misread> for Failure {
    fn from(misread: Misread) -> Self {
        Self {
            code: misread.code(),
            says: misread.to_string(),
            data: None,
        }
    }
}

impl RequestId {
    fn read(value: &Value) -> Option<Self> {
        match value {
            Value::String(text) => Some(Self::Text(text.clone())),
            Value::Number(number) if !number.is_f64() => Some(Self::Number(number.clone())),
            _ => None,
        }
    }

    pub fn written(&self) -> Value {
        match self {
            Self::Number(number) => Value::Number(number.clone()),
            Self::Text(text) => Value::String(text.clone()),
        }
    }
}

pub fn next_line(from: &mut impl BufRead, most: usize) -> io::Result<Option<Line>> {
    let mut line = Vec::new();
    let mut is_too_long = false;

    loop {
        let held = match from.fill_buf() {
            Ok(held) => held,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        };

        if held.is_empty() {
            let is_nothing = line.is_empty() && !is_too_long;

            return Ok((!is_nothing).then_some(if is_too_long {
                Line::TooLong
            } else {
                Line::Whole(line)
            }));
        }

        let ends = held.iter().position(|byte| *byte == b'\n');
        let taken = ends.unwrap_or(held.len());

        if !is_too_long && line.len() + taken <= most {
            line.extend_from_slice(&held[..taken]);
        } else {
            is_too_long = true;
            line = Vec::new();
        }

        from.consume(taken + usize::from(ends.is_some()));

        if ends.is_some() {
            return Ok(Some(if is_too_long {
                Line::TooLong
            } else {
                Line::Whole(line)
            }));
        }
    }
}

fn cancelled_by(params: &Map<String, Value>) -> Message {
    params
        .get("requestId")
        .and_then(RequestId::read)
        .map_or(Message::AsksForNothing, Message::Cancels)
}

pub fn read(line: &[u8]) -> Result<Message, Broken> {
    let broken = |id, misread| Broken { id, misread };

    let value: Value = serde_json::from_slice(line).map_err(|error| {
        let misread = match error.classify() {
            Category::Eof => Misread::CutShort,
            Category::Io | Category::Syntax | Category::Data => Misread::NoJson {
                column: error.column(),
            },
        };

        broken(None, misread)
    })?;

    let Value::Object(mut message) = value else {
        return Err(broken(None, Misread::NoRequest));
    };

    let given_id = message.remove(ID);
    let id = given_id.as_ref().and_then(RequestId::read);

    if message.get(JSONRPC).and_then(Value::as_str) != Some(TWO)
        || given_id.is_some() && id.is_none()
    {
        return Err(broken(id, Misread::NoRequest));
    }

    let Some(method) = message.remove(METHOD) else {
        let answers_us = message.contains_key(RESULT) || message.contains_key(ERROR);

        return if answers_us {
            Ok(Message::AsksForNothing)
        } else {
            Err(broken(id, Misread::NoRequest))
        };
    };
    let Value::String(method) = method else {
        return Err(broken(id, Misread::NoRequest));
    };

    let params = match (message.remove(PARAMS), &id) {
        (None, _) => Map::new(),
        (Some(Value::Object(params)), _) => params,
        (Some(_), None) => return Ok(Message::AsksForNothing),
        (Some(_), Some(_)) => return Err(broken(id, Misread::ParamsOfAnotherKind)),
    };

    Ok(match id {
        Some(id) => Message::Asks(Request { id, method, params }),
        None if method == "notifications/cancelled" => cancelled_by(&params),
        None => Message::AsksForNothing,
    })
}

pub fn answer(id: &RequestId, result: Value) -> Value {
    json!({ JSONRPC: TWO, ID: id.written(), RESULT: result })
}

pub fn failure(id: Option<&RequestId>, failure: &Failure) -> Value {
    let mut error = json!({ "code": failure.code.number(), "message": failure.says });

    if let Some(data) = &failure.data {
        error["data"] = data.clone();
    }

    let mut message = json!({ JSONRPC: TWO, ERROR: error });

    if let Some(id) = id {
        message[ID] = id.written();
    }

    message
}

pub fn told(method: &str, params: Value) -> Value {
    json!({ JSONRPC: TWO, METHOD: method, PARAMS: params })
}

#[cfg(test)]
mod tests {
    use std::io::{BufReader, Read};

    use serde_json::{Number, json};

    use super::{Line, Message, Misread, RequestId, next_line, read};

    fn lines_of(text: &[u8], most: usize) -> Vec<Line> {
        let mut from = BufReader::with_capacity(3, text);

        std::iter::from_fn(|| next_line(&mut from, most).expect("readable")).collect()
    }

    #[test]
    fn a_line_ends_at_its_newline_and_the_last_one_at_the_end() {
        let whole = |text: &[u8]| Line::Whole(text.to_vec());

        assert_eq!(
            lines_of(b"one\n\nthree\r\nfour", 16),
            [whole(b"one"), whole(b""), whole(b"three\r"), whole(b"four")]
        );
        assert_eq!(lines_of(b"", 16), []);
    }

    #[test]
    fn a_line_that_is_too_long_is_passed_over_without_being_held_and_the_next_is_read() {
        let endless = std::io::repeat(b'a').take(1 << 20);
        let mut from = BufReader::new(endless.chain(&b"\nnext\n"[..]));

        assert_eq!(next_line(&mut from, 64).expect("read"), Some(Line::TooLong));
        assert_eq!(
            next_line(&mut from, 64).expect("read"),
            Some(Line::Whole(b"next".to_vec()))
        );
        assert_eq!(next_line(&mut from, 64).expect("read"), None);
    }

    #[test]
    fn what_is_no_request_says_why_and_whose_it_was() {
        let misread = |text: &str| {
            let broken = read(text.as_bytes()).expect_err("broken");

            (broken.id, broken.misread)
        };
        let seven = Some(RequestId::Number(Number::from(7)));
        let deep = format!("{}{}", "[".repeat(100_000), "]".repeat(100_000));

        assert!(matches!(
            misread("{\"a\" 1}"),
            (None, Misread::NoJson { .. })
        ));
        assert!(matches!(misread(&deep), (None, Misread::NoJson { .. })));
        assert_eq!(misread("{\"a\":"), (None, Misread::CutShort));
        assert_eq!(misread("[]"), (None, Misread::NoRequest));
        assert_eq!(
            misread("{\"jsonrpc\":\"2.0\",\"id\":null,\"method\":\"ping\"}"),
            (None, Misread::NoRequest)
        );
        assert_eq!(
            misread("{\"jsonrpc\":\"2.0\",\"id\":7}"),
            (seven.clone(), Misread::NoRequest)
        );
        assert_eq!(
            misread("{\"jsonrpc\":\"2.0\",\"id\":7,\"method\":\"ping\",\"params\":[]}"),
            (seven, Misread::ParamsOfAnotherKind)
        );
    }

    #[test]
    fn what_asks_for_no_answer_gets_none() {
        let said = |message: serde_json::Value| read(message.to_string().as_bytes());

        assert_eq!(
            said(json!({"jsonrpc": "2.0", "method": "notifications/initialized"})),
            Ok(Message::AsksForNothing)
        );
        assert_eq!(
            said(json!({"jsonrpc": "2.0", "id": 1, "result": {}})),
            Ok(Message::AsksForNothing)
        );
        assert_eq!(
            said(json!({
                "jsonrpc": "2.0",
                "method": "notifications/cancelled",
                "params": {"requestId": "a"},
            })),
            Ok(Message::Cancels(RequestId::Text("a".to_owned())))
        );
    }
}
