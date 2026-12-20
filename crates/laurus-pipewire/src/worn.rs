use std::collections::{BTreeMap, BTreeSet};

use pipewire::spa::{
    pod::{Pod, Value, deserialize::PodDeserializer},
    sys,
    utils::dict::DictRef,
};

const FORM: &str = "device.form-factor";
const ICON: &str = "device.icon-name";
const DEVICE: &str = "device.id";
const SEAT_ON_THE_DEVICE: &str = "card.profile.device";
const KIND_OF_PORT: &str = "port.type";

const WORN: [&str; 3] = ["headphone", "headphones", "headset"];
const ICONS_OF_WORN: [&str; 2] = ["audio-headphones", "audio-headset"];
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Outlet {
    pub device: u32,
    pub seat: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Route {
    pub seat: i32,
    pub is_worn: bool,
}

#[derive(Debug, Default)]
pub struct Devices {
    worn: BTreeSet<u32>,
    routes: BTreeMap<Outlet, bool>,
}

pub fn says_it_is_worn(props: Option<&DictRef>) -> bool {
    let said = |key: &str| props.and_then(|props| props.get(key));

    said(FORM).is_some_and(|form| WORN.contains(&form))
        || said(ICON).is_some_and(|icon| ICONS_OF_WORN.iter().any(|worn| icon.starts_with(worn)))
}

impl Outlet {
    pub fn of(props: Option<&DictRef>) -> Option<Self> {
        let props = props?;

        Some(Self {
            device: props.get(DEVICE)?.parse().ok()?,
            seat: props.get(SEAT_ON_THE_DEVICE)?.parse().ok()?,
        })
    }
}

impl Devices {
    pub fn is(&mut self, device: u32, is_worn: bool) {
        if is_worn {
            self.worn.insert(device);
        } else {
            self.worn.remove(&device);
        }
    }

    pub fn goes_by(&mut self, device: u32, route: Route) {
        self.routes.insert(
            Outlet {
                device,
                seat: route.seat,
            },
            route.is_worn,
        );
    }

    pub fn is_gone(&mut self, device: u32) {
        self.worn.remove(&device);
        self.routes.retain(|outlet, _| outlet.device != device);
    }

    pub fn end_on_a_head(&self, outlet: Outlet) -> bool {
        self.worn.contains(&outlet.device) || self.routes.get(&outlet) == Some(&true)
    }
}

impl Route {
    pub fn read(param: &Pod) -> Option<Self> {
        let (_, value) = PodDeserializer::deserialize_any_from(param.as_bytes()).ok()?;
        let Value::Object(route) = value else {
            return None;
        };
        let said = |key: u32| {
            route
                .properties
                .iter()
                .find(|property| property.key == key)
                .map(|property| &property.value)
        };

        let Some(Value::Int(seat)) = said(sys::SPA_PARAM_ROUTE_device) else {
            return None;
        };
        let is_worn = match said(sys::SPA_PARAM_ROUTE_info) {
            Some(Value::Struct(told)) => told.windows(2).any(|pair| {
                matches!(
                    pair,
                    [Value::String(key), Value::String(kind)]
                        if key == KIND_OF_PORT && WORN.contains(&kind.as_str())
                )
            }),
            _ => false,
        };

        Some(Self {
            seat: *seat,
            is_worn,
        })
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use pipewire::{
        properties::properties,
        spa::{
            pod::{Object, Pod, Property, PropertyFlags, Value, serialize::PodSerializer},
            sys,
            utils::Id,
        },
    };

    use super::{Devices, Outlet, Route, says_it_is_worn};

    fn property(key: u32, value: Value) -> Property {
        Property {
            key,
            flags: PropertyFlags::empty(),
            value,
        }
    }

    fn written(value: &Value) -> Vec<u8> {
        PodSerializer::serialize(Cursor::new(Vec::new()), value)
            .expect("a pod")
            .0
            .into_inner()
    }

    fn a_route_by(kind: &str) -> Vec<u8> {
        let told = [
            "device.icon_name",
            "port.type",
            "port.type",
            kind,
            "route.hw-mute",
            "true",
        ];
        let info = [Value::Int(3)]
            .into_iter()
            .chain(told.map(|text| Value::String(text.to_owned())))
            .collect();

        written(&Value::Object(Object {
            type_: sys::SPA_TYPE_OBJECT_ParamRoute,
            id: sys::SPA_PARAM_Route,
            properties: vec![
                property(sys::SPA_PARAM_ROUTE_index, Value::Int(4)),
                property(
                    sys::SPA_PARAM_ROUTE_direction,
                    Value::Id(Id(sys::SPA_DIRECTION_OUTPUT)),
                ),
                property(sys::SPA_PARAM_ROUTE_device, Value::Int(13)),
                property(sys::SPA_PARAM_ROUTE_info, Value::Struct(info)),
            ],
        }))
    }

    fn read(bytes: &[u8]) -> Option<Route> {
        Route::read(Pod::from_bytes(bytes)?)
    }

    #[test]
    fn what_is_worn_is_known_by_what_it_says_it_is() {
        for (key, said, is_worn) in [
            ("device.form-factor", "headphone", true),
            ("device.form-factor", "headset", true),
            ("device.form-factor", "hands-free", false),
            ("device.form-factor", "speaker", false),
            ("device.icon-name", "audio-headphones-bluetooth", true),
            ("device.icon-name", "audio-headset-analog-usb", true),
            ("device.icon-name", "audio-card-analog-usb", false),
            ("node.description", "headphones", false),
        ] {
            let props = properties! { key => said };

            assert_eq!(says_it_is_worn(Some(props.dict())), is_worn, "{key} {said}");
        }

        assert!(!says_it_is_worn(None));
    }

    #[test]
    fn a_socket_headphones_are_put_in_is_known_by_the_route_it_takes() {
        let outlet = Outlet {
            device: 57,
            seat: 13,
        };
        let props = properties! { "device.id" => "57", "card.profile.device" => "13" };

        assert_eq!(Outlet::of(Some(props.dict())), Some(outlet));

        let mut devices = Devices::default();

        assert!(!devices.end_on_a_head(outlet));

        for (kind, is_worn) in [
            ("headphones", true),
            ("line", false),
            ("headset", true),
            ("speaker", false),
            ("headphones", true),
        ] {
            let route = read(&a_route_by(kind)).expect("a route");

            assert_eq!(route, Route { seat: 13, is_worn });

            devices.goes_by(57, route);

            assert_eq!(devices.end_on_a_head(outlet), is_worn, "{kind}");
            assert!(!devices.end_on_a_head(Outlet { seat: 4, ..outlet }));
        }

        devices.is_gone(57);

        assert!(!devices.end_on_a_head(outlet));
    }

    #[test]
    fn a_headset_that_calls_its_socket_a_speaker_is_still_worn() {
        let outlet = Outlet {
            device: 57,
            seat: 13,
        };
        let mut devices = Devices::default();

        devices.is(57, true);
        devices.goes_by(57, read(&a_route_by("speaker")).expect("a route"));

        assert!(devices.end_on_a_head(outlet));
    }

    #[test]
    fn a_route_that_makes_no_sense_is_none() {
        let without_a_seat = Value::Object(Object {
            type_: sys::SPA_TYPE_OBJECT_ParamRoute,
            id: sys::SPA_PARAM_Route,
            properties: vec![property(sys::SPA_PARAM_ROUTE_index, Value::Int(4))],
        });

        assert_eq!(read(&written(&without_a_seat)), None);
        assert_eq!(read(&written(&Value::Int(13))), None);
    }
}
