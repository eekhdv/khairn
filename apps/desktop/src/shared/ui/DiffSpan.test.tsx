import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import { DiffSpan } from "./DiffSpan";

describe("DiffSpan", () => {
  it("highlights inserted AI tokens while keeping anchor text plain", () => {
    render(
      <DiffSpan
        ops={[
          { kind: "equal", text: "launch date" },
          { kind: "insert", text: " — June 15" },
        ]}
      />,
    );
    expect(screen.getByText("launch date")).not.toHaveClass("khairn-diff-insert");
    expect(screen.getByText("— June 15")).toHaveClass("khairn-diff-insert");
  });
});
