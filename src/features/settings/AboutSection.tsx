import { ErrorState, PageSkeleton } from "../../components/Display";
import { api } from "../../lib/api";
import { useQuery } from "../../lib/store";
import { SectionShell } from "./SectionShell";

export function AboutSection() {
  const { data: info, error, reload } = useQuery(() => api.getAppInfo());
  if (error && !info) return <ErrorState error={error} onRetry={reload} />;
  if (!info) return <PageSkeleton />;
  return (
    <SectionShell title="About Momentum" description="Your preparation tracker. Local first, honest about progress.">
      <div className="panel settings-card">
        <dl className="kv">
          <dt>Version</dt>
          <dd className="num">{info.version}</dd>
          <dt>Platform</dt>
          <dd>{info.platform}</dd>
          <dt>Database schema</dt>
          <dd className="num">{info.schemaVersion}</dd>
          <dt>Data folder</dt>
          <dd className="selectable">{info.dataDir}</dd>
          <dt>Launch at login</dt>
          <dd>{info.launchAtLogin ? "On" : "Off"}</dd>
        </dl>
      </div>
    </SectionShell>
  );
}
