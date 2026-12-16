from argparse import ArgumentParser
from pathlib import Path
from struct import unpack_from
from typing import NamedTuple

CAPTURE_CUTS = 33
CLOCK_BYTES = 128
CONTACT_INGRESS = 0x80914D
CONTACT_COMMON_ENTRY = 0x809155
SERVICE_DISPATCH = 0x828A00
SERVICE_END = 0x828A03
SERVICE_ENTRIES = (0x828A2C, 0x828A55, 0x828A6C, 0x828A7C, 0x828A90)
CONTACT_GROUP = 2


class Event(NamedTuple):
    cut: int
    pc: int
    accumulator: int
    v: int
    h: int
    words: tuple[int, ...]


class Clock(NamedTuple):
    odd_field: int
    ticks: int


class ContactOffer(NamedTuple):
    cut: int
    cue: int
    seed_tick: int
    prefetch: int
    execute: int
    service_id: int
    service_entry: int
    previous_service_id: int | None
    previous_service_end: int | None


class QualifiedTrace(NamedTuple):
    events: list[Event]
    times: list[int]
    offers: list[ContactOffer]


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def records(path: Path, width: int) -> list[bytes]:
    contents = path.read_bytes()
    require(len(contents) % width == 0, "partial capture record")
    return [contents[offset : offset + width] for offset in range(0, len(contents), width)]


def trace(path: Path) -> list[Event]:
    events = []
    for line in path.read_text().splitlines():
        cut, pc, a, _, _, _, _, v, h, _, _, *words = map(int, line.split())
        events.append(Event(cut, pc, a, v, h, tuple(words)))
    return events


def beam_ticks(field: int, v: int, h: int) -> int:
    return 1364 * v + h - 4 * (field and v > 240)


def phase(raw: bytes) -> Clock:
    require(unpack_from("<I", raw, 16)[0] == 21477272, "PPU clock frequency")
    require(unpack_from("<I", raw, 64 + 48)[0] == 24607104, "SMP clock frequency")
    interlace, field, v, h = unpack_from("<BBHH", raw, 40)
    require(interlace == 0 and field in (0, 1) and v <= 261 and h < 1364, "PPU clock layout")
    ppu_clock = unpack_from("<q", raw, 24)[0]
    return Clock(field, beam_ticks(field, v, h) - ppu_clock)


def elapsed(start: Clock, end: Clock) -> int:
    wrap = (357368 - 4 * start.odd_field) if start.odd_field != end.odd_field else 0
    return end.ticks - start.ticks + wrap


def contact_queue(context: bytes) -> tuple[int, ...]:
    first, past = context[CONTACT_GROUP], context[3 + CONTACT_GROUP]
    require(first < 16 and past < 16, "Contact FIFO cursor range")
    base = 19 + 16 * CONTACT_GROUP
    return tuple(context[base + (first + offset) % 16] for offset in range((past - first) % 16))


def contact_ready(context: bytes) -> bool:
    return context[6 + CONTACT_GROUP] == 0


def times_from_load(
    events: list[Event], clocks: list[Clock], boundaries: list[Clock]
) -> tuple[list[int], list[int]]:
    require(len(events) == len(clocks), "trace and clock record counts")
    require(len(boundaries) == CAPTURE_CUTS + 1, "loaded and cut boundary count")
    starts = [0]
    for first, second in zip(boundaries, boundaries[1:]):
        delta = elapsed(first, second)
        require(delta > 0, "cut boundary clock order")
        starts.append(starts[-1] + delta)
    times = []
    for event, clock in zip(events, clocks):
        require(0 <= event.cut < CAPTURE_CUTS, "trace cut range")
        offset = elapsed(boundaries[event.cut], clock)
        require(
            0 <= offset <= starts[event.cut + 1] - starts[event.cut],
            "trace timestamp outside cut",
        )
        require(
            clock.ticks == beam_ticks(clock.odd_field, event.v, event.h),
            "PPU clock and CPU beam differ",
        )
        times.append(starts[event.cut] + offset)
    require(times == sorted(times), "trace clock order")
    return starts, times


def contact_services(events: list[Event]) -> list[tuple[int, int]]:
    services = []
    for cut in range(CAPTURE_CUTS):
        sites = [
            index
            for index, event in enumerate(events)
            if event.cut == cut and event.pc in (SERVICE_DISPATCH, SERVICE_END)
        ]
        require(len(sites) == 6, "service dispatch count")
        for group, (dispatch, end) in enumerate(zip(sites[::2], sites[1::2])):
            require(
                events[dispatch].pc == SERVICE_DISPATCH and events[end].pc == SERVICE_END,
                "service dispatch and end order",
            )
            entries = [
                index for index in range(dispatch + 1, end) if events[index].pc in SERVICE_ENTRIES
            ]
            require(bool(entries), "service entry missing")
            if group == CONTACT_GROUP:
                services.append((entries[0], end))
    return services


def qualify(folder: Path) -> QualifiedTrace:
    events = trace(folder / "events.local.txt")
    clocks = [phase(raw) for raw in records(folder / "clocks.bin", CLOCK_BYTES)]
    contexts = records(folder / "queue.bin", 71)
    require(len(events) == len(contexts), "trace and FIFO record counts")
    loaded = (folder / "loaded-origin.bin").read_bytes()
    boundaries = [phase(loaded), *map(phase, records(folder / "boundary-clocks.bin", CLOCK_BYTES))]
    starts, times = times_from_load(events, clocks, boundaries)

    predecessor = (folder / "predecessor.bin").read_bytes()
    require(phase(predecessor) == boundaries[31], "cut-30 boundary clock")
    require(
        unpack_from("<HH", predecessor, CLOCK_BYTES + 68) == (0x0400, 0),
        "cut-30 held and pressed controls",
    )
    for seed in (loaded, predecessor):
        context = seed[CLOCK_BYTES : CLOCK_BYTES + 68]
        require(
            not contact_queue(context) and contact_ready(context),
            "seed Contact FIFO or progress",
        )

    offers = [index for index, event in enumerate(events) if event.pc == CONTACT_INGRESS]
    common = [index for index, event in enumerate(events) if event.pc == CONTACT_COMMON_ENTRY]
    exec_clocks = [phase(raw) for raw in records(folder / "offer-exec-clocks.bin", CLOCK_BYTES)]
    flags = [unpack_from("<HHH", raw) for raw in records(folder / "offer-flags.bin", 6)]
    require(
        len(offers) == len(common) == len(exec_clocks) == len(flags),
        "Contact ingress stream counts",
    )
    require([events[index].cut for index in offers] == [0, 10, 31], "Contact ingress cuts")
    services = contact_services(events)
    print(f"Qualified Linux clock against CPU beam at {len(events)} prefetch boundaries")
    print("Cut 30 holds Down with no newly pressed buttons")

    qualified = []
    for index, enqueue, exec_clock, (disabled, game_state, explosion) in zip(
        offers, common, exec_clocks, flags
    ):
        cut = events[index].cut
        exec_ticks = starts[cut] + elapsed(boundaries[cut], exec_clock)
        next_id, after = next(
            (identity, start) for identity, (start, _) in enumerate(services) if start > index
        )
        require(
            starts[cut] < times[index] and exec_ticks == times[index] + 2,
            "Contact prefetch and execute order",
        )
        require(
            events[after].cut == cut and exec_ticks < times[after],
            "next Contact service cut or order",
        )
        require(index < enqueue < after and events[enqueue].cut == cut, "Contact common entry order")
        cue = events[index].accumulator & 255
        require(
            events[enqueue].accumulator == (cue << 8) | 6,
            "Contact cue and six-cue allowance",
        )
        require(not any(enqueue < other < after for other in common), "intervening Contact offer")
        require(not contact_queue(contexts[index]), "Contact ingress FIFO")
        require(
            contact_queue(contexts[after]) == (cue,),
            "Contact service FIFO",
        )
        require(
            contact_ready(contexts[index]) and contact_ready(contexts[after]),
            "Contact ingress and service progress",
        )
        require(
            disabled == 0 and game_state < 0x28 and explosion & 0x8000 == 0,
            "Contact suppression flags",
        )
        print(
            f"Cut {cut}: predecessor {starts[cut]}, prefetch {times[index]}, "
            f"execute {exec_ticks}, service {times[after]}"
        )
        previous_id = previous_end = None
        if cut:
            require(next_id > 0, "preceding Contact service missing")
            previous_id = next_id - 1
            _, before = services[previous_id]
            require(
                before < index and events[before].cut == cut - 1 and times[before] <= starts[cut],
                "previous Contact service order",
            )
            previous_end = times[before]
            print(f"Cut {cut - 1}: previous Contact service end {previous_end}")
        else:
            require(next_id == 0, "Contact service before locked-load offer")
        qualified.append(
            ContactOffer(
                cut, cue, starts[cut], times[index], exec_ticks,
                next_id, times[after], previous_id, previous_end,
            )
        )
    return QualifiedTrace(events, times, qualified)


def main() -> None:
    parser = ArgumentParser()
    parser.add_argument("capture", type=Path)
    qualify(parser.parse_args().capture)


if __name__ == "__main__":
    main()
