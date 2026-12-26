import { callIpc, subscribeIpc } from "./client";
import type { Citation, IpcError, QaScope } from "./types";

export async function askQa(input: {
  requestId: string;
  meetingId?: string;
  question: string;
  scope: QaScope;
}): Promise<{ requestId: string }> {
  return callIpc<{ requestId: string }>("qa_ask", { input }, () => ({
    requestId: input.requestId,
  }));
}

export async function cancelQa(requestId: string): Promise<{ cancelled: boolean }> {
  return callIpc<{ cancelled: boolean }>("qa_cancel", { input: { requestId } }, () => ({
    cancelled: true,
  }));
}

export function onQaToken(handler: (payload: { requestId: string; delta: string }) => void) {
  return subscribeIpc("khairn://qa/token", handler);
}

export function onQaComplete(
  handler: (payload: {
    requestId: string;
    answer: string;
    citations: Citation[];
    grounded: boolean;
  }) => void,
) {
  return subscribeIpc("khairn://qa/complete", handler);
}

export function onQaError(handler: (payload: { requestId: string; error: IpcError }) => void) {
  return subscribeIpc("khairn://qa/error", handler);
}
