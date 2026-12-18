use flow::modes::ModeEnd;
use serde::Deserialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub(super) enum Report {
    NoReport,
    #[serde(untagged)]
    End(ModeEnd),
}
