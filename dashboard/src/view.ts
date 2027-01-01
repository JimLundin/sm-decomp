const none = 0;
const one = 1;
const separator = "/";
const standard = "weighted";
const top = "All code";
const all = "#all";

interface View {
  readonly folder: string;
  readonly pick: string;
  readonly scale: string;
}
interface Crumb {
  readonly folder: string;
  readonly name: string;
}

const read = (hash: string): View => {
  const [path = "", query = ""] = hash.slice(one).split("?");
  const params = new URLSearchParams(query);
  return {
    folder: path.endsWith(separator) ? path : "",
    pick: params.get("pick") ?? "",
    scale: params.get("scale") ?? standard,
  };
};

const write = (view: View): string => {
  const chosen = [
    ...(view.scale === standard ? [] : [["scale", view.scale]]),
    ...(view.pick === "" ? [] : [["pick", view.pick]]),
  ];
  const query = new URLSearchParams(chosen).toString();
  if (query === "" && view.folder === "") {
    return all;
  }
  return `#${view.folder}${query === "" ? "" : `?${query}`}`;
};

const crumbs = (view: View): ReadonlyArray<Crumb> => {
  const names = view.folder.split(separator).slice(none, -one);
  return [
    { folder: "", name: top },
    ...names.map((name, index) => ({
      folder: `${names.slice(none, index + one).join(separator)}${separator}`,
      name,
    })),
  ];
};

export type { View };
export { crumbs, read, write };
