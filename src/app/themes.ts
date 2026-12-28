import type { Settings } from "../core/model";

/** Six of Sorty's themes, in the short form Jack uses: surface, text, main colour, frame. HackOS has its
 * own colour for buttons, because its main colour is red, and a red button means deleting. */
type Colors = [surface: string, text: string, main: string, frame: string, button?: string];
export const THEMES: Record<string, { name: string; dark: Colors; light: Colors }> = {
  hackos: { name: "HackOS", dark: ["#232a35", "#f5f7fa", "#ff8a9b", "#161b23", "#f5f7fa"], light: ["#ffffff", "#1f2d3d", "#c8213c", "#f1f3f7", "#1f2d3d"] },
  fjord: { name: "Fjord", dark: ["#21292e", "#ebf5fc", "#6cc3ef", "#131b1f"], light: ["#f9fcff", "#141c20", "#046c93", "#e8f2f8"] },
  graphite: { name: "Graphite", dark: ["#26282b", "#f1f3f8", "#f1f3f8", "#18191c"], light: ["#fbfcfd", "#191b1d", "#191b1d", "#eef0f4"] },
  titanium: { name: "Titanium", dark: ["#292725", "#f5f3f0", "#d6d0c9", "#171614"], light: ["#fcfcfa", "#1c1a18", "#413c36", "#e0ddda"] },
  harbor: { name: "Harbor", dark: ["#23282e", "#f7fafe", "#a0cbfd", "#0a1725"], light: ["#f9fcff", "#090e13", "#104375", "#dfedfc"] },
  matcha: { name: "Matcha", dark: ["#272922", "#f2f5ec", "#a5c47e", "#191e11"], light: ["#fbfcf9", "#1a1b15", "#526e2a", "#dfe8c3"] },
  "night-shift": { name: "Night Shift", dark: ["#1e1a16", "#f8f2ed", "#e7aa5b", "#0e0906"], light: ["#fdfbf9", "#1e1a16", "#875808", "#efe3d3"] },
};

const parts = (hex: string) => [1, 3, 5].map((at) => Number.parseInt(hex.slice(at, at + 2), 16));
/** `amount` of the first colour, the rest of the second. */
export function mix(one: string, two: string, amount: number): string {
  const other = parts(two);
  return `#${parts(one).map((value, i) => Math.round(value * amount + other[i]! * (1 - amount)).toString(16).padStart(2, "0")).join("")}`;
}
export function contrast(one: string, two: string): number {
  const light = (hex: string) => {
    const [r, g, b] = parts(hex).map((v) => (v / 255 <= 0.04045 ? v / 255 / 12.92 : ((v / 255 + 0.055) / 1.055) ** 2.4));
    return 0.2126 * r! + 0.7152 * g! + 0.0722 * b!;
  };
  const [high, low] = [light(one), light(two)].sort((a, b) => b - a);
  return (high! + 0.05) / (low! + 0.05);
}

/** Every colour that depends on the theme. styles/tokens.css has the rest. */
export function colorsOf(theme: string, dark: boolean): Record<string, string> {
  const chosen = THEMES[theme] ?? THEMES.fjord!;
  const [surface, text, main, frame, button = main] = dark ? chosen.dark : chosen.light;
  return {
    canvas: frame, surface, text, accent: main, primary: button,
    raised: mix(surface, "#ffffff", dark ? 0.95 : 0.2),
    "text-2": mix(text, surface, dark ? 0.82 : 0.84),
    "control-line": mix(text, surface, dark ? 0.52 : 0.66),
    "on-primary": contrast("#ffffff", button) > contrast("#10131a", button) ? "#ffffff" : "#10131a",
    glow: mix(main, frame, dark ? 0.16 : 0.1),
  };
}

export function applyLook(settings: Settings, os: string, systemDark: boolean) {
  const dark = settings.mode === "system" ? systemDark : settings.mode === "dark";
  const root = document.documentElement;
  root.dataset.theme = dark ? "dark" : "light";
  // Blur is slow on the old graphics hardware that Linux often runs on.
  root.dataset.surface = settings.surface === "auto" ? (os === "windows" ? "glass" : "solid") : settings.surface;
  for (const [name, color] of Object.entries(colorsOf(settings.theme, dark))) root.style.setProperty(`--${name}`, color);
}
