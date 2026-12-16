import { existsSync } from "node:fs";
import { join } from "node:path";

export function installedApps(
  directory: string,
  exists: (path: string) => boolean = existsSync,
) {
  const app = join(directory, "WhisperPace.app");
  return exists(app) ? [app] : [];
}
