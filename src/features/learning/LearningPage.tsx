import { useState } from "react";
import { useApp } from "../../app/nav";
import { Button } from "../../components/Button";
import { Segmented } from "../../components/Display";
import type { ItemKind } from "../../lib/types";
import { AddItemDialog } from "./AddItemDialog";
import { ItemDrawer } from "./ItemDrawer";
import { JavaTab } from "./JavaTab";
import { LldTab } from "./LldTab";
import { SyntaxTab } from "./SyntaxTab";
import { useOpenItem } from "./useOpenItem";
import "./learning.css";
import { ReferenceNote } from "../../components/ReferenceNote";

type Tab = "java" | "lld" | "syntax";

const TABS: { value: Tab; label: string }[] = [
  { value: "java", label: "Java concepts" },
  { value: "lld", label: "LLD exercises" },
  { value: "syntax", label: "Syntax revision" },
];

const SUBTITLE: Record<Tab, string> = {
  java: "Concepts you can use and explain, with evidence at each independent stage.",
  lld: "Design exercises, from reading the solution to explaining it without notes.",
  syntax: "Short Java 17+ snippets to re-read before you write them from memory.",
};

const ADD: Record<Exclude<Tab, "syntax">, { kind: ItemKind; button: string; heading: string }> = {
  java: { kind: "java", button: "Add concept", heading: "Add a Java concept" },
  lld: { kind: "lld", button: "Add exercise", heading: "Add an LLD exercise" },
};

function initialTab(tab: string | undefined): Tab {
  return tab === "lld" || tab === "syntax" ? tab : "java";
}

export default function LearningPage() {
  const { params } = useApp();
  const [tab, setTab] = useState<Tab>(initialTab(params.tab));
  const [adding, setAdding] = useState(false);
  const { openId, open, close } = useOpenItem();
  const add = tab === "syntax" ? null : ADD[tab];

  return (
    <>
      <header className="page-head">
        <div>
          <h1 className="page-title">Java & LLD</h1>
          <p className="page-sub">{SUBTITLE[tab]}</p>
        </div>
        <div className="row">
          {add && (
            <Button variant="ghost" icon="plus" onClick={() => setAdding(true)}>
              {add.button}
            </Button>
          )}
          <Segmented label="Section" value={tab} options={TABS} onChange={setTab} />
        </div>
      </header>
      <ReferenceNote />

      {tab === "java" && <JavaTab onOpen={open} />}
      {tab === "lld" && <LldTab onOpen={open} />}
      {tab === "syntax" && <SyntaxTab />}

      {openId && <ItemDrawer itemId={openId} onClose={close} />}
      {adding && add && <AddItemDialog kind={add.kind} heading={add.heading} onCreated={(item) => open(item.id)} onClose={() => setAdding(false)} />}
    </>
  );
}
