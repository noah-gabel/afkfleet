// How the page asks for bytes: the request Tauri's own `invoke` makes on Windows, a POST to
// http://ipc.localhost/<command>, answered with raw bytes (`tauri::ipc::Response`).

/** In the real app no command of ours answers: scripts/webview.mjs puts the bytes here first. */
const given = globalThis as { s3given?: Map<string, ArrayBuffer> };

export async function bytes(command: string): Promise<ArrayBuffer> {
  const known = given.s3given?.get(command);
  if (known !== undefined) {
    return known;
  }
  const answer = await fetch(`http://ipc.localhost/${command}`, { method: "POST" });
  if (!answer.ok) {
    throw new Error(`${command}: ${answer.status}`);
  }
  return answer.arrayBuffer();
}
