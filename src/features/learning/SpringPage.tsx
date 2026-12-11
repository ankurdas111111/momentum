import { useState } from "react";
import { Button } from "../../components/Button";
import { Badge, EmptyState, ErrorState, LevelPips, PageSkeleton } from "../../components/Display";
import { Icon } from "../../components/Icon";
import { api } from "../../lib/api";
import { plural } from "../../lib/format";
import { useQuery } from "../../lib/store";
import { AddItemDialog } from "./AddItemDialog";
import { ClickableRow } from "./ClickableRow";
import { groupByMilestone } from "./group";
import { GroupedItems } from "./GroupedItems";
import { ItemDrawer } from "./ItemDrawer";
import { useOpenItem } from "./useOpenItem";
import "./learning.css";
import { ReferenceNote } from "../../components/ReferenceNote";

const STAGES = ["Not started", "Learning", "Implemented with assistance", "Implemented independently", "Tested", "Can explain in an interview"];

export default function SpringPage() {
  const items = useQuery(() => api.listItems(["spring"]));
  const roadmap = useQuery(() => api.getRoadmap());
  const [adding, setAdding] = useState(false);
  const { openId, open, close } = useOpenItem();
  const error = items.error ?? roadmap.error;

  let body;
  if (error && (!items.data || !roadmap.data)) {
    body = (
      <ErrorState
        error={error}
        onRetry={() => {
          items.reload();
          roadmap.reload();
        }}
      />
    );
  } else if (!items.data || !roadmap.data) {
    body = <PageSkeleton />;
  } else if (items.data.length === 0) {
    body = <EmptyState title="No Spring Boot topics yet">Add the first topic you want to build.</EmptyState>;
  } else {
    body = (
      <GroupedItems
        groups={groupByMilestone(items.data, roadmap.data)}
        renderRow={(it) => (
          <ClickableRow key={it.id} onOpen={() => open(it.id)}>
            <div className="item-main">
              <div className="item-title">{it.title}</div>
              {it.practicalTask && <div className="item-sub truncate">{it.practicalTask}</div>}
            </div>
            <div className="item-side">
              {it.links.length > 0 && (
                <Badge>
                  <Icon name="link" size={12} /> {plural(it.links.length, "link")}
                </Badge>
              )}
              <span className="item-stage">
                <span className="small">{it.stageLabel}</span>
                <LevelPips level={it.level} />
              </span>
            </div>
          </ClickableRow>
        )}
      />
    );
  }

  return (
    <>
      <header className="page-head">
        <div>
          <h1 className="page-title">Spring Boot</h1>
          <p className="page-sub">Build each topic in a small project and link the code. Tested and Explained are the stages that count.</p>
        </div>
        <Button variant="ghost" icon="plus" onClick={() => setAdding(true)}>
          Add topic
        </Button>
      </header>
      <ReferenceNote />

      <p className="small muted stage-chain">
        {STAGES.map((s, i) => (
          <span key={s}>
            {s}
            {i < STAGES.length - 1 && <span aria-hidden> → </span>}
            {i < STAGES.length - 1 && <span className="sr-only">, then </span>}
          </span>
        ))}
      </p>

      {body}

      {openId && <ItemDrawer itemId={openId} onClose={close} />}
      {adding && <AddItemDialog kind="spring" heading="Add a Spring Boot topic" onCreated={(item) => open(item.id)} onClose={() => setAdding(false)} />}
    </>
  );
}
