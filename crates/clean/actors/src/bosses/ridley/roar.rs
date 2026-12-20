use enum_map::Enum;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Enum, serde::Serialize, serde::Deserialize)]
pub enum RidleyLook {
    Rest,
    Open,
    Wide,
    TakeOff1,
    TakeOff2,
}
