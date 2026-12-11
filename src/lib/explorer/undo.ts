export interface UndoEntry {
  label: string;
  run: () => Promise<unknown>;
}

const stack: UndoEntry[] = [];

export function pushUndo(e: UndoEntry): void {
  stack.push(e);
  if (stack.length > 50) stack.shift();
}

export const undoDepth = (): number => stack.length;
export const clearUndo = (): void => void (stack.length = 0);

/** Runs the newest inverse. A failed undo is dropped so it cannot block the ones below it. */
export async function undoLast(): Promise<string> {
  const e = stack.pop();
  if (!e) return "Nothing to undo";
  await e.run();
  return `Undid: ${e.label}`;
}
