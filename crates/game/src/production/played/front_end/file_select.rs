//! File select (screens-file-select), from the frame end after the title hands on to it until
//! the options menu begins.

use super::{Fault, FileSelect, Screen, Sound, Stepped};
use screens_file_select::{Beginning, FrameOfWork, FrameReport, Rules, SaveMemory, Unsupported};
use types::file_select::FileSelectState;
use types::title::TitleState;

/// A frame end as the title runs: file select's first where the title has handed on to it,
/// none where the title plays it. The title's last finished frame ended its frame of work.
pub(super) fn begin_after_title(
    title: TitleState,
    work: types::FrameEnd,
    rules: Rules,
    save: &impl SaveMemory,
) -> Option<Stepped> {
    match screens_file_select::begin_after_title(&title, work, save, &rules) {
        Beginning::TitleStillOn => None,
        Beginning::Begun { state, reports } => Some(stepped(state, &reports, FrameOfWork::Ends)),
    }
}

/// One frame end of file select, its slots asked of save memory's owner.
pub(super) fn step(
    file_select: FileSelect,
    work: types::FrameEnd,
    rules: Rules,
    save: &impl SaveMemory,
) -> Result<Stepped, Fault> {
    let mut menu = file_select.menu;
    let reports = screens_file_select::frame_end(&mut menu, work, save, &rules)
        .map_err(|Unsupported(way)| Fault::FileSelectLeft(way))?;
    Ok(stepped(menu, &reports, file_select.frame))
}

/// The screen after a frame end of file select, which left `menu` and reported `reports`, one
/// for each finished frame, oldest first, after a frame of work that `before` went on or ended.
///
/// A finished frame begins a new frame of work, and draws, where the frame of work before it
/// ended: the one of the frame end's earlier finished frame, or for its first, the last of an
/// earlier frame end. A frame end with no frame finished leaves that as it was.
fn stepped(menu: FileSelectState, reports: &[FrameReport], before: FrameOfWork) -> Stepped {
    let mut frame = before;
    let mut finished: u16 = 0;
    let mut drawn: u16 = 0;
    for report in reports {
        finished = finished.wrapping_add(1);
        if frame == FrameOfWork::Ends {
            drawn = drawn.wrapping_add(1);
        }
        frame = report.frame;
    }
    Stepped {
        screen: Screen::FileSelect(FileSelect { menu, frame }),
        finished,
        drawn,
        sounds: reports
            .iter()
            .flat_map(|report| report.sounds.iter().copied())
            .map(Sound::FileSelect)
            .collect(),
    }
}
