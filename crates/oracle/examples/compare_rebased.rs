use oracle_record::cache::Cache;
use oracle_record::lock::{Frame, Lock, RowId};
use oracle_record::{FrameRecord, codec, lsnes};
use std::error::Error;
use std::io::Write as _;
use std::path::Path;

fn open(root: &Path, id: &str) -> Result<Cache, Box<dyn Error>> {
    let lock = Lock::read(&root.join("lsnes.toml"))?;
    let row = lock.row(&RowId(id.to_owned())).ok_or("missing row")?;
    Ok(Cache::open(&root.join("cache"), row)?)
}

fn compare(
    expected: &FrameRecord,
    mut actual: FrameRecord,
    id: &str,
) -> Result<(), Box<dyn Error>> {
    actual.index = expected.index;
    let (mut a, mut b) = (Vec::new(), Vec::new());
    codec::encode(expected, &mut a)?;
    codec::encode(&actual, &mut b)?;
    if a != b {
        let mut fields = Vec::new();
        macro_rules! check {
            ($($field:ident),+ $(,)?) => {
                $(if expected.$field != actual.$field {
                    fields.push(stringify!($field));
                })+
            };
        }
        check!(
            video_frame,
            pad,
            cut,
            joypad_reads,
            wait_entry,
            scan,
            cpu,
            wram,
            vram,
            cgram,
            oam,
            sram,
            ppu,
            apu_log,
            hits,
        );
        return Err(format!(
            "{id} original cut {} differs: {}",
            expected.index,
            fields.join(", ")
        )
        .into());
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [
        full_path,
        short_path,
        start_frame,
        predecessor,
        control,
        candidate,
        watch_list,
        options @ ..,
    ] = args.as_slice()
    else {
        return Err("compare_rebased FULL SHORT START PREDECESSOR CONTROL CANDIDATE WATCH".into());
    };
    let short_candidate = match options {
        [] => Some(candidate.as_str()),
        [flag, row] if flag == "--short-candidate" => Some(row.as_str()),
        [flag] if flag == "--stock-only" => None,
        _ => return Err("expected --short-candidate ROW or --stock-only".into()),
    };
    let full = Path::new(full_path);
    let short = Path::new(short_path);
    let start: u64 = start_frame.parse()?;
    let watch = watch_list
        .split(',')
        .map(|pc| u32::from_str_radix(pc, 16))
        .collect::<Result<Vec<_>, _>>()?;
    let mut base = open(full, control)?;
    let mut branch = open(full, candidate)?;
    for cache in [&base, &branch] {
        if cache.watched() != watch || cache.recorder() != base.recorder() {
            return Err("original watch coverage or recorder differs".into());
        }
    }
    for (a, b) in base
        .records()
        .zip(branch.records())
        .take(usize::try_from(start)?)
    {
        compare(&a?.1, b?.1, "common prefix")?;
    }
    let before = Frame(start.checked_sub(1).ok_or("no predecessor cut")?);
    let mut previous = base.record(before)?;
    previous.hits.clear();
    let mut raw = lsnes::blank();
    lsnes::decode(&std::fs::read(predecessor)?, &mut raw).map_err(|error| error.to_string())?;
    compare(&previous, raw, "native predecessor")?;

    let rows = std::iter::once((control.as_str(), control.as_str()))
        .chain(short_candidate.map(|row| (candidate.as_str(), row)));
    for (id, short_id) in rows {
        let mut expected = open(full, id)?;
        let mut actual = open(short, short_id)?;
        if expected.watched() != actual.watched() || expected.recorder() != actual.recorder() {
            return Err(format!("{id} resumed watch coverage or recorder differs").into());
        }
        let count = actual.entries().len();
        if start
            .checked_add(u64::try_from(count)?)
            .ok_or("frame count overflow")?
            > u64::try_from(expected.entries().len())?
        {
            return Err(format!("{id} resumes beyond the original recording").into());
        }
        for (a, b) in expected
            .records()
            .skip(usize::try_from(start)?)
            .zip(actual.records())
        {
            compare(&a?.1, b?.1, id)?;
        }
        writeln!(
            std::io::stdout().lock(),
            "{id}: {count} resumed records and watch traces match"
        )?;
    }
    Ok(())
}
