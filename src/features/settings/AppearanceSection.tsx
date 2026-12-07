import { useEffect, useState } from "react";
import { ErrorState, Segmented } from "../../components/Display";
import { Check } from "../../components/Form";
import { api } from "../../lib/api";
import { useAction, useQuery } from "../../lib/store";
import type { Preferences, Theme } from "../../lib/types";
import { SectionShell } from "./SectionShell";
import type { PrefsDraft } from "./usePrefsDraft";

const THEMES: { value: Theme; label: string }[] = [
  { value: "system", label: "System" },
  { value: "light", label: "Light" },
  { value: "dark", label: "Dark" },
];

const TEXT_SIZES: { value: string; label: string }[] = [
  { value: "-1", label: "Smaller" },
  { value: "0", label: "Default" },
  { value: "2", label: "Large" },
  { value: "4", label: "Larger" },
];
const FONTS: { value: string; label: string }[] = [
  { value: "system", label: "System" },
  { value: "rounded", label: "Rounded" },
  { value: "serif", label: "Serif" },
];

export function AppearanceSection({ pd, prefs }: { pd: PrefsDraft; prefs: Preferences }) {
  const { data: info, error, reload } = useQuery(() => api.getAppInfo());
  const { run, busy } = useAction();
  const [launch, setLaunch] = useState(false);
  useEffect(() => {
    if (info) setLaunch(info.launchAtLogin);
  }, [info]);

  if (error && !info) return <ErrorState error={error} onRetry={reload} />;
  const trayAvailable = info?.trayAvailable ?? false;
  const trayName = /mac|darwin/i.test(info?.platform ?? "") ? "menu bar" : "system tray";

  return (
    <SectionShell title="Appearance & behaviour" description="These save as soon as you change them.">
      <div className="panel settings-card stack" style={{ gap: "var(--space-5)" }}>
        <div>
          <div className="field-label" style={{ marginBottom: 6 }}>
            Theme
          </div>
          <Segmented label="Theme" value={prefs.theme} options={THEMES} onChange={(theme) => void pd.saveNow((p) => ({ ...p, theme }))} />
        </div>
        <div>
          <div className="field-label" style={{ marginBottom: 6 }}>
            Text size
          </div>
          <Segmented
            label="Text size"
            value={String(prefs.textBump)}
            options={TEXT_SIZES}
            onChange={(v) => void pd.saveNow((p) => ({ ...p, textBump: Number(v) }))}
          />
        </div>
        <div>
          <div className="field-label" style={{ marginBottom: 6 }}>
            Font
          </div>
          <Segmented label="Font" value={prefs.font} options={FONTS} onChange={(font) => void pd.saveNow((p) => ({ ...p, font }))} />
          <p className="field-hint" style={{ marginTop: 6 }}>
            Rounded and Serif use the Mac's own fonts. On Windows, Rounded falls back to Segoe UI.
          </p>
        </div>
        <Check
          label="Celebrations"
          hint="Confetti when you earn a badge or milestone."
          checked={prefs.celebrations}
          onChange={(celebrations) => void pd.saveNow((p) => ({ ...p, celebrations }))}
        />
        <fieldset disabled={!trayAvailable}>
          <Check
            label={`Close to ${trayName}`}
            hint={
              trayAvailable
                ? "Closing the window keeps Momentum and its reminders running in the background."
                : "Not available here: this system has no tray or menu bar icon, so closing the window quits Momentum."
            }
            checked={trayAvailable && prefs.closeToTray}
            onChange={(closeToTray) => void pd.saveNow((p) => ({ ...p, closeToTray }))}
          />
        </fieldset>
        <Check
          label="Launch at login"
          hint="Starts Momentum when you sign in so reminders keep working after a restart."
          checked={launch}
          onChange={async (enabled) => {
            const r = await run(() => api.setLaunchAtLogin(enabled), enabled ? "Momentum will start at login." : "Launch at login is off.");
            if (r !== undefined) setLaunch(r);
          }}
        />
        {busy && <span className="sr-only" role="status">Saving</span>}
      </div>
    </SectionShell>
  );
}
