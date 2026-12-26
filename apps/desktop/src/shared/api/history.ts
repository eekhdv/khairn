import { callIpc } from "./client";
import type { MeetingSearchHit } from "./types";

export async function searchHistory(
  query: string,
  limit = 20,
): Promise<MeetingSearchHit[]> {
  return callIpc<MeetingSearchHit[]>(
    "history_search",
    { input: { query, limit } },
    () => [],
  );
}
