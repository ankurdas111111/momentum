import { useEffect, useMemo, useRef, useState } from "react";
import { Button } from "../../components/Button";
import { ErrorState, PageSkeleton, Segmented } from "../../components/Display";
import { Dialog } from "../../components/Dialog";
import { ChoiceCards, Field, Select, TextArea, TextInput } from "../../components/Form";
import { api } from "../../lib/api";
import { minutes } from "../../lib/format";
import { useAction, useQuery } from "../../lib/store";
import type { CapstoneStatus, StudySetup, StudySetupView, TopicProgress } from "../../lib/types";
import { PlanUpload } from "./PlanUpload";
import "./setup.css";

export type SetupSection = "plan" | "dsa" | "java" | "capstone";

const TOPIC_OPTIONS: { value: TopicProgress; label: string }[] = [
  { value: "todo", label: "To learn" },
  { value: "learning", label: "Learning" },
  { value: "known", label: "Know it" },
];
const CAPSTONE_MINUTES = [0, 15, 20, 30, 45, 60];

/** "Where am I?" form: DSA sheet position, Java topics already known, and the capstone project. */
export function PlanSetupDialog({ onClose, section }: { onClose: () => void; section?: SetupSection }) {
  const { data, error, reload } = useQuery(() => api.getStudySetup());
  if (data) return <SetupForm view={data} onClose={onClose} section={section} />;
  // The button must always open something (review 2026-12-08: a slow or failed load did nothing).
  return (
    <Dialog title="Set up your plan" onClose={onClose} wide>
      {error ? <ErrorState error={error} onRetry={reload} /> : <PageSkeleton />}
    </Dialog>
  );
}

function SetupForm({ view, onClose, section }: { view: StudySetupView; onClose: () => void; section?: SetupSection }) {
  const { run, busy } = useAction();
  const [setup, setSetup] = useState<StudySetup>(view.setup);
  const [topics, setTopics] = useState<Record<string, TopicProgress>>(() => Object.fromEntries(view.javaTopics.map((t) => [t.id, t.state])));
  const custom = view.setup.capstoneStatus === "custom";
  const [features, setFeatures] = useState(custom ? view.capstoneFeatures.join("\n") : "");
  const [capMinutes, setCapMinutes] = useState(view.capstoneNightMinutes);
  const sectionRef = useRef<HTMLElement | null>(null);
  useEffect(() => {
    sectionRef.current?.scrollIntoView({ block: "start" });
  }, []);
  const ref = (s: SetupSection) => (s === section ? (el: HTMLElement | null) => void (sectionRef.current = el) : undefined);
  const patch = (p: Partial<StudySetup>) => setSetup((s) => ({ ...s, ...p }));

  const groups = useMemo(() => {
    const out = new Map<string, typeof view.javaTopics>();
    for (const t of view.javaTopics) out.set(t.group, [...(out.get(t.group) ?? []), t]);
    return [...out.entries()];
  }, [view.javaTopics]);

  const featureList = features.split("\n").map((f) => f.trim()).filter(Boolean);
  const problem =
    setup.capstoneStatus === "custom" && !setup.capstoneName.trim()
      ? "Give your capstone project a name."
      : setup.capstoneStatus === "custom" && featureList.length === 0
        ? "List at least one capstone feature, one per line."
        : null;
  const firstTodo = view.javaTopics.find((t) => topics[t.id] !== "known");
  const fromBlock = view.nightFocusMinutes + view.capstoneNightMinutes;

  const save = async (close: () => void) => {
    const r = await run(
      () =>
        api.saveStudySetup({
          setup,
          javaTopics: view.javaTopics.flatMap((t) => {
            const state = topics[t.id] ?? t.state;
            return state === t.state ? [] : [{ id: t.id, state }];
          }),
          capstoneFeatures: setup.capstoneStatus === "custom" ? featureList : [],
          capstoneNightMinutes: capMinutes,
        }),
      "Saved. Today's plan now follows your setup.",
    );
    if (r) close();
  };

  return (
    <Dialog
      wide
      title="Set up your plan"
      description="Tell Momentum where you are. Today's plan updates when you save; tasks you have started or finished stay as they are."
      onClose={onClose}
      footer={(close) => (
        <>
          {problem && <span className="small setup-problem">{problem}</span>}
          <Button onClick={close}>Cancel</Button>
          <Button variant="primary" icon="check" disabled={busy || !!problem} onClick={() => save(close)}>
            Save and update today
          </Button>
        </>
      )}
    >
      <div className="setup">
        <div ref={ref("plan")}>
          <PlanUpload />
        </div>
        <section className="setup-section" ref={ref("dsa")} aria-labelledby="setup-dsa">
          <h3 id="setup-dsa">DSA</h3>
          <p className="muted small">Momentum keeps time for DSA but never chooses the question. You pick it from your sheet.</p>
          <div className="form-grid">
            <Field label="Question source">
              {(id) => <TextInput id={id} value={setup.dsaSource} maxLength={80} onChange={(e) => patch({ dsaSource: e.target.value })} />}
            </Field>
            <Field label="Where you are now" hint="Optional, e.g. 'Step 3.2, arrays medium'. You can update it each time you complete a DSA task.">
              {(id) => <TextInput id={id} value={setup.dsaPosition} maxLength={200} onChange={(e) => patch({ dsaPosition: e.target.value })} />}
            </Field>
          </div>
        </section>

        <section className="setup-section" ref={ref("java")} aria-labelledby="setup-java">
          <h3 id="setup-java">Java topics</h3>
          <p className="muted small">
            Mark what you already know. Your plan starts at the first topic you don't know, and moves on only when you say so after a session, so a fast or slow
            pace both work.
            {firstTodo && (
              <>
                {" "}
                Next up: <strong>{firstTodo.title}</strong>.
              </>
            )}
          </p>
          {groups.map(([group, list]) => (
            <div key={group} className="topic-group">
              <div className="topic-group-title xs">{group}</div>
              {list.map((t) => (
                <div key={t.id} className="topic-row">
                  <span className="grow">{t.title}</span>
                  <Segmented<TopicProgress>
                    label={t.title}
                    value={topics[t.id] ?? t.state}
                    options={TOPIC_OPTIONS}
                    onChange={(v) => setTopics((s) => ({ ...s, [t.id]: v }))}
                  />
                </div>
              ))}
            </div>
          ))}
        </section>

        <section className="setup-section" ref={ref("capstone")} aria-labelledby="setup-capstone">
          <h3 id="setup-capstone">Capstone project</h3>
          <ChoiceCards<CapstoneStatus>
            name="capstone-status"
            legend="Which project will you build?"
            value={setup.capstoneStatus}
            onChange={(v) => patch({ capstoneStatus: v })}
            options={[
              { value: "undecided", label: "Not decided yet", hint: "Capstone time shows a reminder to decide instead of a feature." },
              {
                value: "suggested",
                label: "Suggested: Wallet and Payment Ledger",
                hint: `A Spring Boot money-movement service, ${view.suggestedCapstoneFeatures.length} features from wallets to observability.`,
              },
              { value: "custom", label: "My own project", hint: "Describe it and list its features. Your plan works through them in order." },
            ]}
          />
          {setup.capstoneStatus === "custom" && (
            <div className="stack" style={{ marginTop: 14 }}>
              <div className="form-grid">
                <Field label="Project name">
                  {(id) => <TextInput id={id} value={setup.capstoneName} maxLength={80} onChange={(e) => patch({ capstoneName: e.target.value })} />}
                </Field>
                <Field label="Tech stack" hint="Optional, e.g. Java 21, Spring Boot, Postgres, Redis.">
                  {(id) => <TextInput id={id} value={setup.capstoneStack} maxLength={120} onChange={(e) => patch({ capstoneStack: e.target.value })} />}
                </Field>
              </div>
              <Field label="What it does" hint="Optional. One or two sentences.">
                {(id) => <TextArea id={id} rows={2} value={setup.capstoneSummary} maxLength={400} onChange={(e) => patch({ capstoneSummary: e.target.value })} />}
              </Field>
              <Field label="Features, one per line, in the order you'll build them" hint={`${featureList.length} of 30 features. Features you've already worked on are kept.`}>
                {(id) => (
                  <TextArea
                    id={id}
                    rows={6}
                    value={features}
                    placeholder={"Create short link\nRedirect with click tracking\nRate limiting\nAnalytics API"}
                    onChange={(e) => setFeatures(e.target.value)}
                  />
                )}
              </Field>
            </div>
          )}
          <div style={{ marginTop: 14, maxWidth: 360 }}>
            <Field
              label="Capstone time each night"
              hint={
                fromBlock > 0
                  ? `Taken from your night Java/LLD block (${minutes(fromBlock)} → ${minutes(fromBlock - capMinutes)}), so the night total stays the same.`
                  : "Added to your night schedule."
              }
            >
              {(id) => (
                <Select
                  id={id}
                  value={String(capMinutes)}
                  onChange={(e) => setCapMinutes(Number(e.target.value))}
                  options={CAPSTONE_MINUTES.filter((m) => fromBlock === 0 || fromBlock - m >= 10 || m === view.capstoneNightMinutes).map((m) => ({
                    value: String(m),
                    label: m === 0 ? "None yet" : minutes(m),
                  }))}
                />
              )}
            </Field>
          </div>
        </section>
      </div>
    </Dialog>
  );
}
