mod observations;
pub(crate) mod scoped;
pub(crate) use observations::actual;

use super::played::rows::Rows;
use super::result::Outcome;
use oracle_record::FrameRecord;

#[derive(Clone, Copy)]
pub(crate) struct ReceivingCut<'a> {
    pub(crate) previous: &'a FrameRecord,
    pub(crate) current: &'a FrameRecord,
    pub(crate) cut: u64,
}

pub(crate) fn check_receiving(
    production: &game::production::Production,
    receiving: ReceivingCut<'_>,
    graphics: &data::assets::landing_site::Graphics,
    rows: &mut Rows<'_>,
) -> Result<(), Outcome> {
    super::compared(
        receiving.cut,
        &observations::native(receiving, graphics, rows)?.fields,
        &actual(production, receiving.cut)?,
    )
}
