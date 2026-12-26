import { callIpc, subscribeIpc } from "./client";
import type { ContextCard } from "./types";

export async function listContextCards(meetingId: string): Promise<ContextCard[]> {
  return callIpc<ContextCard[]>("context_list_cards", { input: { meetingId } }, () => []);
}

export async function dismissContextCard(cardId: string): Promise<{ dismissed: boolean }> {
  return callIpc<{ dismissed: boolean }>(
    "context_dismiss_card",
    { input: { cardId } },
    () => ({ dismissed: true }),
  );
}

export async function pinContextCard(
  cardId: string,
  pinned: boolean,
): Promise<ContextCard | null> {
  return callIpc<ContextCard | null>(
    "context_pin_card",
    { input: { cardId, pinned } },
    () => null,
  );
}

export function onContextCard(
  handler: (payload: { meetingId: string; card: ContextCard }) => void,
) {
  return subscribeIpc("khairn://context/card", handler);
}
