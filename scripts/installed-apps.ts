import { existsSync } from "node:fs";
import { join } from "node:path";

// A renamed bundle must still pass checks against every installed predecessor.
export function installedApps(
  directory: string,
  exists: (path: string) => boolean = existsSync,
) {
  return ["WhisperPace.app", "Heman Whisper.app"]
    .map((name) => join(directory, name))
    .filter(exists);
}
