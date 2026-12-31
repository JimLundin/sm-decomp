const width = 600;
const height = 150;
const none = 0;
const one = 1;
const gap = 2;
const february = 2;
const century = 400;
const hundred = 100;
const leap = 4;
const yearLength = 365;
const eraLength = 146_097;
const monthDays = 153;
const monthShift = 9;
const months = 12;
const half = 2;
const fifth = 5;

interface Point {
  readonly date: string;
  readonly value: number;
}

interface Bar {
  readonly date: string;
  readonly height: number;
  readonly left: number;
  readonly top: number;
  readonly value: number;
  readonly width: number;
}

const dayOf = (date: string): number => {
  const [year = none, month = one, day = one] = date.split("-").map(Number);
  const shifted = month > february ? year : year - one;
  const era = Math.floor(shifted / century);
  const yearOfEra = shifted - era * century;
  const dayOfYear =
    Math.floor((monthDays * ((month + monthShift) % months) + half) / fifth) + day - one;
  const dayOfEra =
    yearOfEra * yearLength +
    Math.floor(yearOfEra / leap) -
    Math.floor(yearOfEra / hundred) +
    dayOfYear;
  return era * eraLength + dayOfEra;
};

const days = (from: string, to: string): number => dayOf(to) - dayOf(from);

const peak = (points: ReadonlyArray<Point>): number =>
  Math.max(none, ...points.map((point) => point.value));

const tall = (value: number, most: number): number =>
  most > none ? Math.round((height * value) / most) : none;

const across = (date: string, first: string, span: number): number =>
  span > none ? Math.round((width * days(first, date)) / span) : none;

const steps = (points: ReadonlyArray<Point>, until: string): string => {
  const [start] = points;
  if (start === undefined) {
    return "";
  }
  const span = days(start.date, until);
  const most = peak(points);
  const moves = points.map(
    (point) => `H${across(point.date, start.date, span)}V${height - tall(point.value, most)}`,
  );
  return `M0,${height}${moves.join("")}H${width}`;
};

const bars = (points: ReadonlyArray<Point>): ReadonlyArray<Bar> => {
  const [start] = points;
  const end = points.at(-one);
  if (start === undefined || end === undefined) {
    return [];
  }
  const slots = days(start.date, end.date) + one;
  const most = peak(points);
  return points.map((point) => ({
    date: point.date,
    height: tall(point.value, most),
    left: Math.round((width * days(start.date, point.date)) / slots),
    top: height - tall(point.value, most),
    value: point.value,
    width: Math.max(Math.round(width / slots) - gap, one),
  }));
};

export type { Bar };
export { bars, height, peak, steps, width };
