mod observations;
pub(super) mod scoped;
pub(super) use observations::actual;

use super::played::rows::Rows;
use super::result::Outcome;
use oracle_record::FrameRecord;

#[derive(Clone, Copy)]
pub(super) struct ReceivingCut<'a> {
    pub(super) previous: &'a FrameRecord,
    pub(super) current: &'a FrameRecord,
    pub(super) cut: u64,
}

pub(super) fn check_receiving(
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
