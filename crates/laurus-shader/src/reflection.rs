use serde::Deserialize;
use serde_json::Value;

pub const UNIFORM: &str = "uniform";
pub const DESCRIPTOR: &str = "descriptorTableSlot";
pub const PUSH_CONSTANTS: &str = "pushConstantBuffer";
pub const SPECIALIZATION_CONSTANT: &str = "specializationConstant";
pub const READ_AND_WRITTEN: &str = "readWrite";

#[derive(Debug, Deserialize)]
pub struct Reflection {
    #[serde(default)]
    pub parameters: Vec<Parameter>,
}

#[derive(Debug, Deserialize)]
pub struct Parameter {
    pub name: String,
    pub binding: Option<Slot>,
    #[serde(rename = "type")]
    pub shape: Type,
}

#[derive(Debug, Deserialize)]
pub struct Slot {
    pub kind: String,
    #[serde(default)]
    pub index: u32,
    #[serde(default)]
    pub space: u32,
    #[serde(default)]
    pub offset: u32,
    #[serde(default)]
    pub size: u32,
}

#[derive(Debug, Deserialize)]
pub struct Member {
    pub name: String,
    pub binding: Option<Slot>,
    #[serde(rename = "type")]
    pub shape: Type,
}

#[derive(Debug, Deserialize)]
pub struct Extent {
    pub kind: String,
    #[serde(default)]
    pub value: Value,
}

#[derive(Debug, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum Type {
    Scalar {
        scalar_type: String,
    },
    Vector {
        element_count: u32,
        element_type: Box<Self>,
    },
    Matrix {
        row_count: u32,
        column_count: u32,
        element_type: Box<Self>,
    },
    Array {
        element_count: u32,
        element_type: Box<Self>,
        #[serde(default)]
        uniform_stride: u32,
    },
    Struct {
        name: String,
        #[serde(default)]
        fields: Vec<Member>,
        #[serde(default)]
        sizes: Vec<Extent>,
    },
    ConstantBuffer {
        element_type: Box<Self>,
    },
    Resource {
        base_shape: String,
        #[serde(default)]
        access: Option<String>,
        #[serde(default)]
        combined: bool,
        #[serde(default)]
        result_type: Option<Box<Self>>,
    },
    SamplerState,
    #[serde(other)]
    Other,
}

impl Type {
    pub fn is_empty(&self) -> bool {
        matches!(self, Self::Struct { fields, .. } if fields.is_empty())
    }
}
