#[derive(Debug)]
enum StartFault {
    UnsupportedPowerOn,
}

const fn main() -> Result<(), StartFault> {
    Err(StartFault::UnsupportedPowerOn)
}
