use serde::Deserialize;

#[derive(Deserialize)]
#[serde(try_from = "String")]
pub(crate) enum Source {
    Constructed,
    Recorded,
    Oracle,
}

impl TryFrom<String> for Source {
    type Error = String;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        match text.as_str() {
            "constructed" => Ok(Self::Constructed),
            "recorded" => Ok(Self::Recorded),
            "oracle" => Ok(Self::Oracle),
            _ => match text
                .split_once(':')
                .filter(|&(route, cut)| is_recorded_cut(route, cut))
            {
                Some(_) => Ok(Self::Recorded),
                None => Err(String::from("unknown vector source")),
            },
        }
    }
}

fn is_recorded_cut(route: &str, cut: &str) -> bool {
    (route.starts_with("chain-") || route == "rS1") && cut.parse::<u32>().is_ok()
}
