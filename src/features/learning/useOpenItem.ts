import { useCallback, useEffect, useState } from "react";
import { useApp } from "../../app/nav";

/** Which item's drawer is open. Starts open when the page was reached with an `itemId` hint. */
export function useOpenItem() {
  const { params } = useApp();
  const [openId, setOpenId] = useState<string | null>(params.itemId ?? null);
  useEffect(() => {
    if (params.itemId) setOpenId(params.itemId);
  }, [params.itemId]);
  const open = useCallback((id: string) => setOpenId(id), []);
  // Stable identity matters: the drawer's focus handling re-runs when onClose changes.
  const close = useCallback(() => setOpenId(null), []);
  return { openId, open, close };
}
