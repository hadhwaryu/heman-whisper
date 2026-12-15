import { Channel, invoke } from "@tauri-apps/api/core";

const events = new EventTarget();
const channel = new Channel<[string, string]>(([name, json]) => {
  events.dispatchEvent(new CustomEvent(name, { detail: JSON.parse(json) }));
});
const ready = invoke<void>("subscribe_overlay", { channel });

export async function listen<T>(
  name: string,
  handler: (event: { payload: T }) => void,
) {
  const receive = (event: Event) =>
    handler({ payload: (event as CustomEvent<T>).detail });
  events.addEventListener(name, receive);
  await ready;
  return () => events.removeEventListener(name, receive);
}
