// Light, dark, or whatever the system uses.
import { isTauri } from "./api";

export type ThemeChoice = "system" | "light" | "dark";

const media = window.matchMedia("(prefers-color-scheme: dark)");

function saved(): ThemeChoice {
  try {
    const v = localStorage.getItem("theme");
    return v === "light" || v === "dark" ? v : "system";
  } catch {
    return "system";
  }
}

class Theme {
  choice = $state<ThemeChoice>(saved());
  systemDark = $state(media.matches);
  readonly dark = $derived(this.choice === "system" ? this.systemDark : this.choice === "dark");
}

export const theme = new Theme();

function paint() {
  document.documentElement.dataset.theme = theme.dark ? "dark" : "light";
}

/** Keep the native title bar and file dialogs in step with the page. */
async function paintWindow() {
  if (!isTauri) return;
  try {
    const { getCurrentWindow } = await import("@tauri-apps/api/window");
    await getCurrentWindow().setTheme(theme.choice === "system" ? null : theme.choice);
  } catch (e) {
    console.error(e);
  }
}

export function setTheme(choice: ThemeChoice) {
  theme.choice = choice;
  try {
    localStorage.setItem("theme", choice);
  } catch {
    /* private mode */
  }
  paint();
  paintWindow();
}

media.addEventListener("change", (e) => {
  theme.systemDark = e.matches;
  paint();
});

paint();
if (theme.choice !== "system") paintWindow();
