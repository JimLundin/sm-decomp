use enum_map::{Enum, EnumMap};
use serde::{Deserialize, Serialize};

use crate::ControllerButton;

pub const MARK_BYTES: usize = 12;

pub const MAP_BYTES: usize = 256;

#[macro_export]
macro_rules! fixed_length {
    ($name:ident, $value:ty, $vec:literal, $len:ident, $doc:literal) => {
        #[doc = $doc]
        #[derive(Clone, Debug, PartialEq, Eq, ::serde::Serialize, ::serde::Deserialize)]
        #[serde(try_from = $vec, into = $vec)]
        pub struct $name(Vec<$value>);

        impl $name {
            #[must_use]
            pub fn new(values: Vec<$value>) -> Option<Self> {
                if values.len() == $len {
                    Some(Self(values))
                } else {
                    None
                }
            }

            #[must_use]
            pub fn zeroed() -> Self {
                Self(vec![0; $len])
            }

            #[must_use]
            pub fn as_slice(&self) -> &[$value] {
                &self.0
            }

            pub fn as_mut_slice(&mut self) -> &mut [$value] {
                &mut self.0
            }
        }

        impl TryFrom<Vec<$value>> for $name {
            type Error = &'static str;

            fn try_from(values: Vec<$value>) -> Result<Self, Self::Error> {
                Self::new(values).ok_or(concat!(stringify!($name), " has the wrong length"))
            }
        }

        impl From<$name> for Vec<$value> {
            fn from(run: $name) -> Self {
                run.0
            }
        }
    };
}

fixed_length!(
    ExploredCells,
    u8,
    "Vec<u8>",
    MAP_BYTES,
    "One area's explored cells, the saved grid: 256 bytes, each covering eight cells. Zeroed, \
     it is blank."
);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompletionMark(pub [u8; MARK_BYTES]);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OpaqueValue {
    Byte(u8),
    Word(u16),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, Serialize, Deserialize)]
pub enum Control {
    Shoot,
    Jump,
    Run,
    ItemCancel,
    ItemSelect,
    AimUp,
    AimDown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Binding {
    Button(ControllerButton),
    Unrecognized(OpaqueValue),
}

pub type ControlBindings = EnumMap<Control, Binding>;

#[must_use]
pub fn default_controls() -> ControlBindings {
    EnumMap::from_fn(|control| match control {
        Control::Shoot => Binding::Button(ControllerButton::X),
        Control::Jump => Binding::Button(ControllerButton::A),
        Control::Run => Binding::Button(ControllerButton::B),
        Control::ItemCancel => Binding::Button(ControllerButton::Y),
        Control::ItemSelect => Binding::Button(ControllerButton::Select),
        Control::AimDown => Binding::Button(ControllerButton::L),
        Control::AimUp => Binding::Button(ControllerButton::R),
    })
}
