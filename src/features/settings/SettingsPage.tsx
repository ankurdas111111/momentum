import { useEffect, useState } from "react";
import { useApp } from "../../app/nav";
import { ErrorState, PageSkeleton } from "../../components/Display";
import { AboutSection } from "./AboutSection";
import { AppearanceSection } from "./AppearanceSection";
import { DataSection } from "./DataSection";
import { ProfileSection } from "./ProfileSection";
import { RemindersSection } from "./RemindersSection";
import { ScheduleSection } from "./ScheduleSection";
import "./settings.css";
import { SyncSection } from "./SyncSection";
import { usePrefsDraft } from "./usePrefsDraft";

const SECTIONS = [
  { id: "profile", label: "Profile & capacity" },
  { id: "schedule", label: "Schedule template" },
  { id: "reminders", label: "Reminders" },
  { id: "appearance", label: "Appearance & behaviour" },
  { id: "sync", label: "Sync" },
  { id: "data", label: "Data" },
  { id: "about", label: "About" },
] as const;

type SectionId = (typeof SECTIONS)[number]["id"];
const isSection = (v: string | undefined): v is SectionId => SECTIONS.some((s) => s.id === v);

export default function SettingsPage() {
  const { params } = useApp();
  const [section, setSection] = useState<SectionId>(isSection(params.tab) ? params.tab : "profile");
  useEffect(() => {
    if (isSection(params.tab)) setSection(params.tab);
  }, [params.tab]);

  // Preferences are loaded once here so an unsaved draft survives switching sections.
  const pd = usePrefsDraft();
  const needsPrefs = section === "profile" || section === "reminders" || section === "appearance" || section === "sync";

  const body = () => {
    if (needsPrefs) {
      if (!pd.prefs) return pd.query.error ? <ErrorState error={pd.query.error} onRetry={pd.query.reload} /> : <PageSkeleton />;
      const prefs = pd.prefs;
      if (section === "profile") return <ProfileSection pd={pd} prefs={prefs} />;
      if (section === "reminders") return <RemindersSection pd={pd} prefs={prefs} />;
      if (section === "appearance") return <AppearanceSection pd={pd} prefs={prefs} />;
      return <SyncSection pd={pd} prefs={prefs} />;
    }
    if (section === "schedule") return <ScheduleSection />;
    if (section === "data") return <DataSection />;
    return <AboutSection />;
  };

  return (
    <>
      <header className="page-head">
        <div>
          <h1 className="page-title">Settings</h1>
          <p className="page-sub">Make Momentum fit your week. Nothing here changes your progress.</p>
        </div>
      </header>
      <div className="settings-layout">
        <nav className="settings-nav" aria-label="Settings sections">
          {SECTIONS.map((s) => (
            <button key={s.id} type="button" className="nav-item" aria-current={section === s.id ? "page" : undefined} onClick={() => setSection(s.id)}>
              {s.label}
              {pd.dirty && section !== s.id && (s.id === "profile" || s.id === "reminders") && <span className="nav-badge">unsaved</span>}
            </button>
          ))}
        </nav>
        <div>{body()}</div>
      </div>
    </>
  );
}
