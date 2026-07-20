import { getCurrentWindow } from "@tauri-apps/api/window";

type TauriWindow = ReturnType<typeof getCurrentWindow>;

function currentWindow(): TauriWindow | undefined {
  try {
    return getCurrentWindow();
  } catch {
    return undefined;
  }
}

function runWindowAction(action: (window: TauriWindow) => Promise<void>) {
  const window = currentWindow();

  if (!window) {
    return;
  }

  void action(window).catch(() => {});
}

export function minimiseWindow() {
  runWindowAction((window) => window.minimize());
}

export function toggleMaximiseWindow() {
  runWindowAction((window) => window.toggleMaximize());
}

export function closeWindow() {
  runWindowAction((window) => window.close());
}

export function showWindow() {
  runWindowAction((window) => window.show());
}
