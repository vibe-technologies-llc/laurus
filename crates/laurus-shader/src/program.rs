use std::collections::{BTreeMap, BTreeSet};

use crate::{
    error::{Error, Result, Unmirrored},
    reflection::{
        DESCRIPTOR, Member, PUSH_CONSTANTS, Parameter, READ_AND_WRITTEN, Reflection,
        SPECIALIZATION_CONSTANT, Type, UNIFORM,
    },
    spirv::{EntryPoint, Slot},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scalar {
    Bool,
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    I64,
    U64,
    F32,
    F64,
}

impl Scalar {
    fn named(name: &str) -> Option<Self> {
        Some(match name {
            "bool" => Self::Bool,
            "int8" => Self::I8,
            "uint8" => Self::U8,
            "int16" => Self::I16,
            "uint16" => Self::U16,
            "int32" => Self::I32,
            "uint32" => Self::U32,
            "int64" => Self::I64,
            "uint64" => Self::U64,
            "float32" => Self::F32,
            "float64" => Self::F64,
            _ => return None,
        })
    }

    pub const fn bytes(self) -> u32 {
        match self {
            Self::I8 | Self::U8 => 1,
            Self::I16 | Self::U16 => 2,
            Self::Bool | Self::I32 | Self::U32 | Self::F32 => 4,
            Self::I64 | Self::U64 | Self::F64 => 8,
        }
    }

    pub const fn in_rust(self) -> &'static str {
        match self {
            Self::I8 => "i8",
            Self::U8 => "u8",
            Self::I16 => "i16",
            Self::U16 => "u16",
            Self::I32 => "i32",
            Self::Bool | Self::U32 => "u32",
            Self::I64 => "i64",
            Self::U64 => "u64",
            Self::F32 => "f32",
            Self::F64 => "f64",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Shape {
    Scalar(Scalar),
    Vector { of: Scalar, count: u32 },
    Matrix { of: Scalar, rows: u32, columns: u32 },
    Array { of: Box<Self>, count: u32 },
    Struct(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Field {
    Named {
        name: String,
        shape: Shape,
        offset: u32,
    },
    Padding {
        offset: u32,
        bytes: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Struct {
    pub name: String,
    pub fields: Vec<Field>,
    pub bytes: u32,
    pub alignment: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Vertex,
    Fragment,
    Compute { group: [u32; 3] },
    Task,
    Mesh,
    RayGeneration,
    Intersection,
    AnyHit,
    ClosestHit,
    Miss,
    Callable,
}

impl Stage {
    const fn of_execution_model(model: u32, group: Option<[u32; 3]>) -> Option<Self> {
        Some(match model {
            0 => Self::Vertex,
            4 => Self::Fragment,
            5 => match group {
                Some(group) => Self::Compute { group },
                None => return None,
            },
            5364 => Self::Task,
            5365 => Self::Mesh,
            5313 => Self::RayGeneration,
            5314 => Self::Intersection,
            5315 => Self::AnyHit,
            5316 => Self::ClosestHit,
            5317 => Self::Miss,
            5318 => Self::Callable,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub stage: Stage,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    UniformBuffer,
    StorageBuffer { written: bool },
    SampledImage,
    StorageImage,
    CombinedImageSampler,
    Sampler,
    AccelerationStructure,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Count {
    One,
    Many(u32),
    Unbounded,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binding {
    pub name: String,
    pub set: u32,
    pub binding: u32,
    pub kind: Kind,
    pub count: Count,
    pub used: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    pub name: String,
    pub spirv: Vec<u32>,
    pub entries: Vec<Entry>,
    pub bindings: Vec<Binding>,
    pub push_constant_bytes: u32,
}

pub type Structs = BTreeMap<String, Struct>;

fn names_a_rust_type(name: &str) -> bool {
    let mut letters = name.chars();

    letters
        .next()
        .is_some_and(|first| first.is_ascii_uppercase())
        && letters.all(|letter| letter.is_ascii_alphanumeric() || letter == '_')
        && name != "Self"
}

fn bytes_and_alignment(shape: &Shape, structs: &Structs) -> (u32, u32) {
    match shape {
        Shape::Scalar(of) => (of.bytes(), of.bytes()),
        Shape::Vector { of, count } => (of.bytes().saturating_mul(*count), of.bytes()),
        Shape::Matrix { of, rows, columns } => (
            of.bytes().saturating_mul(*rows).saturating_mul(*columns),
            of.bytes(),
        ),

        Shape::Array { of, count } => {
            let (bytes, alignment) = bytes_and_alignment(of, structs);

            (bytes.saturating_mul(*count), alignment)
        }

        Shape::Struct(name) => structs
            .get(name)
            .map_or((0, 1), |laid| (laid.bytes, laid.alignment)),
    }
}

struct Gathering<'a> {
    structs: &'a mut Structs,
}

impl Gathering<'_> {
    fn scalar(raw: &Type) -> Option<Scalar> {
        match raw {
            Type::Scalar { scalar_type } => Scalar::named(scalar_type),
            _ => None,
        }
    }

    fn shape(&mut self, raw: &Type) -> std::result::Result<Shape, Unmirrored> {
        match raw {
            Type::Scalar { .. } => Self::scalar(raw)
                .map(Shape::Scalar)
                .ok_or(Unmirrored::ScalarWithoutARustType),
            Type::Vector {
                element_count,
                element_type,
            } => Self::scalar(element_type)
                .map(|of| Shape::Vector {
                    of,
                    count: *element_count,
                })
                .ok_or(Unmirrored::ScalarWithoutARustType),
            Type::Matrix {
                row_count,
                column_count,
                element_type,
            } => Self::scalar(element_type)
                .map(|of| Shape::Matrix {
                    of,
                    rows: *row_count,
                    columns: *column_count,
                })
                .ok_or(Unmirrored::ScalarWithoutARustType),

            Type::Array {
                element_count,
                element_type,
                uniform_stride,
            } => {
                let of = self.shape(element_type)?;

                if *element_count == 0 {
                    return Err(Unmirrored::ArrayWithoutABound);
                }

                if *uniform_stride != bytes_and_alignment(&of, self.structs).0 {
                    return Err(Unmirrored::ArrayWithGapsBetweenElements);
                }

                Ok(Shape::Array {
                    of: Box::new(of),
                    count: *element_count,
                })
            }

            Type::Struct { name, .. } => self
                .gathered(raw)
                .map(|()| Shape::Struct(name.clone()))
                .map_err(|_| Unmirrored::NotPlainData),
            _ => Err(Unmirrored::NotPlainData),
        }
    }

    fn laid_out(&mut self, name: &str, members: &[Member], reflected_bytes: u32) -> Result<Struct> {
        let unmirrored = |field: &str, why| Error::FieldNotMirrored {
            strukt: name.to_owned(),
            field: field.to_owned(),
            why,
        };
        let mut fields = Vec::new();
        let mut cursor = 0;
        let mut alignment = 1;

        for member in members.iter().filter(|member| !member.shape.is_empty()) {
            let slot = member
                .binding
                .as_ref()
                .filter(|slot| slot.kind == UNIFORM)
                .ok_or_else(|| unmirrored(&member.name, Unmirrored::NotPlainData))?;
            let shape = self
                .shape(&member.shape)
                .map_err(|why| unmirrored(&member.name, why))?;
            let (bytes, aligned_to) = bytes_and_alignment(&shape, self.structs);

            if bytes != slot.size {
                return Err(unmirrored(&member.name, Unmirrored::SizeDiffersFromRust));
            }

            if !slot.offset.is_multiple_of(aligned_to) {
                return Err(unmirrored(&member.name, Unmirrored::PlacedOffItsAlignment));
            }

            if slot.offset < cursor {
                return Err(unmirrored(
                    &member.name,
                    Unmirrored::PlacedBeforeWhereRustWouldPutIt,
                ));
            }

            if slot.offset > cursor {
                fields.push(Field::Padding {
                    offset: cursor,
                    bytes: slot.offset - cursor,
                });
            }

            fields.push(Field::Named {
                name: member.name.clone(),
                shape,
                offset: slot.offset,
            });
            cursor = slot.offset.saturating_add(bytes);
            alignment = alignment.max(aligned_to);
        }

        let bytes = cursor.max(reflected_bytes).next_multiple_of(alignment);

        if bytes > cursor {
            fields.push(Field::Padding {
                offset: cursor,
                bytes: bytes - cursor,
            });
        }

        Ok(Struct {
            name: name.to_owned(),
            fields,
            bytes,
            alignment,
        })
    }

    fn gathered(&mut self, raw: &Type) -> Result<()> {
        let Type::Struct {
            name,
            fields,
            sizes,
        } = raw
        else {
            return Ok(());
        };

        if !names_a_rust_type(name) {
            return Err(Error::FieldNotMirrored {
                strukt: name.clone(),
                field: String::new(),
                why: Unmirrored::NotPlainData,
            });
        }

        let reflected_bytes = sizes
            .iter()
            .filter(|extent| extent.kind == UNIFORM)
            .find_map(|extent| extent.value.as_u64())
            .and_then(|bytes| u32::try_from(bytes).ok())
            .unwrap_or(0);
        let laid = self.laid_out(name, fields, reflected_bytes)?;

        match self.structs.get(name) {
            Some(already) if *already != laid => Err(Error::StructDiffers { name: name.clone() }),
            Some(_) => Ok(()),

            None => {
                self.structs.insert(name.clone(), laid);

                Ok(())
            }
        }
    }
}

enum Bound {
    Descriptor(Binding),
    PushConstants { bytes: u32 },
    Specialized,
}

fn bound(
    parameter: &Parameter,
    slots: &BTreeSet<Slot>,
    gathering: &mut Gathering<'_>,
) -> Result<Option<Bound>> {
    let Some(slot) = &parameter.binding else {
        return Ok(None);
    };

    if slot.kind == SPECIALIZATION_CONSTANT {
        return Ok(Some(Bound::Specialized));
    }

    let (shape, count) = match &parameter.shape {
        Type::Array {
            element_count: 0,
            element_type,
            ..
        } => (&**element_type, Count::Unbounded),
        Type::Array {
            element_count,
            element_type,
            ..
        } => (&**element_type, Count::Many(*element_count)),
        shape => (shape, Count::One),
    };

    let written = |access: &Option<String>| access.as_deref() == Some(READ_AND_WRITTEN);
    let kind = match shape {
        Type::ConstantBuffer { element_type } => {
            gathering.gathered(element_type)?;

            if slot.kind == PUSH_CONSTANTS {
                let bytes = match &**element_type {
                    Type::Struct { name, .. } => {
                        gathering.structs.get(name).map_or(0, |laid| laid.bytes)
                    }

                    _ => return Ok(None),
                };

                return Ok(Some(Bound::PushConstants { bytes }));
            }

            Kind::UniformBuffer
        }

        Type::Resource {
            base_shape,
            access,
            combined,
            result_type,
        } => match base_shape.as_str() {
            "structuredBuffer" => {
                if let Some(element) = result_type {
                    gathering.gathered(element)?;
                }

                Kind::StorageBuffer {
                    written: written(access),
                }
            }

            "byteAddressBuffer" => Kind::StorageBuffer {
                written: written(access),
            },
            "accelerationStructure" => Kind::AccelerationStructure,
            texture if texture.starts_with("texture") && written(access) => Kind::StorageImage,
            texture if texture.starts_with("texture") && *combined => Kind::CombinedImageSampler,
            texture if texture.starts_with("texture") => Kind::SampledImage,
            _ => return Ok(None),
        },
        Type::SamplerState => Kind::Sampler,
        _ => return Ok(None),
    };

    Ok((slot.kind == DESCRIPTOR).then(|| {
        Bound::Descriptor(Binding {
            name: parameter.name.clone(),
            set: slot.space,
            binding: slot.index,
            kind,
            count,
            used: slots.contains(&Slot {
                set: slot.space,
                binding: slot.index,
            }),
        })
    }))
}

impl Program {
    pub(crate) fn read(
        name: &str,
        spirv: Vec<u32>,
        entry_points: Vec<EntryPoint>,
        slots: &BTreeSet<Slot>,
        reflection: &Reflection,
        structs: &mut Structs,
    ) -> Result<Self> {
        let entries = entry_points
            .into_iter()
            .map(
                |entry| match Stage::of_execution_model(entry.model, entry.group) {
                    Some(stage) => Ok(Entry {
                        name: entry.name,
                        stage,
                    }),
                    None => Err(Error::StageNotKnown {
                        program: name.to_owned(),
                        name: entry.name,
                        model: entry.model,
                    }),
                },
            )
            .collect::<Result<Vec<_>>>()?;

        let mut gathering = Gathering { structs };
        let mut bindings = Vec::new();
        let mut push_constant_bytes = 0;

        for parameter in &reflection.parameters {
            match bound(parameter, slots, &mut gathering)? {
                Some(Bound::Descriptor(binding)) => bindings.push(binding),
                Some(Bound::PushConstants { bytes }) => push_constant_bytes = bytes,
                Some(Bound::Specialized) => {}

                None => {
                    return Err(Error::ParameterNotUnderstood {
                        program: name.to_owned(),
                        name: parameter.name.clone(),
                    });
                }
            }
        }

        bindings.sort_by_key(|binding| (binding.set, binding.binding));

        Ok(Self {
            name: name.to_owned(),
            spirv,
            entries,
            bindings,
            push_constant_bytes,
        })
    }
}
