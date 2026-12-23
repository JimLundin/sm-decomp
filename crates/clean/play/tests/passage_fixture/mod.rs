use render::{Colour, PALETTE_SLOTS, Palette, Palettes};
use rooms::doors::{
    ColourGroup, ContentsProgress, EscapeContext, FrameOfPlay, Inputs, ItemVisibility,
    PassagePublication, PassageSounds, PassageTimer, PassageWork, RoomMusic,
};
use sound::{MusicHeard, MusicReply, MusicWaiting};

const SILENT_MUSIC: MusicReply = MusicReply {
    waiting: MusicWaiting::Ready,
    set: None,
    track: MusicHeard::Silence,
};
const NO_ROOM_MUSIC: RoomMusic = RoomMusic {
    set: None,
    track: None,
};
const NO_DOOR_TOUCH: FrameOfPlay<'static> = FrameOfPlay {
    reached: &[],
    door_cells: &[],
    here_dark: ItemVisibility::Visible,
};

pub(crate) const fn quiet_passage_inputs(
    turn_ready: PassageWork,
    publishes: PassagePublication,
    contents: ContentsProgress,
) -> Inputs<'static> {
    Inputs {
        play: NO_DOOR_TOUCH,
        turn_ready,
        publishes,
        contents,
        sounds_sent: PassageSounds::Sent,
        timer_running: PassageTimer::Dormant,
        doorway: None,
        groups: [ColourGroup::Other; PALETTE_SLOTS],
        music_reply: &SILENT_MUSIC,
        room_music: &NO_ROOM_MUSIC,
        escape: EscapeContext::NoEscape,
    }
}

pub(crate) const fn dark_palettes() -> Palettes {
    Palettes {
        current: Palette([Colour::BLACK; PALETTE_SLOTS]),
        target: Palette([Colour::BLACK; PALETTE_SLOTS]),
    }
}
