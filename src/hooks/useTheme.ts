import { useEffect } from "react";
import type { Theme } from "../lib/types";

/** Applies light/dark. "system" follows the OS setting live (macOS and Windows both report it). */
export function useTheme(theme: Theme) {
  useEffect(() => {
    const media = window.matchMedia("(prefers-color-scheme: dark)");
    const apply = () => {
      const dark = theme === "dark" || (theme === "system" && media.matches);
      document.documentElement.dataset.theme = dark ? "dark" : "light";
    };
    apply();
    media.addEventListener("change", apply);
    return () => media.removeEventListener("change", apply);
  }, [theme]);
}

/** Text size (pixels added to every text token) and font family from Settings > Appearance. */
export function useTextPrefs(textBump: number, font: string) {
  useEffect(() => {
    const root = document.documentElement;
    root.style.setProperty("--text-bump", `${textBump}px`);
    if (font === "system") delete root.dataset.font;
    else root.dataset.font = font;
  }, [textBump, font]);
}
