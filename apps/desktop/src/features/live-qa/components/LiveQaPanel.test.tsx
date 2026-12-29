import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { LiveQaPanel } from "./LiveQaPanel";

describe("LiveQaPanel", () => {
  it("switches scope and submits questions locally", () => {
    const onAsk = vi.fn();
    render(
      <LiveQaPanel
        activeAnswer={null}
        onAsk={onAsk}
        onCancel={vi.fn()}
        onClose={vi.fn()}
      />,
    );

    fireEvent.click(screen.getByRole("button", { name: "Knowledge" }));
    fireEvent.change(screen.getByLabelText("Ask a question"), {
      target: { value: "What is the SLA?" },
    });
    fireEvent.click(screen.getByRole("button", { name: "Ask" }));

    expect(onAsk).toHaveBeenCalledWith("What is the SLA?", "knowledgeBase");
  });

  it("renders grounded citations and ungrounded fallback clearly", () => {
    const { rerender } = render(
      <LiveQaPanel
        activeAnswer={{
          requestId: "req-1",
          answer: "Target uptime is 99.9%.",
          grounded: true,
          citations: [
            {
              id: "cit-1",
              sourceKind: "knowledgeChunk",
              sourceId: "chk-1",
              span: "L2-L3",
              quoteExcerpt: "99.9% uptime",
            },
          ],
        }}
        onAsk={vi.fn()}
        onCancel={vi.fn()}
        onClose={vi.fn()}
      />,
    );

    expect(screen.getByText("Target uptime is 99.9%.")).toBeInTheDocument();
    const chip = screen.getByRole("button", { name: /L2-L3/ });
    fireEvent.click(chip);
    expect(screen.getByText("99.9% uptime")).toBeInTheDocument();

    const onCancel = vi.fn();
    rerender(
      <LiveQaPanel
        activeAnswer={{
          requestId: "req-2",
          answer: "Not found in the current transcript or linked sources.",
          grounded: false,
          citations: [],
        }}
        isLoading={true}
        onAsk={vi.fn()}
        onCancel={onCancel}
        onClose={vi.fn()}
      />,
    );

    expect(
      screen.getByText("Not found in the current transcript or linked sources."),
    ).toBeInTheDocument();
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(onCancel).toHaveBeenCalledTimes(1);
  });
});
