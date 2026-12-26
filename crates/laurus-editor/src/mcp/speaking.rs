use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::{Map, Value, json};
use tracing::Level;

use super::{
    held::{Halt, Held},
    refusal::{Near, Refusal},
    telling,
    tools::{Answer, TOOLS, Tool},
    wire::{self, Code, Failure, Request},
};

pub const SPOKEN: &str = "2026-07-28";
pub const SHAKEN_ON: [&str; 2] = ["2025-11-25", "2025-06-18"];

const NAME: &str = "laurus";
const TITLE: &str = "Laurus";
const REVISION: &str = "io.modelcontextprotocol/protocolVersion";
const WHAT_IT_CAN: &str = "io.modelcontextprotocol/clientCapabilities";
const WHO_ANSWERS: &str = "io.modelcontextprotocol/serverInfo";
const SUBSCRIPTION: &str = "io.modelcontextprotocol/subscriptionId";
const META: &str = "_meta";
const PROTOCOL_VERSION: &str = "protocolVersion";
const KEPT_FOR_MILLISECONDS: u32 = 3_600_000;

const INSTRUCTIONS: &str = "Works on one project of the Laurus game engine as a person does in its editor. \
Begin with read_project, then list_entities and read_entities. A scene is named by its file, and naming it opens it. \
describe_parts says what an entity can be made of: look before writing a field you have not seen. \
change_scene makes many changes as one deed, which one undo takes back; put together what belongs together. \
Nothing reaches the file until save_scene. capture shows a picture of the scene and play runs it with no window: \
use them to see that a change did what it was to do. Distances are metres, angles degrees, y is up. \
Scripts are files of the project written in rhai, and materials are files of values and pictures that model.wears names: \
both you write as you write any file, and describe_parts says what a material holds and what nodes it can be made of.";

pub struct Speaking {
    pub held: Held,
    has_shaken: bool,
}

fn wrong_params(says: impl Into<String>) -> Failure {
    Failure {
        code: Code::WrongParams,
        says: says.into(),
        data: None,
    }
}

fn who_answers() -> Value {
    json!({ "name": NAME, "title": TITLE, "version": env!("CARGO_PKG_VERSION") })
}

fn what_it_can() -> Value {
    json!({ "tools": {} })
}

fn whole(mut result: Value) -> Value {
    result["resultType"] = Value::from("complete");
    result[META][WHO_ANSWERS] = who_answers();
    result
}

fn kept_for_a_while(mut result: Value) -> Value {
    result["ttlMs"] = Value::from(KEPT_FOR_MILLISECONDS);
    result["cacheScope"] = Value::from("public");
    result
}

fn shakes_on(params: &Map<String, Value>) -> Result<Value, Failure> {
    let asked = params
        .get(PROTOCOL_VERSION)
        .and_then(Value::as_str)
        .ok_or_else(|| wrong_params("initialize says a protocolVersion"))?;
    let agreed = SHAKEN_ON
        .into_iter()
        .find(|revision| *revision == asked)
        .unwrap_or(SHAKEN_ON[0]);

    Ok(json!({
        PROTOCOL_VERSION: agreed,
        "capabilities": what_it_can(),
        "serverInfo": who_answers(),
        "instructions": INSTRUCTIONS,
    }))
}

fn discovered() -> Value {
    kept_for_a_while(json!({
        "supportedVersions": [SPOKEN],
        "capabilities": what_it_can(),
        "instructions": INSTRUCTIONS,
    }))
}

fn listed(params: &Map<String, Value>) -> Result<Value, Failure> {
    if params.get("cursor").is_some_and(|cursor| !cursor.is_null()) {
        return Err(wrong_params(
            "every tool is listed at once, so no cursor was given out",
        ));
    }

    let tools: Vec<Value> = TOOLS.iter().map(Tool::told).collect();

    Ok(kept_for_a_while(json!({ "tools": tools })))
}

fn as_a_result(answer: Answer) -> Value {
    let Answer { told, pictures } = answer;

    let text = json!({ "type": "text", "text": told.to_string() });
    let pictures = pictures.into_iter().map(
        |png| json!({ "type": "image", "mimeType": "image/png", "data": STANDARD.encode(png) }),
    );

    let content: Vec<Value> = pictures.chain([text]).collect();

    json!({ "content": content, "structuredContent": told, "isError": false })
}

fn as_a_refusal(says: &str) -> Value {
    json!({ "content": [{ "type": "text", "text": says }], "isError": true })
}

impl Speaking {
    pub const fn over(held: Held) -> Self {
        Self {
            held,
            has_shaken: false,
        }
    }

    fn is_understood(&self, params: &Map<String, Value>) -> Result<(), Failure> {
        let meta = params.get(META);
        let revision = meta.and_then(|meta| meta.get(REVISION));

        match revision.map(Value::as_str) {
            Some(Some(SPOKEN)) => {}

            Some(Some(asked)) => {
                return Err(Failure {
                    code: Code::NoSuchRevision,
                    says: format!("revision {asked} of the protocol is not spoken here"),
                    data: Some(json!({ "supported": [SPOKEN], "requested": asked })),
                });
            }

            Some(None) => return Err(wrong_params(format!("{REVISION} is a text"))),
            None if self.has_shaken => return Ok(()),

            None => {
                return Err(wrong_params(format!(
                    "a request says {REVISION} in its _meta, or comes after initialize"
                )));
            }
        }

        if !meta
            .and_then(|meta| meta.get(WHAT_IT_CAN))
            .is_some_and(Value::is_object)
        {
            return Err(wrong_params(format!(
                "a request says {WHAT_IT_CAN} in its _meta, an object"
            )));
        }

        Ok(())
    }

    fn called(&mut self, params: &Map<String, Value>, halt: &Halt) -> Result<Value, Failure> {
        let name = params
            .get("name")
            .and_then(Value::as_str)
            .ok_or_else(|| wrong_params("tools/call says the name of a tool"))?;
        let tool = Tool::named(name).ok_or_else(|| {
            let near = Near::to(name, TOOLS.iter().map(|tool| tool.name));

            wrong_params(format!("Unknown tool: {name}{near}"))
        })?;

        let nothing = Map::new();
        let arguments = match params.get("arguments") {
            None | Some(Value::Null) => &nothing,
            Some(Value::Object(arguments)) => arguments,
            Some(_) => return Err(wrong_params("arguments is an object")),
        };

        self.held.looks_again();

        Ok(match tool.is_used(&mut self.held, arguments, halt) {
            Ok(mut answer) => {
                self.held.discreet(&mut answer.told);
                as_a_result(answer)
            }

            Err(refusal) => {
                let mut says = self
                    .held
                    .without_places_on_this_machine(&telling::said(&refusal as &Refusal));
                let mut warnings = self.held.messages.among(0..self.held.messages.count());

                warnings.retain(|message| message.by.is_none() && message.level == Level::WARN);

                let warned = telling::messages(&warnings);

                for line in warned
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                {
                    says.push('\n');
                    says.push_str(&self.held.without_places_on_this_machine(line));
                }

                as_a_refusal(&says)
            }
        })
    }

    fn result_of(&mut self, request: &Request, halt: &Halt) -> Result<Value, Failure> {
        let Request { method, params, .. } = request;

        if method == "initialize" {
            let shaken = shakes_on(params)?;

            self.has_shaken = true;

            return Ok(shaken);
        }

        self.is_understood(params)?;

        match method.as_str() {
            "server/discover" => Ok(discovered()),
            "tools/list" => listed(params),
            "tools/call" => self.called(params, halt),
            "ping" => Ok(json!({})),
            "subscriptions/listen" => Ok(json!({ META: { SUBSCRIPTION: request.id.written() } })),

            _ => Err(Failure {
                code: Code::NoSuchMethod,
                says: format!("there is no method {method}"),
                data: None,
            }),
        }
    }

    pub fn answers(&mut self, request: &Request, halt: &Halt) -> Vec<Value> {
        if halt.is_asked() {
            return Vec::new();
        }

        let result = self.result_of(request, halt);

        if halt.is_asked() {
            return Vec::new();
        }

        match result {
            Err(failure) => vec![wire::failure(Some(&request.id), &failure)],

            Ok(result) => {
                let hears_of_nothing = (request.method == "subscriptions/listen").then(|| {
                    wire::told(
                        "notifications/subscriptions/acknowledged",
                        json!({
                            META: { SUBSCRIPTION: request.id.written() },
                            "notifications": {},
                        }),
                    )
                });

                hears_of_nothing
                    .into_iter()
                    .chain([wire::answer(&request.id, whole(result))])
                    .collect()
            }
        }
    }
}
