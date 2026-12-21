import type { ReactElement } from "react";

const milestone = "Ceres acceptance criteria";
const board = "Project board";
const ceres = "Ceres replay";
const app = "Playable app";
const checks = "Test selection and timing";
const quality = "Rust quality";
const landing = "Landing Site entry";

export const ProjectLinks = (): ReactElement => (
  <nav>
    <a href="https://github.com/JimLundin/sm-decomp/issues/1381">{milestone}</a>
    <a href="https://github.com/JimLundin/sm-decomp/issues/1631">{ceres}</a>
    <a href="https://github.com/JimLundin/sm-decomp/issues/1632">{app}</a>
    <a href="https://github.com/JimLundin/sm-decomp/issues/1633">{checks}</a>
    <a href="https://github.com/JimLundin/sm-decomp/issues/1634">{quality}</a>
    <a href="https://github.com/JimLundin/sm-decomp/issues/1652">{landing}</a>
    <a href="https://github.com/users/JimLundin/projects/1">{board}</a>
  </nav>
);
