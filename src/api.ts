import {
  previewActivate,
  previewAdd,
  previewRefresh,
  previewRemove,
  previewConceal,
  previewLaunch,
  previewPin,
  previewPlace,
  previewReveal,
  previewSetAnnouncements,
  previewSetAutoHide,
  previewSetDemo,
  previewSetDock,
  previewSnapshot,
} from "./preview";
import type { Dock, FloatEdge, NewAccount, Snapshot } from "./types";

export interface Actions {
  setDock(dock: Dock): Promise<void>;
  setAutoHide(enabled: boolean): Promise<void>;
  pinFloat(edge: FloatEdge, along: number): Promise<void>;
  place(x: number, y: number): Promise<void>;
  reveal(): Promise<void>;
  conceal(): Promise<void>;
  dragBar(): Promise<void>;
  refresh(): Promise<void>;
  activate(id: string): Promise<void>;
  add(account: NewAccount): Promise<void>;
  remove(id: string): Promise<void>;
  setDemo(enabled: boolean): Promise<void>;
  setAnnouncements(enabled: boolean): Promise<void>;
  hide(): Promise<void>;
  togglePanel(): Promise<void>;
}

export type ShellView = "bar" | "panel" | "both";

export interface Session {
  snapshot: Snapshot;
  actions: Actions;
  preview: boolean;
  view: ShellView;
  shellError: string | null;
  subscribe(listener: (snapshot: Snapshot) => void): void;
}

export async function connect(): Promise<Session> {
  if (inTauri()) return connectTauri();
  return connectPreview(null);
}

function panelShown(): boolean {
  const panel = document.querySelector(".panel-frame");
  return Boolean(panel && !panel.hasAttribute("hidden"));
}

function connectPreview(shellError: string | null): Session {
  let snapshot = previewSnapshot();
  const listeners = new Set<(snapshot: Snapshot) => void>();
  const publish = (next: Snapshot) => {
    snapshot = next;
    listeners.forEach((listener) => listener(snapshot));
  };
  const run = (work: () => Snapshot) => {
    publish(work());
  };
  // Stands in for launching the desktop app again.
  window.addEventListener("leeway:launch", () => run(previewLaunch));
  return {
    get snapshot() {
      return snapshot;
    },
    preview: true,
    view: previewView(),
    shellError,
    actions: {
      async setDock(dock) {
        const open = panelShown();
        run(() => {
          previewSetDock(dock);
          if (open) previewReveal();
          return previewSnapshot();
        });
      },
      async setAutoHide(enabled) {
        const open = panelShown();
        run(() => {
          previewSetAutoHide(enabled);
          if (open) previewReveal();
          return previewSnapshot();
        });
      },
      async pinFloat(edge, along) {
        run(() => previewPin(edge, along));
      },
      async place(x, y) {
        run(() => previewPlace(x, y));
      },
      async reveal() {
        document.body.dataset.revealed = "true";
        previewReveal();
      },
      async conceal() {
        document.body.dataset.revealed = "false";
        previewConceal();
      },
      async dragBar() {
        return;
      },
      async refresh() {
        run(() => previewRefresh());
      },
      async activate(id) {
        run(() => previewActivate(id));
      },
      async add(account) {
        run(() => previewAdd(account));
      },
      async remove(id) {
        run(() => previewRemove(id));
      },
      async setDemo(enabled) {
        run(() => previewSetDemo(enabled));
      },
      async setAnnouncements(enabled) {
        run(() => previewSetAnnouncements(enabled));
      },
      async hide() {
        document.body.dataset.revealed = "false";
        previewConceal();
      },
      async togglePanel() {
        if (document.body.dataset.revealed === "true") {
          document.body.dataset.revealed = "false";
          previewConceal();
        } else {
          document.body.dataset.revealed = "true";
          previewReveal();
        }
      },
    },
    subscribe(listener) {
      listeners.add(listener);
    },
  };
}

let windowIntent: Promise<void> = Promise.resolve();
let wantedOpen = false;
let waiting = 0;

/** Show the page's own open or close at once. When the last one lands, `settle` reads the real state back. */
function queueWindow(open: boolean, run: () => Promise<unknown>, settle: () => Promise<void>): void {
  document.body.dataset.revealed = open ? "true" : "false";
  wantedOpen = open;
  waiting += 1;
  windowIntent = windowIntent
    .then(async () => {
      if (wantedOpen === open) await run();
    })
    .catch(() => undefined)
    .then(async () => {
      waiting -= 1;
      if (waiting === 0) await settle();
    })
    .catch(() => undefined);
}

async function connectTauri(): Promise<Session> {
  try {
    const { invoke } = await import("@tauri-apps/api/core");
    const { listen } = await import("@tauri-apps/api/event");
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    let latest: Snapshot | null = null;
    const listeners = new Set<(snapshot: Snapshot) => void>();
    const publish = (next: Snapshot) => {
      if (latest && next.revision < latest.revision) return;
      // An open or close still on its way to the window outranks what the window said before it.
      latest = waiting > 0 ? { ...next, revealed: wantedOpen } : next;
      const current = latest;
      listeners.forEach((listener) => listener(current));
    };
    // Listen before the first read, so a change in between is not lost.
    await listen<Snapshot>("snapshot", (event) => publish(event.payload));
    const first = await invoke<Snapshot>("snapshot");
    publish(first);
    const settle = async () => publish(await invoke<Snapshot>("snapshot"));
    const call = async (command: string, args?: Record<string, unknown>) => {
      publish(await invoke<Snapshot>(command, args));
    };
    const label = getCurrentWindow().label;
    const view: ShellView = label === "bar" || label === "panel" ? label : "both";
    return {
      get snapshot() {
        return latest ?? first;
      },
      preview: false,
      view,
      shellError: null,
      actions: {
        setDock: (dock) => call("set_dock", { dock: dock === "top" ? "taskbar" : dock }),
        setAutoHide: (enabled) => call("set_auto_hide", { enabled }),
        pinFloat: (edge, along) => call("pin_float", { edge, along }),
        async place(x, y) {
          await invoke("place_dot", { x, y });
        },
        async reveal() {
          queueWindow(true, () => invoke<boolean>("reveal_bar"), settle);
        },
        async conceal() {
          queueWindow(false, () => invoke<boolean>("conceal_bar"), settle);
        },
        async dragBar() {
          const { getCurrentWindow } = await import("@tauri-apps/api/window");
          await getCurrentWindow().startDragging();
        },
        refresh: () => call("refresh_now"),
        activate: (id) => call("activate_account", { id }),
        add: (account) => call("add_account", { account }),
        remove: (id) => call("remove_account", { id }),
        setDemo: (enabled) => call("set_demo_mode", { enabled }),
        setAnnouncements: (enabled) => call("set_announcements", { enabled }),
        async hide() {
          queueWindow(false, () => invoke("hide_panel"), settle);
        },
        async togglePanel() {
          await invoke("toggle_panel");
        },
      },
      subscribe(listener) {
        listeners.add(listener);
      },
    };
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);
    return connectPreview(message);
  }
}

function inTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

function previewView(): ShellView {
  const value = new URLSearchParams(window.location.search).get("view");
  if (value === "bar" || value === "panel") return value;
  return "both";
}
