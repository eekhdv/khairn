import { fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import { ContextCardPanel } from "./ContextCardPanel";

describe("ContextCardPanel", () => {
  it("returns null when idle or when cards lack citations", () => {
    const { container } = render(
      <ContextCardPanel
        cards={[
          {
            id: "ungrounded",
            meetingId: "m-1",
            title: "No Cite",
            summary: "Should stay hidden",
            citations: [],
            pinned: false,
            dismissed: false,
            createdAtMs: 1,
          },
        ]}
        onDismiss={vi.fn()}
        onPin={vi.fn()}
      />,
    );

    expect(container.firstChild).toBeNull();
  });

  it("supports keyboard-expandable citations, pinning with matching label, and dismissing cards", () => {
    const onPin = vi.fn();
    const onDismiss = vi.fn();
    render(
      <ContextCardPanel
        cards={[
          {
            id: "c-1",
            meetingId: "m-1",
            title: "SLA Brief",
            summary: "99.9% uptime SLA",
            citations: [
              {
                id: "cit-1",
                sourceKind: "knowledgeChunk",
                sourceId: "chk-1",
                span: "L1-L2",
                quoteExcerpt: "99.9% uptime guaranteed annually",
              },
            ],
            pinned: false,
            dismissed: false,
            createdAtMs: 10,
          },
        ]}
        onPin={onPin}
        onDismiss={onDismiss}
      />,
    );

    expect(screen.getByText("SLA Brief")).toBeInTheDocument();
    const chip = screen.getByRole("button", { name: /L1-L2/ });
    expect(chip).toHaveAttribute("aria-expanded", "false");
    fireEvent.click(chip);
    expect(chip).toHaveAttribute("aria-expanded", "true");
    expect(screen.getByText("99.9% uptime guaranteed annually")).toBeInTheDocument();

    const pinBtn = screen.getByRole("button", { name: "Pin" });
    expect(pinBtn).toHaveAttribute("aria-pressed", "false");
    fireEvent.click(pinBtn);
    expect(onPin).toHaveBeenCalledWith("c-1", true);

    fireEvent.click(screen.getByRole("button", { name: "Dismiss card" }));
    expect(onDismiss).toHaveBeenCalledWith("c-1");
  });
});
