import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { LastMeetingPreviewCard, isRefusalSummary } from "./LastMeetingPreviewCard";

describe("LastMeetingPreviewCard", () => {
  it("displays usable summary snippet and opens meeting in History when clicked", () => {
    const onOpen = vi.fn();
    render(
      <LastMeetingPreviewCard
        meeting={{
          id: "m-prev",
          title: "Design Critique",
          state: "stopped",
          captureMode: "dual",
          startedAtMs: new Date(2026, 11, 29, 10, 47).getTime(),
          endedAtMs: new Date(2026, 11, 29, 10, 52).getTime(),
          audioRetained: true,
          segmentCount: 4,
          shorthandCount: 2,
          summary: "Confirmed launch timeline and pinned quick notes layout.",
        }}
        isSummarizing={false}
        onOpen={onOpen}
      />,
    );

    expect(screen.getByText("Last meeting")).toBeInTheDocument();
    expect(screen.getByText("View in History →")).toBeInTheDocument();
    expect(screen.getByText("Confirmed launch timeline and pinned quick notes layout.")).toBeInTheDocument();

    fireEvent.click(screen.getByRole("button", { name: /Design Critique/ }));
    expect(onOpen).toHaveBeenCalledWith("m-prev");
  });

  it("replaces short-clip empty or LLM refusal text with calm fallback copy", () => {
    expect(
      isRefusalSummary("The provided transcript contains only a greeting and nothing to summarize."),
    ).toBe(true);
    expect(isRefusalSummary("Agreed on pure neutral theme tokens.")).toBe(false);

    render(
      <LastMeetingPreviewCard
        meeting={{
          id: "m-short",
          title: "Meeting · Dec 29 at 11:44",
          state: "stopped",
          captureMode: "dual",
          startedAtMs: new Date(2026, 11, 29, 11, 44, 0).getTime(),
          endedAtMs: new Date(2026, 11, 29, 11, 44, 9).getTime(),
          audioRetained: true,
          segmentCount: 0,
          shorthandCount: 0,
          summary: "The provided transcript contains only a greeting.",
        }}
        onOpen={vi.fn()}
      />,
    );

    expect(screen.getByText("Short clip (9s) · No summary generated.")).toBeInTheDocument();
    expect(screen.queryByText(/The provided transcript/i)).not.toBeInTheDocument();
  });
});
