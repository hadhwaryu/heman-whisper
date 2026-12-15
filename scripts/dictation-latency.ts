// Synthetic fixture measurements in milliseconds. No transcript fields are used.
type Sample = {
  mode: string;
  state: string;
  listening: number;
  insertion: number | null;
};
function p95(values: number[]) {
  return (
    values.sort((a, b) => a - b)[Math.ceil(values.length * 0.95) - 1] ?? null
  );
}
export function summary(rows: Sample[]) {
  const groups = new Map<string, Sample[]>();
  for (const row of rows) {
    if (
      !["Light", "Smart"].includes(row.mode) ||
      !["cold", "warm"].includes(row.state) ||
      !Number.isFinite(row.listening) ||
      row.listening < 0 ||
      (row.insertion !== null &&
        (!Number.isFinite(row.insertion) || row.insertion < 0))
    )
      throw Error("Invalid timing sample");
    const key = row.state + " " + row.mode;
    if (!groups.has(key)) groups.set(key, []);
    groups.get(key)!.push(row);
  }
  return Object.fromEntries(
    [...groups].map(([name, batch]) => {
      const times = batch.flatMap((r) =>
        r.insertion === null ? [] : [r.insertion],
      );
      const latency = p95(times),
        listening = p95(batch.map((r) => r.listening));
      return [
        name,
        {
          count: batch.length,
          unconfirmed: batch.length - times.length,
          p95: latency,
          listening,
          pass:
            batch.length >= 30 &&
            times.length === batch.length &&
            listening !== null &&
            listening <= 150 &&
            latency !== null &&
            (batch[0].state === "cold" ||
              latency <= (batch[0].mode === "Light" ? 1000 : 2000)),
        },
      ];
    }),
  );
}
if (import.meta.main) {
  const result = summary(await Bun.file(Bun.argv[2]).json());
  console.log(JSON.stringify(result, null, 2));
  if (
    Object.keys(result).length !== 4 ||
    Object.values(result).some((row) => !row.pass)
  )
    process.exitCode = 1;
}
