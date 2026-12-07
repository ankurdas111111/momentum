import { useEffect, useState } from "react";
import { useApp } from "../../app/nav";
import { Segmented } from "../../components/Display";
import "./analytics.css";
import { Overview } from "./Overview";
import { WeeklyReview } from "./WeeklyReview";

type Tab = "overview" | "review";
const TABS: { value: Tab; label: string }[] = [
  { value: "overview", label: "Overview" },
  { value: "review", label: "Weekly review" },
];

export default function AnalyticsPage() {
  const { params } = useApp();
  const [tab, setTab] = useState<Tab>(params.tab === "review" ? "review" : "overview");
  useEffect(() => {
    if (params.tab === "review") setTab("review");
    else if (params.tab === "overview") setTab("overview");
  }, [params.tab]);

  return (
    <>
      <header className="page-head">
        <div>
          <h1 className="page-title">Analytics</h1>
          <p className="page-sub">How your plan is going: strong areas, what needs attention, and where your time goes. Nothing here is a grade.</p>
        </div>
        <Segmented label="Analytics view" value={tab} options={TABS} onChange={setTab} />
      </header>
      {tab === "overview" ? <Overview /> : <WeeklyReview />}
    </>
  );
}
