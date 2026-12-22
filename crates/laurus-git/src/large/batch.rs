use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    error::{Error, Result},
    large::pointer::{Oid, Pointer},
};

const BASIC: &str = "basic";
const SHA_256: &str = "sha256";
const NOT_THERE: [u16; 2] = [404, 410];
const MOST_HEADERS_OF_AN_ACTION: usize = 32;

pub(crate) const MOST_OBJECTS_ASKED_AT_ONCE: usize = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Bound {
    Here,
    There,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub(crate) struct Action {
    pub href: String,
    #[serde(default)]
    pub header: Option<BTreeMap<String, String>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Way {
    Carried {
        by: Action,
        confirmed: Option<Action>,
    },
    AlreadyThere,
    Lacking,
    Refused {
        status: u16,
    },
}

#[derive(Serialize)]
pub(crate) struct Branch<'a> {
    pub name: &'a str,
}

#[derive(Serialize)]
pub(crate) struct Named {
    oid: String,
    size: u64,
}

#[derive(Serialize)]
struct Asked<'a> {
    operation: &'static str,
    transfers: [&'static str; 1],
    #[serde(rename = "ref")]
    branch: Branch<'a>,
    objects: Vec<Named>,
    hash_algo: &'static str,
}

#[derive(Deserialize)]
struct Answered {
    transfer: Option<String>,
    hash_algo: Option<String>,
    objects: Vec<Object>,
}

#[derive(Deserialize)]
struct Object {
    oid: String,
    #[serde(default)]
    size: u64,
    actions: Option<Actions>,
    error: Option<Fault>,
}

#[derive(Default, Deserialize)]
struct Actions {
    download: Option<Action>,
    upload: Option<Action>,
    verify: Option<Action>,
}

#[derive(Deserialize)]
struct Fault {
    code: u16,
    #[serde(default)]
    message: String,
}

impl Bound {
    pub(crate) const fn operation(self) -> &'static str {
        match self {
            Self::Here => "download",
            Self::There => "upload",
        }
    }
}

impl From<&Pointer> for Named {
    fn from(pointer: &Pointer) -> Self {
        Self {
            oid: pointer.oid.to_string(),
            size: pointer.bytes,
        }
    }
}

pub(crate) fn worded(said: &impl Serialize) -> Result<Vec<u8>> {
    serde_json::to_vec(said).map_err(|source| Error::Unsayable {
        source: Box::new(source),
    })
}

pub(crate) fn confirming(pointer: &Pointer) -> Result<Vec<u8>> {
    worded(&Named::from(pointer))
}

pub(crate) fn asking(bound: Bound, branch: &str, objects: &[Pointer]) -> Result<Vec<u8>> {
    worded(&Asked {
        operation: bound.operation(),
        transfers: [BASIC],
        branch: Branch { name: branch },
        objects: objects.iter().map(Named::from).collect(),
        hash_algo: SHA_256,
    })
}

fn is_bounded(action: &Action) -> bool {
    action
        .header
        .as_ref()
        .is_none_or(|header| header.len() <= MOST_HEADERS_OF_AN_ACTION)
}

fn way_of(object: Object, pointer: &Pointer, bound: Bound) -> Result<Way> {
    if let Some(fault) = object.error {
        tracing::warn!(oid = %pointer.oid, code = fault.code, said = fault.message, "a large file was refused");

        return Ok(if NOT_THERE.contains(&fault.code) {
            Way::Lacking
        } else {
            Way::Refused { status: fault.code }
        });
    }

    if object.size != pointer.bytes {
        return Err(Error::AnotherSize {
            oid: pointer.oid,
            asked: pointer.bytes,
            said: object.size,
        });
    }

    let actions = object.actions.unwrap_or_default();

    let (by, confirmed) = match bound {
        Bound::Here => (actions.download, None),
        Bound::There => (actions.upload, actions.verify),
    };

    if ![&by, &confirmed].into_iter().flatten().all(is_bounded) {
        return Err(Error::TooManyHeaders { oid: pointer.oid });
    }

    Ok(match (by, bound) {
        (Some(by), _) => Way::Carried { by, confirmed },
        (None, Bound::There) => Way::AlreadyThere,
        (None, Bound::Here) => Way::Lacking,
    })
}

pub(crate) fn answered(
    bytes: &[u8],
    asked: &[Pointer],
    bound: Bound,
) -> Result<Vec<(Pointer, Way)>> {
    let answer: Answered =
        serde_json::from_slice(bytes).map_err(|source| Error::UnreadableAnswer {
            source: Box::new(source),
        })?;

    if let Some(transfer) = answer.transfer.filter(|transfer| transfer != BASIC) {
        return Err(Error::AnotherTransfer { transfer });
    }

    if let Some(algorithm) = answer.hash_algo.filter(|algorithm| algorithm != SHA_256) {
        return Err(Error::AnotherAlgorithm { algorithm });
    }

    let mut left: BTreeMap<Oid, Pointer> = asked
        .iter()
        .map(|pointer| (pointer.oid, *pointer))
        .collect();

    let mut ways = Vec::with_capacity(left.len());

    for object in answer.objects {
        let pointer = Oid::read(&object.oid)
            .and_then(|oid| left.remove(&oid))
            .ok_or(Error::NeverAskedFor)?;
        let way = way_of(object, &pointer, bound)?;

        ways.push((pointer, way));
    }

    match left.into_keys().next() {
        Some(oid) => Err(Error::LeftUnsaid { oid }),
        None => Ok(ways),
    }
}

#[cfg(test)]
mod tests {
    use super::{Bound, Way, answered};
    use crate::{
        error::Error,
        large::pointer::{Oid, Pointer},
    };

    const ASKED: Pointer = Pointer {
        oid: Oid::of([0xab; 32]),
        bytes: 9,
    };

    fn told(object: &str) -> Result<Vec<(Pointer, Way)>, Error> {
        let object = object.replace("OID", &ASKED.oid.to_string());

        answered(
            format!("{{\"transfer\":\"basic\",\"objects\":[{object}]}}").as_bytes(),
            &[ASKED],
            Bound::Here,
        )
    }

    #[test]
    fn an_answer_says_how_each_file_asked_for_comes() {
        let given = told(
            r#"{"oid":"OID","size":9,"actions":{"download":{"href":"https://example.org/a"}}}"#,
        );
        let lacking = told(r#"{"oid":"OID","size":9,"error":{"code":404,"message":"gone"}}"#);
        let refused = told(r#"{"oid":"OID","size":9,"error":{"code":422,"message":"no"}}"#);

        assert!(matches!(
            given.expect("an answer").as_slice(),
            [(ASKED, Way::Carried { by, .. })] if by.href == "https://example.org/a"
        ));
        assert_eq!(lacking.expect("an answer"), [(ASKED, Way::Lacking)]);
        assert_eq!(
            refused.expect("an answer"),
            [(ASKED, Way::Refused { status: 422 })]
        );
    }

    #[test]
    fn an_answer_that_lies_is_refused_for_what_it_lies_about() {
        let other = "00".repeat(32);

        assert!(matches!(
            told(r#"{"oid":"OID","size":10,"actions":{}}"#),
            Err(Error::AnotherSize {
                asked: 9,
                said: 10,
                ..
            })
        ));
        assert!(matches!(
            told(&format!(r#"{{"oid":"{other}","size":9}}"#)),
            Err(Error::NeverAskedFor)
        ));
        assert!(matches!(
            told(r#"{"oid":"OID","size":9},{"oid":"OID","size":9}"#),
            Err(Error::NeverAskedFor)
        ));
        assert!(matches!(told(""), Err(Error::LeftUnsaid { .. })));
        assert!(matches!(
            answered(b"<html>", &[ASKED], Bound::Here),
            Err(Error::UnreadableAnswer { .. })
        ));
        assert!(matches!(
            answered(br#"{"transfer":"tus","objects":[]}"#, &[], Bound::Here),
            Err(Error::AnotherTransfer { .. })
        ));
        assert!(matches!(
            answered(br#"{"hash_algo":"md5","objects":[]}"#, &[], Bound::Here),
            Err(Error::AnotherAlgorithm { .. })
        ));
    }
}
