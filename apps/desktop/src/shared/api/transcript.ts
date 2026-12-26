import { callIpc, subscribeIpc } from "./client";
import type { TranscriptSegment } from "./types";

export async function listTranscript(meetingId: string): Promise<TranscriptSegment[]> {
  return callIpc<TranscriptSegment[]>(
    "transcript_list",
    { input: { meetingId } },
    () => [],
  );
}

export function onTranscriptSegment(
  handler: (payload: { meetingId: string; segment: TranscriptSegment }) => void,
) {
  return subscribeIpc("khairn://transcript/segment", handler);
}
