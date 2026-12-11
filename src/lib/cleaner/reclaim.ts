export interface CleanItem {
  id: string;
  bytes: number;
  selected: boolean;
  risk: "Safe" | "Caution" | "Advanced";
  blocked?: boolean;
}

export function reclaim(items: CleanItem[]) {
  const on = items.filter((i) => i.selected && !i.blocked);
  return {
    bytes: on.reduce((s, i) => s + i.bytes, 0),
    count: on.length,
    includesAdvanced: on.some((i) => i.risk === "Advanced"),
  };
}
