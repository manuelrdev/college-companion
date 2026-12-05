import { spawnSync } from "node:child_process";
const result = spawnSync(
  "pnpm",
  [
    "tauri",
    "icon",
    "assets/branding/college-companion.svg",
    "--output",
    "src-tauri/icons",
  ],
  { stdio: "inherit" },
);
process.exit(result.status ?? 1);
